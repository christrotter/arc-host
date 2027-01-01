//! The setups that the tests run on. Each case is a folder with the keyboard's files, `device.json` (what the keyboard
//! and the pedals say about themselves) and `expected.json` (what the old host made of them). The ones in `cases/` are
//! made up. `ARC_HOST_CASES` names a folder with more of them, outside the repo: real files, or many random ones.
//! `docs/core.md` says what makes both.

use std::fs;
use std::path::{Path, PathBuf};

use model::{Board, LayerName, Lookup, Names, Os, Pedals, Setup};
use serde_json::Value;
use wire::files::{AppsFile, LayersFile, read_names};

pub struct Case {
    pub folder: PathBuf,
    pub names: Names,
    pub board: Board,
    pub layers: LayersFile,
    pub apps: AppsFile,
    pub setup: Setup,
    pub factory_file: LayersFile,
    pub factory: Setup,
    pub expected: Value,
}

impl Case {
    fn read(folder: &Path) -> Case {
        let file =
            |name: &str| fs::read(folder.join(name)).unwrap_or_else(|why| panic!("{}/{name}: {why}", folder.display()));
        let (layers, mut setup) = LayersFile::read(&file("layers.json")).unwrap();
        let apps = AppsFile::read(&file("profiles.json"), &mut setup).unwrap();
        let (factory_file, factory) = LayersFile::read(&file("layers-factory.json")).unwrap();
        Case {
            folder: folder.into(),
            names: read_names(&file("layer-names.json")).unwrap(),
            board: board(&serde_json::from_slice(&file("device.json")).unwrap()),
            layers,
            apps,
            setup,
            factory_file,
            factory,
            expected: serde_json::from_slice(&file("expected.json")).unwrap(),
        }
    }

    pub fn look<'a>(&'a self, setup: &'a Setup) -> Lookup<'a> {
        Lookup::new(setup, &self.names, &self.board, Os::MacOs)
    }

    pub fn text(&self, name: &str) -> String {
        fs::read_to_string(self.folder.join(name)).unwrap()
    }
}

fn board(device: &Value) -> Board {
    let number = |v: &Value| v.as_u64().unwrap() as u32;
    let keycodes = |of: &Value| {
        of["keycodes"].as_object().unwrap().iter().map(|(name, n)| (name.clone(), number(n) as u16)).collect()
    };
    let layer = |l: &Value| LayerName { name: l["name"].as_str().unwrap().into(), is_app_place: l["host"] == true };
    let (keyboard, pedals) = (&device["keyboard"], &device["pedals"]);
    Board {
        layout_id: number(&keyboard["layout_id"]),
        layers: keyboard["layers"].as_array().unwrap().iter().map(layer).collect(),
        keycodes: keycodes(keyboard),
        has_layer_files: false,
        shows_volume: false,
        has_volume_rest: false,
        has_scroll_speed: false,
        has_motor_timing: false,
        pedals: Some(Pedals {
            layout_id: number(&pedals["layout_id"]),
            keycodes: keycodes(pedals),
            takes_layers: false,
        }),
    }
}

pub fn cases() -> impl Iterator<Item = Case> {
    let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let more = std::env::var_os("ARC_HOST_CASES").map(PathBuf::from);
    let mut folders: Vec<PathBuf> = [Some(ours), more]
        .into_iter()
        .flatten()
        .flat_map(|root| fs::read_dir(&root).into_iter().flatten().map(|entry| entry.unwrap().path()))
        .filter(|folder| folder.join("layers.json").exists())
        .collect();
    assert!(!folders.is_empty(), "there are no cases");
    folders.sort();
    folders.into_iter().map(|folder| Case::read(&folder))
}
