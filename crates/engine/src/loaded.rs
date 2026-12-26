//! A keyboard's setup as its files have it at one moment, and everything that's made from it for the boards. It never
//! changes: a save makes another one.

use std::collections::BTreeMap;
use std::sync::Arc;

use model::{Board, Front, KeyboardSettings, Layer, Lookup, Names, Os, PartKind, Pedals, Place, Problem, Setup};
use serde_json::{Value, json};
use wire::files::{
    AppsFile, Change, LayersFile, OldHostFile, changes_to, keyboard_json, read_keyboard_json, read_names, setup_json,
};
use wire::layers_bin::{Cell, Source, layers_bin};
use wire::memory::{live_cells, locks_out};
use wire::pedals::block;
use wire::push::{Push, push};
use wire::settings::{memory, read_settings};

use crate::keyboard::{APPS, LAYERS, OLD_HOST, SETTINGS};

/// The files that a setup is in, as the keyboard has them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    pub layers: Vec<u8>,
    /// empty if there's no such file yet, as is the next one
    pub apps: Vec<u8>,
    /// the old host's own, for where WLED is
    pub old_host: Vec<u8>,
}

impl Texts {
    /// One of the files, by the keyboard's name for it.
    pub(crate) fn get(&self, name: &str) -> &[u8] {
        match name {
            LAYERS => &self.layers,
            APPS => &self.apps,
            OLD_HOST => &self.old_host,
            _ => unreachable!("a setup isn't in {name}"),
        }
    }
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
    layers: LayersFile,
    apps: AppsFile,
    old_host: OldHostFile,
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
    pub push: Push,
}

fn read(Texts { layers, apps, old_host }: &Texts) -> Result<(LayersFile, AppsFile, OldHostFile, Setup), String> {
    let (layers, mut setup) = LayersFile::read(layers)?;
    let apps = if apps.is_empty() { AppsFile::default() } else { AppsFile::read(apps, &mut setup)? };
    let old_host = OldHostFile::read(old_host);
    setup.keyboard.wled = old_host.wled();
    Ok((layers, apps, old_host, setup))
}

impl Loaded {
    /// `older` has the factory files of earlier versions of its firmware. One that can't be read is left out.
    pub fn read(
        names: &[u8],
        factory: &[u8],
        older: &[Vec<u8>],
        texts: Texts,
        board: Board,
        os: Os,
    ) -> Result<Loaded, String> {
        let names = read_names(names)?;
        let (factory_file, factory) = LayersFile::read(factory)?;
        let older = older.iter().filter_map(|text| Some(LayersFile::read(text).ok()?.1)).collect();
        let (layers, apps, old_host, setup) = read(&texts)?;
        Ok(Loaded {
            names,
            board,
            os,
            factory_file,
            factory,
            older: Arc::new(older),
            layers,
            apps,
            old_host,
            setup,
            texts,
            has_settings: false,
        })
    }

    /// The same keyboard with other files.
    pub fn with_texts(&self, texts: Texts) -> Result<Loaded, String> {
        let (layers, apps, old_host, setup) = read(&texts)?;
        let new = Loaded { layers, apps, old_host, setup, texts, ..self.clone() };
        Ok(new.set_to(&self.setup.keyboard))
    }

    /// The same keyboard, which says that it's set to this.
    pub fn with_settings(&self, settings: &KeyboardSettings) -> Loaded {
        Loaded { has_settings: true, ..self.clone().set_to(settings) }
    }

    /// Where WLED is stays, as that's in a file.
    fn set_to(mut self, settings: &KeyboardSettings) -> Loaded {
        let wled = self.setup.keyboard.wled.take();
        self.setup.keyboard = KeyboardSettings { wled, ..settings.clone() };
        self
    }

    /// The same keyboard after an edit, as its files and its memory say it then: that's what the boards get.
    pub fn with_setup(&self, setup: &Setup) -> Result<Loaded, String> {
        let look = Lookup::new(setup, &self.names, &self.board, self.os);
        let (mut layers, mut apps) = (self.layers.clone(), self.apps.clone());
        let before = (layers.text(), apps.text());
        // a file that says the same stays as it is, byte for byte
        let keep = |new: String, before: String, old: &Vec<u8>| {
            if new == before { old.clone() } else { new.into_bytes() }
        };
        let wled = setup.keyboard.wled.as_deref();
        let new = self.with_texts(Texts {
            layers: keep(layers.write(&look), before.0, &self.texts.layers),
            apps: keep(apps.write(&look), before.1, &self.texts.apps),
            old_host: match wled == self.setup.keyboard.wled.as_deref() {
                true => self.texts.old_host.clone(),
                false => self.old_host.with_wled(wled).into_bytes(),
            },
        })?;
        let mut settings = read_settings(&memory(&setup.keyboard));
        match (self.setup.keyboard.haptic_motor, settings.haptic_motor) {
            (None, Some(_)) => {
                return Err("its firmware has no setting for the haptic motors, which came with 5.50".into());
            }
            (Some(_), None) => settings.haptic_motor = KeyboardSettings::built_in().haptic_motor,
            _ => {}
        }
        Ok(new.set_to(&settings))
    }

    /// Its files for a backup, by name.
    pub fn backup(&self) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::from([(LAYERS.to_string(), self.texts.layers.clone())]);
        files.extend((!self.texts.apps.is_empty()).then(|| (APPS.to_string(), self.texts.apps.clone())));
        if self.has_settings {
            let settings = json!({"version": 1, "keyboard": keyboard_json(&self.setup.keyboard)});
            let text = serde_json::to_string_pretty(&settings).expect("it's only JSON");
            files.insert(SETTINGS.into(), format!("{text}\n").into_bytes());
        }
        files
    }

    /// The changes that bring a backup's setup back. A file that it doesn't have is left as it is.
    pub fn changes_to(&self, backup: &BTreeMap<String, Vec<u8>>) -> Result<Vec<Change>, String> {
        let file = |name: &str| backup.get(name).cloned().unwrap_or_else(|| self.texts.get(name).into());
        let texts = Texts { layers: file(LAYERS), apps: file(APPS), old_host: file(OLD_HOST) };
        let mut wanted = self.with_texts(texts)?.setup;
        if let Some(text) = backup.get(SETTINGS) {
            let settings: Value =
                serde_json::from_slice(text).map_err(|why| format!("{SETTINGS} isn't JSON: {why}"))?;
            wanted.keyboard = read_keyboard_json(&settings["keyboard"]);
        }
        Ok(self.look(None, |look| changes_to(look, &wanted)))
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
            run(Source { file: &self.layers, look: ours }, factory)
        })
    }

    /// The crc of `layers.json`.
    pub fn crc(&self) -> u32 {
        self.layers.crc
    }

    pub fn layers_bin(&self) -> Vec<u8> {
        self.with(None, |ours, factory| layers_bin(ours, factory).made.bytes())
    }

    pub fn block(&self, pedals: &Pedals) -> Vec<u8> {
        self.with(Some(pedals), |ours, _| block(ours).made)
    }

    /// The app layer for what's in front.
    pub fn app_layer(&self, front: &Front, pedals: Option<&Pedals>) -> AppLayer {
        let layer = self.setup.app_layer(front);
        let make = |layer: &Layer| AppLayer {
            name: Some(layer.name.clone()),
            push: self.look(pedals, |look| push(look, layer).made),
        };
        layer.map(make).unwrap_or_default()
    }

    /// The cells that make the keyboard show another setup instead of this one.
    pub fn cells_to(&self, new: &Loaded) -> Vec<Cell> {
        self.with(None, |old, factory| new.with(None, |new, _| live_cells(old, new, factory)))
    }

    /// Whether the keyboard would refuse it, as no key leads to its bootloader.
    pub fn locks_out(&self) -> bool {
        self.with(None, locks_out)
    }

    /// Everything that a board can't use, or that couldn't be read. The rest works.
    pub fn problems(&self, pedals: Option<&Pedals>) -> Vec<Problem> {
        self.with(pedals, |ours, factory| {
            let mut all = [self.setup.unread.clone(), layers_bin(ours, factory).problems].concat();
            all.extend(block(ours).problems);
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

    pub fn json(&self, pedals: Option<&Pedals>) -> Value {
        self.look(pedals, setup_json)
    }
}
