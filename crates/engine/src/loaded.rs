//! A keyboard's setup as its files have it at one moment, and everything that's made from it for the boards. It never
//! changes: a save makes another one.

use std::collections::BTreeMap;
use std::sync::Arc;

use model::{
    Board, Front, HapticMotor, KeyboardSettings, Layer, Lookup, MotorKind, Names, OWN_TIMING, Os, PartKind, Pedals,
    Place, Problem, Recorded, Setup,
};
use serde_json::{Value, json};
use wire::files::{
    AppsFile, Change, LayersFile, OldHostFile, SetupFiles, changes_to, keyboard_json, read_keyboard_json, read_names,
    setup_json, with_real_colours, with_white_as_numbers,
};
use wire::ident::Product;
use wire::layer_cells::{Cells, has_way_out, layer_cells};
use wire::layer_files::{FileKind, Files, KEYCODES, SETUP, layer_file, listed, parts};
use wire::layers_bin::{Cell, Source, layers_bin};
use wire::memory::{live_cells, locks_out};
use wire::packet::crc32;
use wire::pedals::block;
use wire::push::{Push, push};
use wire::settings::{memory, read_settings};

use crate::keyboard::{APPS, LAYERS, OLD_HOST, SETTINGS};

/// In a backup: a setup from firmware 6.0, all of it.
pub const WHOLE: &str = "setup.json";

/// The files that a setup is in, as the keyboard has them, by name. The older firmware has `layers.json`, `profiles.json`
/// and the old host's own, for where WLED is, of which only the first has to be there.
pub type Texts = Files;

/// What's in them that the setup hasn't, for writing them again.
#[derive(Clone)]
enum Kept {
    /// before firmware 6.0
    Older {
        layers: LayersFile,
        apps: AppsFile,
        old_host: OldHostFile,
    },
    Each(SetupFiles),
}

/// Why a keyboard doesn't take a setup that [`Loaded::locks_out`].
pub const LOCKS_OUT: &str =
    "no key would lead to the bootloader or to _MGMT any more, and the keyboard doesn't take that";

#[derive(Clone)]
pub struct Loaded {
    names: Names,
    /// without the pedals, which come and go by themselves
    pub board: Board,
    /// the computer's, for the keycodes that depend on it
    os: Os,
    factory_file: LayersFile,
    factory: Setup,
    /// what earlier versions of its firmware were built with, as far as this computer has seen them
    older: Arc<Vec<Setup>>,
    kept: Kept,
    pub setup: Setup,
    pub texts: Texts,
    /// it has said what it's set to. That comes a moment after its files
    pub has_settings: bool,
}

/// What an app layer is for the boards, and what the app calls it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppLayer {
    /// `None` for no layer
    pub name: Option<String>,
    /// for a keyboard before firmware 6.0 and pedals before 2.0
    pub push: Push,
    /// for the ones since: the keyboard's part of it, and the pedals'
    pub cells: Cells,
    pub pedal_cells: Cells,
}

fn text<'t>(texts: &'t Texts, name: &str) -> &'t [u8] {
    texts.get(name).map_or(&[], Vec::as_slice)
}

fn read_older(texts: &Texts) -> Result<(Kept, Setup), String> {
    let (layers, mut setup) = LayersFile::read(text(texts, LAYERS))?;
    let apps = match text(texts, APPS) {
        [] => AppsFile::default(),
        apps => AppsFile::read(apps, &mut setup)?,
    };
    let old_host = OldHostFile::read(text(texts, OLD_HOST));
    setup.keyboard.wled = old_host.wled();
    Ok((Kept::Older { layers, apps, old_host }, setup))
}

/// Adds what the keyboard has and a setup says nothing about, for example a layer that came with its firmware.
fn with_missing(mut setup: Setup, factory: &Setup, board: &Board) -> Setup {
    let is_missing = |name: &str| setup.layer(name).is_none() && !setup.is_unread(&Place::Layer(name.into()));
    let own = board.layers.iter().filter(|known| !known.is_app_place && is_missing(&known.name));
    let missing: Vec<Layer> = own.filter_map(|known| factory.layer(&known.name).cloned()).collect();
    if !missing.is_empty() {
        for (name, keycode) in &factory.keycodes {
            if !setup.is_unread(&Place::Keycode(name.clone())) {
                setup.keycodes.entry(name.clone()).or_insert_with(|| keycode.clone());
            }
        }
        for (name, animation) in &factory.animations {
            if !setup.is_unread(&Place::Animation(name.clone())) {
                setup.animations.entry(name.clone()).or_insert_with(|| animation.clone());
            }
        }
        setup.layers.extend(missing);
    }
    setup.app_place = setup.app_place.or_else(|| factory.app_place.clone());
    setup
}

impl Loaded {
    /// `older` has the factory files of earlier versions of its firmware. One that can't be read is left out. A keyboard
    /// with firmware 6.0 can have the files of an older one still. Then the setup is what those say, or the factory's if
    /// there are none, and `texts` has the files that it's in from now on.
    pub fn read(
        names: &[u8],
        factory: &[u8],
        older: &[Vec<u8>],
        texts: Texts,
        board: Board,
        os: Os,
    ) -> Result<Loaded, String> {
        let names = read_names(names)?;
        let real = |setup: Setup| if board.has_layer_files { with_real_colours(setup, &names, os) } else { setup };
        let (factory_file, factory) = LayersFile::read(factory)?;
        let factory = real(factory);
        let older = older.iter().filter_map(|text| Some(real(LayersFile::read(text).ok()?.1))).collect();
        let is_from_before = board.has_layer_files && !texts.contains_key(SETUP);
        let mut loaded = Loaded {
            kept: Kept::Each(SetupFiles::default()),
            setup: factory.clone(),
            texts: Texts::new(),
            names,
            board,
            os,
            factory_file,
            factory,
            older: Arc::new(older),
            has_settings: false,
        };
        if !is_from_before {
            return loaded.with_texts(texts);
        }
        if texts.contains_key(LAYERS) {
            let setup = read_older(&texts)?.1;
            loaded.setup = with_missing(with_real_colours(setup, &loaded.names, os), &loaded.factory, &loaded.board);
        }
        loaded.as_it_should_be()
    }

    fn read_texts(&self, texts: &Texts) -> Result<(Kept, Setup), String> {
        if !self.board.has_layer_files {
            return read_older(texts);
        }
        let (files, setup) = SetupFiles::read(texts)?;
        Ok((Kept::Each(files), with_missing(setup, &self.factory, &self.board)))
    }

    /// The same keyboard with other files.
    pub fn with_texts(&self, texts: Texts) -> Result<Loaded, String> {
        let (kept, setup) = self.read_texts(&texts)?;
        let new = Loaded { kept, setup, texts, ..self.clone() };
        Ok(new.set_to(&self.setup.keyboard))
    }

    /// The same setup in the files that it should be in. The ones that are there can be for other firmware, or from
    /// another version of this app.
    pub fn as_it_should_be(&self) -> Result<Loaded, String> {
        self.write(&self.setup).and_then(|texts| self.with_texts(texts))
    }

    /// The same after somebody has reset the layers on the keyboard itself: its own are the factory's again, and the app
    /// layers stay.
    pub fn with_factory_layers(&self) -> Result<Loaded, String> {
        let (old, is_own) = (&self.setup, |name: &str| self.board.layer(name).is_some());
        let mut setup = Setup { keyboard: old.keyboard.clone(), ..self.factory.clone() };
        setup.layers.extend(old.layers.iter().filter(|layer| layer.when.is_app()).cloned());
        // app layers can have some of the others
        old.keycodes.iter().for_each(|(name, one)| _ = setup.keycodes.entry(name.clone()).or_insert(one.clone()));
        old.animations.iter().for_each(|(name, one)| _ = setup.animations.entry(name.clone()).or_insert(one.clone()));
        setup.unread = old.unread.clone();
        setup.unread.retain(|problem| !matches!(&problem.at, Place::Layer(name) if is_own(name)));
        self.write(&setup).and_then(|texts| self.with_texts(texts))
    }

    /// The same keyboard, which says that it's set to this.
    pub fn with_settings(&self, settings: &KeyboardSettings) -> Loaded {
        Loaded { has_settings: true, ..self.clone().set_to(settings) }
    }

    /// Where WLED is stays, as that's in a file, and so is which of the trackballs is recorded.
    fn set_to(mut self, settings: &KeyboardSettings) -> Loaded {
        let wled = self.setup.keyboard.wled.take();
        let balls = match &self.kept {
            Kept::Each(files) => files.recorded(),
            Kept::Older { .. } => Recorded::BOTH,
        };
        let record_motion = settings.record_motion.map(|now| if now.is_on() { balls } else { now });
        self.setup.keyboard = KeyboardSettings { wled, record_motion, ..settings.clone() };
        self
    }

    /// The files for a setup. One that says the same stays as it is, byte for byte.
    fn write(&self, setup: &Setup) -> Result<Texts, String> {
        let look = Lookup::new(setup, &self.names, &self.board, self.os);
        let (layers, apps, old_host) = match &self.kept {
            Kept::Each(files) => return Ok(files.clone().write(&look).made),
            Kept::Older { layers, apps, old_host } => (layers, apps, old_host),
        };
        let (mut new_layers, mut new_apps) = (layers.clone(), apps.clone());
        let wled = setup.keyboard.wled.as_deref();
        let mut texts = self.texts.clone();
        let mut set = |name: &str, new: String, old: String| {
            if new != old {
                texts.insert(name.into(), new.into_bytes());
            }
        };
        set(LAYERS, new_layers.write(&look), layers.text());
        set(APPS, new_apps.write(&look), apps.text());
        if wled != self.setup.keyboard.wled.as_deref() {
            texts.insert(OLD_HOST.into(), old_host.with_wled(wled).into_bytes());
        }
        Ok(texts)
    }

    /// The same keyboard after an edit, as its files and its memory say it then: that's what the boards get.
    pub fn with_setup(&self, setup: &Setup) -> Result<Loaded, String> {
        let new = self.with_texts(self.write(setup)?)?;
        let mut settings = read_settings(&memory(&setup.keyboard));
        match (self.setup.keyboard.haptic_motor, settings.haptic_motor) {
            (None, Some(_)) => {
                return Err("its firmware has no setting for the haptic motors, which came with 5.50".into());
            }
            (Some(own), now) => settings.haptic_motor = Some(motor_for(own, now)?),
            (None, None) => {}
        }
        match (self.setup.keyboard.record_motion, settings.record_motion) {
            (None, Some(_)) => {
                return Err("its firmware can't record how the trackballs move, which came with 6.6".into());
            }
            (own, now) => settings.record_motion = now.or(own.map(|_| Recorded::NONE)),
        }
        Ok(new.set_to(&settings))
    }

    /// Its files for a backup, by name.
    pub fn backup(&self) -> BTreeMap<String, Vec<u8>> {
        let text = |json: &Value| format!("{}\n", serde_json::to_string_pretty(json).expect("it's only JSON"));
        let mut files = match &self.kept {
            // one that a person can read too
            Kept::Each(files) => BTreeMap::from([(WHOLE.to_string(), text(&files.json()).into_bytes())]),
            Kept::Older { .. } => {
                let file = |name: &str| Some((name.to_string(), self.texts.get(name)?.clone()));
                [LAYERS, APPS].into_iter().filter_map(file).collect()
            }
        };
        if self.has_settings {
            let settings = json!({"version": 1, "keyboard": keyboard_json(&self.setup.keyboard)});
            files.insert(SETTINGS.into(), text(&settings).into_bytes());
        }
        files
    }

    /// The changes that bring a backup's setup back, from whichever firmware it is. What it doesn't have is left as it is.
    pub fn changes_to(&self, backup: &BTreeMap<String, Vec<u8>>) -> Result<Vec<Change>, String> {
        let mut wanted = match backup.get(WHOLE) {
            Some(whole) => {
                let mut setup = SetupFiles::read_json(whole)?;
                let wled = setup.keyboard.wled.take();
                setup.keyboard = KeyboardSettings { wled, ..self.setup.keyboard.clone() };
                setup
            }
            None => self.with_older(backup)?,
        };
        if let Some(text) = backup.get(SETTINGS) {
            let settings: Value =
                serde_json::from_slice(text).map_err(|why| format!("{SETTINGS} isn't JSON: {why}"))?;
            wanted.keyboard = read_keyboard_json(&settings["keyboard"]);
        }
        Ok(self.look(None, |look| changes_to(look, &wanted)))
    }

    /// This setup with what some files of the older firmware say.
    fn with_older(&self, files: &BTreeMap<String, Vec<u8>>) -> Result<Setup, String> {
        let real = |setup: Setup| match self.board.has_layer_files {
            true => with_real_colours(setup, &self.names, self.os),
            false => setup,
        };
        let (apps, own): (Vec<_>, Vec<_>) = self.setup.layers.iter().cloned().partition(|layer| layer.when.is_app());
        let mut out = match files.get(LAYERS) {
            Some(text) => real(LayersFile::read(text)?.1),
            None => Setup { layers: own, ..self.setup.clone() },
        };
        let mut theirs = Setup::default();
        match files.get(APPS) {
            Some(text) => _ = AppsFile::read(text, &mut theirs)?,
            None => theirs.layers = apps,
        }
        out.layers.extend(if files.contains_key(APPS) { real(theirs).layers } else { theirs.layers });
        out.keyboard = self.setup.keyboard.clone();
        if let Some(text) = files.get(OLD_HOST) {
            out.keyboard.wled = OldHostFile::read(text).wled();
        }
        Ok(out)
    }

    /// Its own layers, keycodes and animations as a `layers.json`, which a firmware's template is.
    pub fn as_template(&self) -> Vec<u8> {
        match &self.kept {
            Kept::Older { .. } => text(&self.texts, LAYERS).to_vec(),
            Kept::Each(_) => {
                let setup = with_white_as_numbers(self.setup.clone(), &self.names, self.os);
                let look = Lookup::new(&setup, &self.names, &self.board, self.os);
                self.factory_file.clone().write(&look).into_bytes()
            }
        }
    }

    /// The setup that the keyboard's firmware was built with.
    pub fn factory(&self) -> &Setup {
        &self.factory
    }

    /// The template that a setup of this keyboard's was made from. `None` if it's an earlier one than its firmware's and
    /// this computer has never seen that.
    pub fn template_of(&self, setup: &Setup) -> Option<&Setup> {
        std::iter::once(&self.factory).chain(&*self.older).find(|one| one.template == setup.template)
    }

    /// Runs something with this setup's names looked up.
    pub fn look<T>(&self, pedals: Option<&Pedals>, run: impl FnOnce(&Lookup) -> T) -> T {
        let board = Board { pedals: pedals.cloned(), ..self.board.clone() };
        run(&Lookup::new(&self.setup, &self.names, &board, self.os))
    }

    /// The same with the factory's too, for what depends on what's built in.
    fn with<T>(&self, pedals: Option<&Pedals>, run: impl FnOnce(Source, Source) -> T) -> T {
        self.look(pedals, |ours| {
            let factory = Lookup::new(&self.factory, &self.names, ours.board, self.os);
            let factory = Source { file: &self.factory_file, look: &factory };
            let file = match &self.kept {
                Kept::Older { layers, .. } => layers,
                // nothing looks at it there
                Kept::Each(_) => &self.factory_file,
            };
            run(Source { file, look: ours }, factory)
        })
    }

    /// What the keyboard says that its layers are from: the crc of `layers.json`, or of `setup`.
    pub fn crc(&self) -> u32 {
        crc32(text(&self.texts, if self.board.has_layer_files { SETUP } else { LAYERS }))
    }

    /// With firmware 6.0: each of the keyboard's own layers as its files have them, by number.
    pub fn own_layers(&self) -> BTreeMap<u8, Cells> {
        let own = (0..).zip(&self.board.layers).filter(|(_, known)| !known.is_app_place);
        let numbers = |kind: FileKind, name: &str| parts(kind, self.texts.get(name)?).ok();
        let list = numbers(FileKind::Setup, SETUP).map_or(&[][..], |(_, list, _)| list);
        let cells = |name: &str| {
            let file = layer_file(name);
            listed(list, &file)?;
            let (id, cells, _) = numbers(FileKind::Layer, &file)?;
            (id == self.board.layout_id).then(|| cells.as_chunks::<6>().0.to_vec())
        };
        own.filter_map(|(number, known)| Some((number, cells(&known.name)?))).collect()
    }

    /// The numbers that a named keycode has in every layer's cells.
    pub fn keycode_numbers(&self) -> &[u8] {
        parts(FileKind::Keycodes, text(&self.texts, KEYCODES)).map_or(&[], |(_, numbers, _)| numbers)
    }

    pub fn layers_bin(&self) -> Vec<u8> {
        self.with(None, |ours, factory| layers_bin(ours, factory).made.bytes())
    }

    /// What pedals with firmware 2.0 have on each of the keyboard's own layers, by number.
    pub fn pedal_layers(&self, pedals: &Pedals) -> BTreeMap<u8, Cells> {
        let own = (0..).zip(&self.board.layers).filter(|(_, known)| !known.is_app_place);
        self.look(Some(pedals), |look| {
            let cells = |name: &str| self.setup.layer(name).map(|l| layer_cells(Product::Pedals, look, l).made);
            own.map(|(number, known)| (number, cells(&known.name).unwrap_or_default())).collect()
        })
    }

    /// The same for older ones.
    pub fn block(&self, pedals: &Pedals) -> Vec<u8> {
        self.with(Some(pedals), |ours, _| block(ours).made)
    }

    /// The app layer for what's in front.
    pub fn app_layer(&self, front: &Front, pedals: Option<&Pedals>) -> AppLayer {
        let layer = self.setup.app_layer(front);
        let make = |layer: &Layer| AppLayer {
            name: Some(layer.name.clone()),
            push: self.look(pedals, |look| push(look, layer).made),
            cells: match self.board.has_layer_files {
                true => self.look(pedals, |look| layer_cells(Product::Keyboard, look, layer).made),
                false => vec![],
            },
            pedal_cells: match pedals.is_some_and(|pedals| pedals.takes_layers) {
                true => self.look(pedals, |look| layer_cells(Product::Pedals, look, layer).made),
                false => vec![],
            },
        };
        layer.map(make).unwrap_or_default()
    }

    /// The cells that make the keyboard show another setup instead of this one.
    pub fn cells_to(&self, new: &Loaded) -> Vec<Cell> {
        self.with(None, |old, factory| new.with(None, |new, _| live_cells(old, new, factory)))
    }

    /// Whether the keyboard would refuse it, as no key leads to its bootloader.
    pub fn locks_out(&self) -> bool {
        match self.board.has_layer_files {
            true => !self.own_layers().values().any(|cells| has_way_out(cells, &self.board)),
            false => self.with(None, locks_out),
        }
    }

    /// Everything that a board can't use, or that couldn't be read. The rest works.
    pub fn problems(&self, pedals: Option<&Pedals>) -> Vec<Problem> {
        self.with(pedals, |ours, factory| {
            let made = match &self.kept {
                Kept::Older { .. } => layers_bin(ours, factory).problems,
                Kept::Each(files) => files.clone().write(ours.look).problems,
            };
            let mut all = [self.setup.unread.clone(), made].concat();
            match ours.look.board.has_older_pedals() {
                true => all.extend(block(ours).problems),
                false => {
                    let cells = |layer: &Layer| layer_cells(Product::Pedals, ours.look, layer).problems;
                    all.extend(self.setup.layers.iter().flat_map(cells));
                }
            }
            let apps = self.setup.layers.iter().filter(|layer| layer.when.is_app());
            all.extend(apps.flat_map(|layer| push(ours.look, layer).problems));
            // nothing is known about the keycodes of pedals that have never been plugged in
            let is_pedal = |at: &Place| matches!(at, Place::Part(_, part, _) if part.kind() == PartKind::Pedal);
            let mut out = Vec::new();
            for problem in all {
                if !(out.contains(&problem) || pedals.is_none() && is_pedal(&problem.at)) {
                    out.push(problem);
                }
            }
            out
        })
    }

    /// What a board couldn't use of this that's fine in `was`, so it can't be saved. What was wrong already, as new
    /// firmware no longer has it, keeps nobody from changing something else.
    pub fn broken_since(&self, was: &Loaded, pedals: Option<&Pedals>) -> Vec<Problem> {
        let all = self.problems(pedals);
        if all.is_empty() {
            return all;
        }
        let before = was.problems(pedals);
        all.into_iter().filter(|problem| !before.contains(problem)).collect()
    }

    pub fn json(&self, pedals: Option<&Pedals>) -> Value {
        self.look(pedals, setup_json)
    }
}

/// The motors that a keyboard is to have, by what its firmware can be set to: `own` has values only if that has them.
fn motor_for(own: HapticMotor, wanted: Option<HapticMotor>) -> Result<HapticMotor, String> {
    let HapticMotor { kind, drive, timing } = wanted.unwrap_or(HapticMotor::only(MotorKind::Lra));
    let drive = drive.unwrap_or(kind.built_in());
    if own.drive.is_none() && drive != kind.built_in() {
        return Err("its firmware has the motors' values built in. They can be set from 6.3 on".into());
    }
    let timing = timing.unwrap_or(OWN_TIMING);
    if own.timing.is_none() && timing != OWN_TIMING {
        return Err("its firmware has the motors' timing built in. It can be set from 6.17 on".into());
    }
    Ok(HapticMotor { kind, drive: own.drive.map(|_| drive), timing: own.timing.map(|_| timing) })
}
