//! What's different about a keyboard with firmware 6.0, which has a file for each layer, whatever turns the layer on.
//! `setup` lists the ones that count and is written last. So a save that's cut off anywhere leaves the setup from before
//! it, for the keyboard and for the next computer, and there's nothing to put back.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use model::Board;
use wire::files::layers_in;
use wire::layer_files::{FileKind, KEYCODES, RESET, SETUP, layer_file, listed, parts};
use wire::layers::{LayerTaken, SetLayer, ask_state, read_layer_answer, read_state};
use wire::layers_bin::Cell;
use wire::packet::{Status, crc32};

use crate::desk::{Level, Shared, Tag};
use crate::keyboard::{APPS, Keeper, LAYERS, OLD_HOST, Outcome};
use crate::line::Line;
use crate::loaded::{Loaded, Texts};
use crate::start::{Trouble, need, while_it};
use crate::usb::Gone;

/// How often a layer is sent.
const TRIES: u32 = 3;

impl Keeper<'_> {
    /// Reads the setup, and writes what isn't as it should be: files for another firmware or computer, what a save that
    /// was cut off has left, and all of it if it's still in the files of the older firmware.
    pub fn open_each(&mut self, board: Board) -> Result<Arc<Loaded>, Trouble> {
        let were_reset = self.info()?.were_reset;
        let setup = self.fetch(&[(SETUP, None)])?.pop().flatten().map(|setup| setup.bytes);
        let (texts, last) = match setup {
            Some(setup) => self.fetch_listed(setup)?,
            None => {
                self.undo_half_a_save()?;
                let names = [LAYERS, APPS, OLD_HOST];
                let found = names.into_iter().zip(self.fetch(&names.map(|name| (name, None)))?);
                let texts = found.filter_map(|(name, file)| Some((name.to_string(), file?.bytes))).collect();
                (texts, BTreeSet::new())
            }
        };
        let mut loaded = self.load_from(texts.clone(), board)?;
        if were_reset {
            self.log(
                Level::Info,
                &[Tag::Layers],
                "its layers were reset on the keyboard, so its setup has the factory's",
            );
            loaded = Arc::new(loaded.with_factory_layers().map_err(Trouble::Failed)?);
        }
        let loaded = Arc::new(loaded.as_it_should_be().map_err(Trouble::Failed)?);
        self.publish(&loaded);

        let is_there = |name: &str| last.contains(name) && texts.get(name) == loaded.texts.get(name);
        if were_reset || !loaded.texts.keys().all(|name| is_there(name)) {
            self.write_all(&loaded)?;
            let removed = texts.keys().filter(|name| last.contains(*name) && !loaded.texts.contains_key(*name));
            self.delete_all(removed.map(String::as_str))?;
        } else {
            // an edit can be there that was never saved
            self.mend_layers(&loaded)?;
        }
        if were_reset {
            while_it("end the reset", self.files.delete(RESET))?;
        }
        Ok(loaded)
    }

    /// The files that a `setup` lists, and the names of those that are the last version of theirs.
    fn fetch_listed(&self, setup: Vec<u8>) -> Result<(Texts, BTreeSet<String>), Trouble> {
        let layers = layers_in(&setup).map_err(Trouble::Failed)?;
        let list = parts(FileKind::Setup, &setup).map_err(Trouble::Failed)?.1;
        let names: Vec<String> =
            [KEYCODES.into()].into_iter().chain(layers.iter().map(|name| layer_file(name))).collect();
        let wanted: Vec<_> = names.iter().map(|name| (name.as_str(), listed(list, name))).collect();
        let found = self.fetch(&wanted)?;
        let (mut texts, mut last) = (Texts::new(), BTreeSet::from([SETUP.to_string()]));
        for ((name, crc), file) in wanted.into_iter().zip(found) {
            if file.as_ref().is_none_or(|file| crc.is_some_and(|crc| crc != crc32(&file.bytes))) {
                self.log(Level::Warning, &[Tag::Layers], &format!("the keyboard hasn't got the {name} that it should"));
            }
            let Some(file) = file else { continue };
            last.extend(file.is_last.then(|| name.to_string()));
            texts.insert(name.into(), file.bytes);
        }
        texts.insert(SETUP.into(), setup);
        Ok((texts, last))
    }

    /// Reads the setup again if another program has changed it, or somebody at the keyboard.
    pub fn reopen_if_changed(&mut self, loaded: &mut Arc<Loaded>) -> Result<(), Trouble> {
        if self.has_file(SETUP, loaded.texts.get(SETUP))? && !self.info()?.were_reset {
            return Ok(());
        }
        self.log(Level::Info, &[Tag::Layers], "its files changed, so they're read again");
        *loaded = self.open_each(loaded.board.clone())?;
        self.back_up(loaded);
        Ok(())
    }

    /// Shows a new setup and writes its files. If that fails, everything's as it was. Says when it showed.
    pub fn write_each(&mut self, new: &Arc<Loaded>, loaded: &mut Arc<Loaded>) -> Outcome {
        let old = std::mem::replace(loaded, new.clone());
        // then its layers and the app's only go with the new files, which the keyboard changes to all at once
        let is_renumbered = old.keycode_numbers() != new.keycode_numbers();
        let is_shown = !is_renumbered && self.show_layers(&old, new)?;
        let shown = is_shown.then(|| self.ms());
        if !is_renumbered {
            self.publish(new);
        }
        let is_new = |name: &&String| old.texts.get(*name) != new.texts.get(*name);
        let names: Vec<_> = new.texts.keys().filter(is_new).map(String::as_str).collect();
        match self.write_some(new, &names) {
            Ok(()) => {}
            Err(Trouble::Gone) => return Err(Trouble::Gone),
            // it can be there even so
            Err(Trouble::Failed(_)) if self.has_file(SETUP, new.texts.get(SETUP))? => {}
            Err(Trouble::Failed(why)) => {
                self.log(Level::Error, &[Tag::Saving], &format!("a save failed: {why}"));
                self.put_back(&old, &names)?;
                if is_shown {
                    self.show_layers(new, &old)?;
                }
                *loaded = old;
                self.publish(loaded);
                return Ok(Err(why));
            }
        }
        if is_renumbered {
            self.publish(new);
        }
        let removed = old.texts.keys().filter(|name| !new.texts.contains_key(*name));
        self.delete_all(removed.map(String::as_str))?;
        self.is_sent_again = false;
        Ok(Ok(shown))
    }

    /// The keyboard only keeps a few versions of a file, so the ones that count are the last ones again. They count without
    /// this too, so it doesn't matter if it fails.
    fn put_back(&self, old: &Loaded, names: &[&str]) -> Result<(), Trouble> {
        let mut all =
            names.iter().filter(|name| **name != SETUP).filter_map(|name| Some((*name, old.texts.get(*name)?)));
        let result = all.try_for_each(|(name, bytes)| match self.has_file(name, Some(bytes))? {
            true => Ok(()),
            false => while_it(&format!("put {name} back"), self.files.write(name, bytes, &|_| {})),
        });
        if result == Err(Trouble::Gone) { Err(Trouble::Gone) } else { Ok(()) }
    }

    fn write_all(&self, loaded: &Loaded) -> Result<(), Trouble> {
        self.write_some(loaded, &loaded.texts.keys().map(String::as_str).collect::<Vec<_>>())
    }

    /// Writes some of a setup's files, apart from those that are there, and the list of all of them at the end.
    fn write_some(&self, loaded: &Loaded, names: &[&str]) -> Result<(), Trouble> {
        let mut missing = Vec::new();
        for name in names.iter().filter(|name| **name != SETUP) {
            let bytes = &loaded.texts[*name];
            if !while_it(&format!("write {name}"), self.has_file(name, Some(bytes)))? {
                missing.push((*name, bytes));
            }
        }
        missing.push((SETUP, &loaded.texts[SETUP]));
        self.with_bar(missing.iter().map(|(_, bytes)| bytes.len()).sum(), |progress| {
            missing.iter().try_for_each(|(name, bytes)| self.write_file(name, bytes, progress))
        })
    }

    /// Files that no setup has any more. They do no harm.
    fn delete_all<'n>(&self, names: impl Iterator<Item = &'n str>) -> Result<(), Trouble> {
        for name in names {
            match while_it(&format!("delete {name}"), self.files.delete(name)) {
                Err(Trouble::Failed(why)) => self.log(Level::Warning, &[Tag::Saving], &why),
                result => _ = result?,
            }
        }
        Ok(())
    }

    /// Whether the keyboard uses the setup's files, and shows each layer as they have it.
    pub fn is_in_use(&mut self, loaded: &Loaded) -> Result<bool, Trouble> {
        // it takes a moment to read them after the last one is there
        let until = Instant::now() + self.shared.timing.answer;
        let status = loop {
            let info = self.info()?;
            match info.status {
                // it waits for a key to be let go
                Some(Status::Pending) => return Ok(true),
                Some(Status::Applied) if info.from == loaded.crc() => break true,
                _ if Instant::now() > until => break false,
                _ => self.shared.pause(self.key, self.line, self.shared.timing.answer / 10)?,
            }
        };
        Ok(status && self.mend_layers(loaded)?)
    }

    /// Everything once more, as the keyboard says that it doesn't use it.
    pub fn send_again(&self, loaded: &Loaded) -> Result<(), Trouble> {
        self.write_all(loaded)
    }

    /// Sends the layers that aren't as the files have them, without a word about it if that works. Says whether it does.
    fn mend_layers(&mut self, loaded: &Loaded) -> Result<bool, Trouble> {
        let mut are_right = true;
        for (layer, cells) in loaded.own_layers() {
            if !has_layer(self.shared, self.line, layer, &cells)? {
                let name = &loaded.board.layers[layer as usize].name;
                self.log(Level::Info, &[Tag::Layers], &format!("{name} isn't as its file has it, so it's sent again"));
                are_right &= self.send_layer(loaded, layer, &cells)?;
            }
        }
        Ok(are_right)
    }

    /// Shows what's different about another setup at once, long before the files are there.
    fn show_layers(&mut self, old: &Loaded, new: &Loaded) -> Result<bool, Trouble> {
        let (before, mut is_shown) = (old.own_layers(), None);
        for (layer, cells) in new.own_layers() {
            if before.get(&layer) != Some(&cells) {
                let is_taken = self.send_layer(new, layer, &cells)?;
                is_shown = Some(is_shown.unwrap_or(true) && is_taken);
            }
        }
        if is_shown == Some(false) {
            self.log(Level::Info, &[Tag::Saving], "an edit shows once its files are saved, not before");
        }
        Ok(is_shown == Some(true))
    }

    fn send_layer(&mut self, loaded: &Loaded, layer: u8, cells: &[Cell]) -> Result<bool, Trouble> {
        Ok(send_layer(self.shared, self.line, &mut self.live, loaded.board.layout_id, layer, cells)?)
    }
}

/// Whether a board has these cells for one of its layers. One that's waiting for a key counts too.
pub fn has_layer(shared: &Shared, line: &Line, layer: u8, cells: &[Cell]) -> Result<bool, Trouble> {
    let state = read_state(&need(line, shared.timing.answer, ask_state(layer, line.number()))?);
    Ok(state.is_waiting || state.sum == wire::layer_cells::sum(cells))
}

/// Gives a board one of its layers: the keyboard from firmware 6.0, or the pedals from 2.0. `last` is the number of the one
/// before it. Says whether the board took it.
pub fn send_layer(
    shared: &Shared,
    line: &Line,
    last: &mut u8,
    layout_id: u32,
    layer: u8,
    cells: &[Cell],
) -> Result<bool, Gone> {
    for _ in 0..TRIES {
        line.works();
        // the app layers have the even numbers
        *last = last.wrapping_add(2) | 1;
        let id = line.number();
        let packets = SetLayer { number: *last, layer, cells }.packets(layout_id, id);
        match line.ask(&packets, shared.timing.answer, move |reply| read_layer_answer(reply, id))? {
            Some(LayerTaken::Yes | LayerTaken::Waiting) => return Ok(true),
            None | Some(LayerTaken::Incomplete | LayerTaken::Busy) => {}
            Some(LayerTaken::Unknown | LayerTaken::Refused | LayerTaken::OtherFirmware) => break,
        }
    }
    Ok(false)
}
