//! A keyboard's setup as its files have it at one moment, and everything that's made from it for the boards. It never
//! changes: a save makes another one.

use model::{Board, Front, Layer, Lookup, Names, Os, PartKind, Pedals, Place, Problem, Setup};
use serde_json::Value;
use wire::files::{AppsFile, LayersFile, read_names, setup_json};
use wire::layers_bin::{Cell, Source, layers_bin};
use wire::memory::{live_cells, locks_out};
use wire::pedals::block;
use wire::push::{Push, push};

/// The two files that a setup is in, as the keyboard has them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    pub layers: Vec<u8>,
    /// empty if there's no such file yet
    pub apps: Vec<u8>,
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
    layers: LayersFile,
    apps: AppsFile,
    pub setup: Setup,
    pub texts: Texts,
    /// what the old host keeps on the keyboard for itself. Null if there's none
    pub old_settings: Value,
}

/// What an app layer is for the boards, and what the app calls it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppLayer {
    /// `None` for no layer
    pub name: Option<String>,
    pub push: Push,
}

fn read(Texts { layers, apps }: &Texts) -> Result<(LayersFile, AppsFile, Setup), String> {
    let (layers, mut setup) = LayersFile::read(layers)?;
    let apps = if apps.is_empty() { AppsFile::default() } else { AppsFile::read(apps, &mut setup)? };
    Ok((layers, apps, setup))
}

impl Loaded {
    pub fn read(
        names: &[u8],
        factory: &[u8],
        texts: Texts,
        old_settings: &[u8],
        board: Board,
        os: Os,
    ) -> Result<Loaded, String> {
        let names = read_names(names)?;
        let (factory_file, factory) = LayersFile::read(factory)?;
        let (layers, apps, setup) = read(&texts)?;
        let old_settings = serde_json::from_slice(old_settings).unwrap_or_default();
        Ok(Loaded { names, board, os, factory_file, factory, layers, apps, setup, texts, old_settings })
    }

    /// The same keyboard with other files.
    pub fn with_texts(&self, texts: Texts) -> Result<Loaded, String> {
        let (layers, apps, setup) = read(&texts)?;
        Ok(Loaded { layers, apps, setup, texts, ..self.clone() })
    }

    /// The same keyboard after an edit, as the files say it then: that's what the boards get.
    pub fn with_setup(&self, setup: &Setup) -> Result<Loaded, String> {
        let look = Lookup::new(setup, &self.names, &self.board, self.os);
        let (mut layers, mut apps) = (self.layers.clone(), self.apps.clone());
        let before = (layers.text(), apps.text());
        // a file that says the same stays as it is, byte for byte
        let keep = |new: String, before: String, old: &Vec<u8>| {
            if new == before { old.clone() } else { new.into_bytes() }
        };
        self.with_texts(Texts {
            layers: keep(layers.write(&look), before.0, &self.texts.layers),
            apps: keep(apps.write(&look), before.1, &self.texts.apps),
        })
    }

    /// The setup that the keyboard was built with.
    pub fn template(&self) -> &Setup {
        &self.factory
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
