//! A small made-up keyboard with a setup of a few layers, for tests that change some of it.

use model::*;
use wire::files::{AppsFile, LayersFile, SetupFiles};
use wire::layer_cells::{layer_cells, read_layer, sum};
use wire::layer_files::{self, FileKind, layer_file};
use wire::layers::SetLayer;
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
        has_layer_files: false,
        pedals: Some(Pedals { layout_id: 0x5678, keycodes: [("PD_NEXT".into(), 0x7E40)].into() }),
    }
}

/// The same with firmware 6.0.
pub fn new_board() -> Board {
    Board { has_layer_files: true, ..board() }
}

/// The files on the keyboard.
#[derive(Clone)]
pub struct Files {
    pub layers: LayersFile,
    pub apps: AppsFile,
    /// those of firmware 6.0
    pub each: SetupFiles,
}

impl Files {
    pub fn new(look: &Lookup) -> Files {
        let mut files = Files { layers: LayersFile::default(), apps: AppsFile::default(), each: SetupFiles::default() };
        files.save(look);
        files
    }

    /// Writes a setup, and gives what the files say then.
    pub fn save(&mut self, look: &Lookup) -> Setup {
        if look.board.has_layer_files {
            let files = self.each.write(look).made;
            let (again, setup) = SetupFiles::read(&files).unwrap();
            assert_eq!(setup.unread, []);
            let second = again.clone().write(&Lookup::new(&setup, look.names, look.board, look.os)).made;
            for (name, bytes) in &files {
                let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
                assert_eq!(text(&second[name]), text(bytes), "{name} stays the same");
            }
            for layer in &setup.layers {
                let (id, numbers, _) = layer_files::parts(FileKind::Layer, &files[&layer_file(&layer.name)]).unwrap();
                assert_eq!((id, numbers), (look.board.layout_id, layer_cells(look, layer).made.as_flattened()));
            }
            return setup;
        }
        let (layers, apps) = (self.layers.write(look), self.apps.write(look));
        let (_, mut setup) = LayersFile::read(layers.as_bytes()).unwrap();
        AppsFile::read(apps.as_bytes(), &mut setup).unwrap();
        assert_eq!(setup.unread, []);
        setup
    }
}

/// What the boards are given for a layer, from the bytes that go to them, and what was reported.
pub fn send(ours: Source, factory: Source, layer: &Layer) -> (Given, Vec<Problem>) {
    if ours.look.board.has_layer_files {
        return send_whole(ours, layer);
    }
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

/// The same with firmware 6.0: every layer goes to the keyboard in one way, and the pedals still get theirs as before.
fn send_whole(ours: Source, layer: &Layer) -> (Given, Vec<Problem>) {
    let Built { made: cells, mut problems } = layer_cells(ours.look, layer);
    let packets = SetLayer { number: 3, layer: 1, cells: &cells }.packets(ours.look.board.layout_id, 9);
    let [begin, some @ .., done] = &packets[..] else { panic!("there's a first and a last") };
    assert_eq!((begin[6], begin[7], done[6]), (3, 1, 3));
    assert_eq!(begin[8..12], sum(&cells).to_be_bytes());
    let arrived: Vec<_> =
        some.iter().flat_map(|packet| packet[8..].as_chunks::<6>().0[..packet[7] as usize].to_vec()).collect();
    assert_eq!(arrived, cells);
    assert!(cells.is_sorted() && cells.iter().all(|cell| Some(cell[0]) == number_of(ours.look.board, layer)));

    let mut given = read_layer(&arrived).unwrap();
    let of_pedals = if layer.when.is_app() {
        let Built { made, problems: theirs } = push(ours.look, layer);
        problems.extend(theirs);
        made.given()
    } else {
        let Built { made, problems: theirs } = block(ours);
        problems.extend(theirs);
        read_block(&made).unwrap().remove(&number_of(ours.look.board, layer).unwrap()).unwrap()
    };
    given.extend(of_pedals.into_iter().filter(|(field, _)| matches!(field, wire::numbers::Field::Of(..))));
    (given, problems)
}

fn number_of(board: &Board, layer: &Layer) -> Option<u8> {
    if layer.when.is_app() { board.app_place() } else { board.layer(&layer.name) }
}
