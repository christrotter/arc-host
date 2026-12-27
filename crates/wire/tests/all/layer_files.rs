//! The files of firmware 6.0. That every field gets to the keyboard in them is in `every_field`.

use std::collections::BTreeMap;
use std::process::Command;

use model::*;
use serde_json::{Value, json};
use wire::files::{SetupFiles, layers_in, with_real_colours};
use wire::ident::Product;
use wire::layer_cells::layer_cells;
use wire::layer_files::{FileKind, Files, KEYCODES, SETUP, file, layer_file, listed, parts};
use wire::layers_bin::{Source, all_cells, read_keycodes};
use wire::numbers::{Field, Number};
use wire::packet::crc32;

use crate::cases::cases;
use crate::made_up::{names, new_board, send, setup};

fn write(setup: &Setup, files: &mut SetupFiles) -> Files {
    files.write(&Lookup::new(setup, &names(), &new_board(), Os::MacOs)).made
}

fn json_of(kind: FileKind, bytes: &[u8]) -> Value {
    serde_json::from_slice(parts(kind, bytes).unwrap().2).unwrap()
}

/// A file with other JSON, and the `setup` that lists it.
fn changed(files: &Files, name: &str, kind: FileKind, change: impl FnOnce(&mut Value)) -> Files {
    let mut files = files.clone();
    let (id, numbers, _) = parts(kind, &files[name]).unwrap();
    let mut json = json_of(kind, &files[name]);
    change(&mut json);
    files.insert(name.into(), file(kind, id, numbers, &json.to_string()));
    files
}

#[test]
fn a_file_for_each_layer_and_setup_lists_them() {
    let files = write(&setup(), &mut SetupFiles::default());
    let own = ["_QWERTY", "_MOUSE", "_NAV", "Atlas"].map(layer_file);
    let names: Vec<_> = files.keys().map(String::as_str).collect();
    let mut expected: Vec<_> = own.iter().map(String::as_str).chain([KEYCODES, SETUP]).collect();
    expected.sort();
    assert_eq!(names, expected);
    assert_eq!(layers_in(&files[SETUP]).unwrap(), ["_QWERTY", "_MOUSE", "_NAV", "Atlas"]);

    let (id, list, _) = parts(FileKind::Setup, &files[SETUP]).unwrap();
    assert_eq!(id, 0, "its numbers are the same on any keyboard");
    for (name, bytes) in files.iter().filter(|(name, _)| *name != SETUP) {
        assert_eq!(listed(list, name), Some(crc32(bytes)), "{name}");
    }
    assert_eq!(listed(list, "l-other-0000"), None);
    assert!(files.keys().all(|name| name.len() <= wire::storage::MAX_NAME));
}

#[test]
fn names_that_look_alike_have_files_of_their_own() {
    let names = ["Visual Studio Code", "Visual Studio C++", "Visual Studio Community", "é", "è", ""].map(layer_file);
    assert_eq!(names[0], format!("l-Visual-Studio--{:04x}", crc32(b"Visual Studio Code") as u16));
    for (at, name) in names.iter().enumerate() {
        assert!(!names[..at].contains(name) && name.len() <= 21, "{name}");
    }
}

#[test]
fn a_damaged_file_is_never_taken() {
    let files = write(&setup(), &mut SetupFiles::default());
    let name = layer_file("_NAV");
    let whole = &files[&name];
    let numbers = 16 + parts(FileKind::Layer, whole).unwrap().1.len();
    for at in (0..6).chain(12..numbers) {
        let mut bytes = whole.clone();
        bytes[at] ^= 4;
        assert!(parts(FileKind::Layer, &bytes).is_err(), "byte {at}");
    }
    for length in 0..numbers {
        assert!(parts(FileKind::Layer, &whole[..length]).is_err(), "{length} bytes");
    }
    assert!(parts(FileKind::Keycodes, whole).is_err(), "it's another kind");

    // the others are still there, and the setup says which one isn't
    let mut files = files.clone();
    files.remove(&name);
    let (_, setup) = SetupFiles::read(&files).unwrap();
    assert_eq!(setup.layers.len(), 3);
    assert_eq!(setup.unread.iter().map(|problem| &problem.at).collect::<Vec<_>>(), [&Place::Layer("_NAV".into())]);
}

#[test]
fn what_this_version_doesnt_know_stays() {
    let mut files = write(&setup(), &mut SetupFiles::default());
    let nav = layer_file("_NAV");
    files = changed(&files, &nav, FileKind::Layer, |json| {
        json["shine"] = json!(3);
        json["parts"] = json!({"R_R1_C4": {"key": "KC_A", "spin": "fast"}, "NOSE": {"key": "KC_B"}});
        json["settings"]["mood"] = json!("calm");
    });
    files = changed(&files, SETUP, FileKind::Setup, |json| json["later"] = json!([1]));
    files = changed(&files, KEYCODES, FileKind::Keycodes, |json| json["keycodes"]["ODD"] = json!({"kind": "sing"}));

    let (mut read, mut setup) = SetupFiles::read(&files).unwrap();
    assert_eq!(setup.unread.len(), 6, "{:?}", setup.unread);
    let nav_layer = setup.layer_mut("_NAV").unwrap();
    let part = PartId::from_name("R_R1_C4").unwrap();
    assert_eq!(nav_layer.get(part, PartField::Key), Some(PartValue::Key(Keycode("KC_A".into()))));
    nav_layer.set(part, PartValue::Key(Keycode("KC_C".into()))).unwrap();
    let again = write(&setup, &mut read);
    let layer = json_of(FileKind::Layer, &again[&nav]);
    assert_eq!((&layer["shine"], &layer["settings"]["mood"]), (&json!(3), &json!("calm")));
    assert_eq!(layer["parts"], json!({"R_R1_C4": {"key": "KC_C", "spin": "fast"}, "NOSE": {"key": "KC_B"}}));
    assert_eq!(json_of(FileKind::Setup, &again[SETUP])["later"], json!([1]));
    assert_eq!(json_of(FileKind::Keycodes, &again[KEYCODES])["keycodes"]["ODD"], json!({"kind": "sing"}));
}

#[test]
fn a_layer_from_a_later_version_stays_as_it_is() {
    let files = write(&setup(), &mut SetupFiles::default());
    let atlas = layer_file("Atlas");
    let files = changed(&files, &atlas, FileKind::Layer, |json| json["version"] = json!(2));
    let (mut read, mut setup) = SetupFiles::read(&files).unwrap();
    assert!(setup.layer("Atlas").is_none() && setup.is_unread(&Place::Layer("Atlas".into())));
    let again = write(&setup, &mut read);
    assert_eq!(again[&atlas], files[&atlas]);
    assert_eq!(layers_in(&again[SETUP]).unwrap(), ["_QWERTY", "_MOUSE", "_NAV", "Atlas"]);
    assert_eq!(listed(parts(FileKind::Setup, &again[SETUP]).unwrap().1, &atlas), Some(crc32(&files[&atlas])));

    // until somebody makes another one with its name
    setup.unread.clear();
    let again = write(&setup, &mut read);
    assert!(!again.contains_key(&atlas) && !layers_in(&again[SETUP]).unwrap().contains(&"Atlas".to_string()));

    // the setup itself can't be left alone
    let newer = changed(&files, SETUP, FileKind::Setup, |json| json["version"] = json!(2));
    assert_eq!(SetupFiles::read(&newer).unwrap_err(), "setup is version 2, and this app only reads version 1");
}

#[test]
fn every_layer_has_room_for_as_many_animations() {
    let names = ["_QWERTY", "_NAV", "Atlas"];
    let mut setup = setup();
    for name in names {
        let keys = PartId::all().filter(|part| part.kind() == PartKind::Key && part.index() < MAIN_LEDS);
        for (number, part) in keys.take(33).enumerate() {
            let tuning = Tuning { period: Some(1000 + number as u32), ..Default::default() };
            let animation = PartValue::Animation(PartAnimation { preset: "Glow".into(), tuning });
            setup.layer_mut(name).unwrap().set(part, animation).unwrap();
        }
    }
    let (names_of, board) = (crate::made_up::names(), new_board());
    let look = Lookup::new(&setup, &names_of, &board, Os::MacOs);
    for name in names {
        let built = layer_cells(Product::Keyboard, &look, setup.layer(name).unwrap());
        assert_eq!(built.problems.len(), 1, "{name}: only the last one is too many");
        assert_eq!(built.made.iter().filter(|cell| cell[1] == 10).count(), 32 * 6, "{name}");
    }
}

#[test]
fn an_app_layer_without_a_colour_has_the_one_of_its_place() {
    let mut setup = setup();
    setup.app_place.as_mut().unwrap().colour = Some(Colour::Hs(Hs(20, 30)));
    let (names, board) = (names(), new_board());
    let look = Lookup::new(&setup, &names, &board, Os::MacOs);
    let colour = |name: &str| {
        let cells = layer_cells(Product::Keyboard, &look, setup.layer(name).unwrap()).made;
        cells.into_iter().find(|cell| cell[1] == 6).map(|cell| [cell[4], cell[5]])
    };
    assert_eq!(colour("Atlas"), Some([20, 30]));
    assert_eq!(colour("_NAV"), None);
}

/// A setup from a keyboard with the firmware before says the same to one with 6.0.
#[test]
fn the_older_files_give_the_same_layers() {
    for case in cases() {
        let new_board = Board { has_layer_files: true, ..case.board.clone() };
        let moved = with_real_colours(case.setup.clone(), &case.names, Os::MacOs);
        let look = Lookup::new(&moved, &case.names, &new_board, Os::MacOs);
        let files = SetupFiles::default().write(&look).made;
        let (_, read) = SetupFiles::read(&files).unwrap();
        assert_eq!(read.unread, []);
        assert_eq!((&read.template, &read.app_place), (&case.setup.template, &case.setup.app_place));
        assert_eq!((&read.keycodes, read.layers.len()), (&case.setup.keycodes, case.setup.layers.len()));
        read_keycodes(parts(FileKind::Keycodes, &files[KEYCODES]).unwrap().1, 0).unwrap();

        let (old, factory) = (case.look(&case.setup), case.look(&case.factory));
        let [ours, factory] =
            [(&case.layers, &old), (&case.factory_file, &factory)].map(|(file, look)| Source { file, look });
        let look = Lookup::new(&read, &case.names, &new_board, Os::MacOs);
        for layer in read.layers.iter().filter(|layer| layer.when.is_app()) {
            let (mut before, _) = send(ours, factory, case.setup.layer(&layer.name).unwrap());
            let (mut after, left_out) = send(Source { file: &case.layers, look: &look }, factory, layer);
            before.retain(|field, number| *number != Number::unset(*field));
            // what the old way had no room for, or no number, is there now
            let of_place = Number::Colour(None);
            // it keeps other ones than before of an animation too many
            let is_there = |field: Field| !left_out.iter().any(|problem| problem.at == field.on(&layer.name));
            for (field, number) in before.into_iter().filter(|(field, _)| is_there(*field)) {
                assert_eq!(
                    after.remove(&field).map(plain),
                    Some(plain(number)),
                    "{}: {}",
                    case.folder.display(),
                    field.on(&layer.name)
                );
            }
            after.retain(|_, number| *number != of_place);
        }
        // the keyboard's own layers, but for the leds that had white for the base effect
        let (before, after) = (all_cells(ours.look), read.layers.iter().filter(|layer| !layer.when.is_app()));
        let after: BTreeMap<_, _> = after
            .flat_map(|layer| layer_cells(Product::Keyboard, &look, layer).made)
            .map(|[layer, kind, index, sub, a, b]| ([layer, kind, index, sub], [a, b]))
            .collect();
        for [layer, kind, index, sub, a, b] in before.into_iter().filter(|cell| !matches!(cell[1], 9..=11)) {
            let is_unset = matches!(kind, 1 | 4) && [a, b] == [0, 1]
                || matches!(kind, 2 | 3 | 5 | 8 | 13..=16) && [a, b] == [255, 255]
                || matches!(kind, 7 | 12) && [a, b] == [0, 0]
                || case.board.app_place() == Some(layer)
                || kind == 6 && b == 0;
            if !is_unset {
                let at = [layer, kind, index, sub];
                let near = matches!(kind, 2 | 3 | 5 | 6 | 8).then(|| wire::numbers::as_colour(Hs(a, b)));
                let expected = near
                    .filter(|_| [a, b] != [0, 0] && (kind == 6 || [a, b] != [254, 255]))
                    .map_or([a, b], |hs| [hs.0, hs.1]);
                assert_eq!(after.get(&at), Some(&expected), "{}: {at:?}", case.folder.display());
            }
        }
    }
}

/// Without saturation every hue is white, and two reds become the ones next to them.
fn plain(number: Number) -> Number {
    use wire::numbers::LedNumber;
    let white = |hs: Hs| if hs.1 == 0 { Hs(0, 0) } else { wire::numbers::as_colour(hs) };
    let all = |a: Animation| Animation { colour: a.colour.map(white), colour2: a.colour2.map(white), ..a };
    match number {
        Number::Animation(animation) => Number::Animation(animation.map(all)),
        Number::LayerAnimation(of) => Number::LayerAnimation(of.map(|(animation, targets)| (all(animation), targets))),
        Number::Led(LedNumber::Colour(hs)) => Number::Led(LedNumber::Colour(white(hs))),
        Number::Colour(colour) => Number::Colour(colour.map(white)),
        other => other,
    }
}

#[test]
fn white_by_name_was_the_base_effect_and_looks_as_it_did() {
    let part = |name: &str| PartId::from_name(name).unwrap();
    let white = || Led::Colour(Colour::Named("WHITE".into()));
    let (key, ring, toe) = (part("R_R1_C4"), part("L_RING"), part("PEDAL_L_TOE"));
    let mut setup = setup();
    for name in ["_NAV", "Atlas"] {
        for part in [key, ring, toe] {
            setup.layer_mut(name).unwrap().set(part, PartValue::Led(white())).unwrap();
        }
    }
    let moved = with_real_colours(setup, &names(), Os::MacOs);
    let led = |layer: &str, part| moved.layer(layer).unwrap().get(part, PartField::Led);
    assert_eq!(
        [key, ring, toe].map(|part| led("_NAV", part)),
        [Led::Base, Led::Base, white()].map(|led| Some(PartValue::Led(led)))
    );
    assert_eq!(
        [key, ring, toe].map(|part| led("Atlas", part)),
        [Led::Base, white(), white()].map(|led| Some(PartValue::Led(led)))
    );
}

/// The firmware's own code reads the same from these files. `ARC_KEYBOARD_FIRMWARE` names its folder.
#[test]
fn the_firmware_reads_them_the_same() {
    let Some(folder) = std::env::var_os("ARC_KEYBOARD_FIRMWARE") else { return };
    let run = |arguments: &[&str]| {
        let script = std::path::Path::new(&folder).join("claude-tools/layers-test/run.sh");
        let out = Command::new(script).args(arguments).output().unwrap();
        assert!(out.status.success(), "{arguments:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    };
    let out = std::env::temp_dir().join(format!("arc-layer-files-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    for case in cases() {
        let board = Board { has_layer_files: true, ..case.board.clone() };
        let look = Lookup::new(&case.setup, &case.names, &board, Os::MacOs);
        let files = SetupFiles::default().write(&look).made;
        for (name, bytes) in &files {
            std::fs::write(out.join(name), bytes).unwrap();
        }
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        for layer in &case.setup.layers {
            let name = layer_file(&layer.name);
            assert_eq!(run(&["name", &layer.name]).trim(), name);
            assert_eq!(run(&["setup", &path(SETUP), &name]).trim(), format!("{:08x}", crc32(&files[&name])));
            let cells = layer_cells(Product::Keyboard, &look, layer).made;
            let number = if layer.when.is_app() { board.app_place() } else { board.layer(&layer.name) }.unwrap();
            let theirs = run(&["cells", &path(&name), &number.to_string()]);
            assert_eq!(theirs.lines().collect::<Vec<_>>(), cells.iter().map(crate::hex).collect::<Vec<_>>());
            // the pedals have no files, but their part of a layer is read by the same code
            let cells = layer_cells(Product::Pedals, &look, layer).made;
            let bytes = file(FileKind::Layer, board.layout_id, cells.as_flattened(), "");
            std::fs::write(out.join("pedals"), bytes).unwrap();
            let theirs = run(&["pedal-cells", &path("pedals"), &number.to_string()]);
            assert_eq!(theirs.lines().collect::<Vec<_>>(), cells.iter().map(crate::hex).collect::<Vec<_>>());
        }
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// Firmware 6.5 had a field of its own for what's an animation now.
#[test]
fn the_volume_of_firmware_6_5_becomes_the_animation() {
    let part = PartId::from_name("L_RING").unwrap();
    let files = write(&setup(), &mut SetupFiles::default());
    let file = layer_file("_NAV");
    let old = changed(&files, &file, FileKind::Layer, |json| json["parts"]["L_RING"] = json!({"volume": true}));
    let (mut again, read) = SetupFiles::read(&old).unwrap();
    assert_eq!(read.unread, []);
    let volume = PartAnimation { preset: VOLUME.into(), tuning: Tuning::default() };
    assert_eq!(read.layer("_NAV").unwrap().get(part, PartField::Animation), Some(PartValue::Animation(volume)));
    let json = json_of(FileKind::Layer, &write(&read, &mut again)[&file]);
    assert_eq!(json["parts"]["L_RING"], json!({"animation": {"preset": "volume"}}));
}
