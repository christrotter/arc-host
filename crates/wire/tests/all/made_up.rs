//! A small made-up keyboard with a setup of a few layers, for tests that change some of it.

use model::*;
use wire::files::{AppsFile, LayersFile, SetupFiles};
use wire::ident::Product;
use wire::layer_cells::{layer_cells, read_layer, sum};
use wire::layer_files::{self, FileKind, layer_file};
use wire::layers::SetLayer;
use wire::layers_bin::{LayersBin, Source, layers_bin, read_cells, read_keycodes};
use wire::numbers::{Built, Field, Given, Number};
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
        shows_volume: false,
        has_volume_rest: false,
        has_scroll_speed: false,
        has_motor_timing: false,
        pedals: Some(Pedals { layout_id: 0x5678, keycodes: [("PD_NEXT".into(), 0x7E40)].into(), takes_layers: false }),
    }
}

/// The same with the newest firmware.
pub fn new_board() -> Board {
    let [.., newest] = boards();
    newest
}

/// The keyboard and the pedals each with old firmware and with new.
pub fn boards() -> [Board; 8] {
    // the keyboard's before 6.0, 6.0, 6.7 and 6.15, which has all of it
    let keyboards = [[false; 3], [true, false, false], [true, true, false], [true; 3]];
    let both = keyboards.map(|keyboard| [(keyboard, false), (keyboard, true)]);
    let [[a, b], [c, d], [e, f], [g, h]] = both;
    [a, b, c, d, e, f, g, h].map(|([has_layer_files, shows_volume, has_volume_rest], takes_layers)| {
        let pedals = board().pedals.map(|pedals| Pedals { takes_layers, ..pedals });
        Board { has_layer_files, shows_volume, has_volume_rest, has_scroll_speed: has_volume_rest, pedals, ..board() }
    })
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
                assert_eq!(
                    (id, numbers),
                    (look.board.layout_id, layer_cells(Product::Keyboard, look, layer).made.as_flattened())
                );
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
    let board = ours.look.board;
    let (is_new, is_app) = (board.has_layer_files, layer.when.is_app());
    let older = || {
        let Built { made, problems } = push(ours.look, layer);
        (Push::read(&made.packets(7)).unwrap().given(), problems)
    };
    let (mut given, mut problems) = match (is_new, is_app) {
        (true, _) => send_whole(Product::Keyboard, ours, layer),
        (false, true) => older(),
        (false, false) => {
            let keyboards = layers_bin(ours, factory);
            let file = LayersBin::read(&keyboards.made.bytes()).unwrap();
            read_keycodes(&file.keycodes, factory.look.behaviours.len() as u8).unwrap();
            let mut all = read_cells(&file.cells, board).unwrap();
            (all.remove(&number_of(board, layer).unwrap()).unwrap_or_default(), keyboards.problems)
        }
    };
    let (of_pedals, theirs) = match (board.has_older_pedals(), is_app) {
        (false, _) => send_whole(Product::Pedals, ours, layer),
        // it's one push for both
        (true, true) if !is_new => return (given, problems),
        (true, true) => older(),
        (true, false) => {
            let Built { made, problems } = block(ours);
            (read_block(&made).unwrap().remove(&number_of(board, layer).unwrap()).unwrap(), problems)
        }
    };
    // what they have of the layer's own is a copy, and an older block only has the animation's targets that they show
    let mine = |field: &Field| given.get(field).copied().filter(|number| *number != Number::unset(*field));
    for (field, number) in of_pedals.iter().filter(|(field, _)| matches!(field, Field::Own(_))) {
        let expected = match (mine(field), *number) {
            (Some(Number::LayerAnimation(Some((animation, targets)))), _) if board.has_older_pedals() && !is_app => {
                Number::LayerAnimation(Some((animation, targets & 3)).filter(|(_, targets)| *targets != 0))
            }
            (mine, _) => mine.unwrap_or(Number::unset(*field)),
        };
        // the older firmware has other numbers for white
        let has_other_white = is_new == board.has_older_pedals() && *field == Field::Own(LayerField::Colour);
        assert!(*number == expected || has_other_white, "{field:?}: {number:?}, not {expected:?}");
    }
    given.extend(of_pedals.into_iter().filter(|(field, _)| matches!(field, Field::Of(..))));
    for problem in theirs {
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    (given, problems)
}

/// The packets for a board that takes every kind of layer in one way.
fn send_whole(on: Product, ours: Source, layer: &Layer) -> (Given, Vec<Problem>) {
    let Built { made: cells, problems } = layer_cells(on, ours.look, layer);
    let packets = SetLayer { number: 3, layer: 1, cells: &cells }.packets(ours.look.board.layout_id, 9);
    let [begin, some @ .., done] = &packets[..] else { panic!("there's a first and a last") };
    assert_eq!((begin[6], begin[7], done[6]), (3, 1, 3));
    assert_eq!(begin[8..12], sum(&cells).to_be_bytes());
    let arrived: Vec<_> =
        some.iter().flat_map(|packet| packet[8..].as_chunks::<6>().0[..packet[7] as usize].to_vec()).collect();
    assert_eq!(arrived, cells);
    assert!(cells.is_sorted() && cells.iter().all(|cell| Some(cell[0]) == number_of(ours.look.board, layer)));
    (read_layer(on, &arrived).unwrap(), problems)
}

fn number_of(board: &Board, layer: &Layer) -> Option<u8> {
    if layer.when.is_app() { board.app_place() } else { board.layer(&layer.name) }
}
