//! A small made-up keyboard with a setup of a few layers, for tests that change some of it.

use model::*;
use wire::files::{AppsFile, LayersFile};
use wire::layers_bin::{LayersBin, Source, layers_bin, read_cells, read_keycodes};
use wire::numbers::{Built, Given, Number};
use wire::pedals::{block, read_block};
use wire::push::{Push, push};

/// A layer of each kind.
pub const LAYERS: [&str; 4] = ["_QWERTY", "_MOUSE", "_NAV", "Atlas"];

pub fn when(layer: &str) -> When {
    let all = [When::Always, When::Trackball, When::Key, When::App(App::default())];
    let when = LAYERS.iter().position(|name| *name == layer).map(|at| all[at].clone()).unwrap();
    // one of each, so another kind needs a layer here
    match when {
        When::Always | When::Trackball | When::Key | When::App(_) => when,
    }
}

pub fn keycode(text: &str) -> Keycode {
    Keycode(text.into())
}

pub fn colour(name: &str) -> Colour {
    Colour::Named(name.into())
}

pub fn setup() -> Setup {
    let named = |does| NamedKeycode { does, on: Default::default(), led: None, detail: None };
    Setup {
        layers: LAYERS.map(|name| Layer::new(name, when(name))).into(),
        app_place: Some(AppPlace { name: "_APP".into(), label: None, colour: None }),
        keycodes: [
            ("COPY".into(), named(Does::Combo { mods: vec![Mod::Cmd], key: keycode("KC_C") })),
            ("HELLO".into(), named(Does::Text("hello".into()))),
        ]
        .into(),
        animations: [("Glow".into(), Preset { effect: Effect::Breathe, tuning: Tuning::default() })].into(),
        ..Default::default()
    }
}

pub fn names() -> Names {
    Names {
        colours: vec![("MOSS".into(), vec![70, 180, 120]), ("BLACK".into(), vec![0, 0, 0])],
        defines: vec![("NEXT_TAB".into(), "LCTL(KC_TAB)".into())],
        ..Default::default()
    }
}

pub fn board() -> Board {
    let layer = |name: &str| LayerName { name: name.into(), is_app_place: name == "_APP" };
    Board {
        layout_id: 0x1234,
        layers: ["_QWERTY", "_APP", "_MOUSE", "_NAV"].map(layer).into(),
        keycodes: [("FLIP".into(), 0x7E40)].into(),
        pedals: Some(Pedals { layout_id: 0x5678, keycodes: [("PD_NEXT".into(), 0x7E40)].into() }),
    }
}

/// The files on the keyboard.
#[derive(Clone)]
pub struct Files {
    pub layers: LayersFile,
    pub apps: AppsFile,
}

impl Files {
    pub fn new(look: &Lookup) -> Files {
        let mut files = Files { layers: LayersFile::default(), apps: AppsFile::default() };
        files.save(look);
        files
    }

    /// Writes a setup, and gives what the files say then.
    pub fn save(&mut self, look: &Lookup) -> Setup {
        let (layers, apps) = (self.layers.write(look), self.apps.write(look));
        let (_, mut setup) = LayersFile::read(layers.as_bytes()).unwrap();
        AppsFile::read(apps.as_bytes(), &mut setup).unwrap();
        assert_eq!(setup.unread, []);
        setup
    }
}

/// What the boards are given for a layer, from the bytes that go to them, and what was reported.
pub fn send(ours: Source, factory: Source, layer: &Layer) -> (Given, Vec<Problem>) {
    if layer.when.is_app() {
        let Built { made, problems } = push(ours.look, layer);
        return (Push::read(&made.packets(7)).unwrap().given(), problems);
    }
    let number = ours.look.board.layer(&layer.name).unwrap();
    let (keyboards, pedals) = (layers_bin(ours, factory), block(ours));
    let file = LayersBin::read(&keyboards.made.bytes()).unwrap();
    read_keycodes(&file.keycodes, factory.look.behaviours.len() as u8).unwrap();
    let mut given = read_cells(&file.cells, ours.look.board).unwrap().remove(&number).unwrap_or_default();
    for (field, number) in read_block(&pedals.made).unwrap().remove(&number).unwrap() {
        // the pedals have a copy of the layer's own animation, for their leds and fins
        if let Number::LayerAnimation(on_pedals) = number {
            let whole = match given.get(&field) {
                Some(Number::LayerAnimation(whole)) => *whole,
                _ => None,
            };
            assert_eq!(on_pedals, whole.map(|(a, targets)| (a, targets & 3)).filter(|(_, targets)| *targets != 0));
        } else {
            given.insert(field, number);
        }
    }
    (given, [keyboards.problems, pedals.problems].concat())
}
