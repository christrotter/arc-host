//! What this makes from a set of files against what the old host makes from the same ones.

use std::collections::BTreeMap;

use model::Setup;
use wire::files::{AppsFile, LayersFile, names_text};
use wire::gaps::MAX_LIVE_CELLS;
use wire::layers::LiveEdit;
use wire::layers_bin::{Cell, LayersBin, Source, layers_bin, read_cells, read_keycodes};
use wire::memory::live_cells;
use wire::numbers::{Built, Given};
use wire::pedals::{block, read_block};
use wire::push::{Push, push};

use crate::cases::cases;
use crate::{assert_same, assert_same_lines, bytes_of, hex, hex_bytes, hexes};

/// A setup with a line for everything in it, to show where two differ.
fn describe(setup: &Setup) -> String {
    // the keyboard's own settings aren't in these files
    let Setup { template, layers, app_place, keycodes, animations, unread, keyboard: _ } = setup;
    let mut out = vec![format!("{template:?}"), format!("{app_place:?}"), format!("{unread:?}")];
    for layer in layers {
        out.push(format!("{} {:?} {:?}", layer.name, layer.when, layer.settings));
        out.extend(layer.parts().map(|(id, part)| format!("{} {id} {part:?}", layer.name)));
    }
    out.extend(keycodes.iter().map(|k| format!("{k:?}")));
    out.extend(animations.iter().map(|a| format!("{a:?}")));
    out.join("\n")
}

#[test]
fn files_come_out_as_they_went_in() {
    for case in cases() {
        let look = case.look(&case.setup);
        let same = |what: &str, ours: String| assert_same(&case.folder, what, &ours, &case.text(what));
        same("layers.json", case.layers.text());
        same("profiles.json", case.apps.text());
        same("layer-names.json", names_text(&case.names));
        same("layers-factory.json", case.factory_file.text());

        // writing over the file finds nothing to change
        same("layers.json", case.layers.clone().write(&look));
        same("profiles.json", case.apps.clone().write(&look));

        // and the setup has all of it: written to a new file, it reads back the same
        let (layers, apps) = (LayersFile::default().write(&look), AppsFile::default().write(&look));
        let (_, mut again) = LayersFile::read(layers.as_bytes()).unwrap();
        AppsFile::read(apps.as_bytes(), &mut again).unwrap();
        assert_eq!(again.unread, [], "{}", case.folder.display());
        let lines = |setup: &Setup| {
            // three colours are written as the ones next to them
            let same = [("Hs(0, 0)", "Hs(1, 0)"), ("Hs(255, 255)", "Hs(0, 255)"), ("Hs(254, 255)", "Hs(253, 255)")];
            let all = describe(&Setup { unread: vec![], ..setup.clone() });
            same.iter().fold(all, |all, (from, to)| all.replace(from, to))
        };
        assert_same(&case.folder, "written to a new file", &lines(&again), &lines(&case.setup));
    }
}

#[test]
fn layers_bin_is_the_same() {
    for case in cases() {
        let (look, factory) = (case.look(&case.setup), case.look(&case.factory));
        let [new, built_in] =
            [(&case.layers, &look), (&case.factory_file, &factory)].map(|(file, look)| Source { file, look });
        let Built { made: ours, problems } = layers_bin(new, built_in);
        let expected = &case.expected["layers_bin"];
        assert_eq!(problems.len(), hexes(&expected["left_out"]).len(), "{}: {problems:?}", case.folder.display());
        let cells: Vec<String> = ours.cells.iter().map(hex).collect();
        assert_same_lines(&case.folder, "layers.bin's cells", &cells, &hexes(&expected["cells"]));
        assert_same(&case.folder, "layers.bin's keycodes", &hex(&ours.keycodes), expected["section"].as_str().unwrap());
        let bytes = ours.bytes();
        assert_same(&case.folder, "layers.bin's header", &hex(&bytes[..28]), expected["header"].as_str().unwrap());
        assert_eq!(LayersBin::read(&bytes), Ok(ours.clone()));
        read_cells(&ours.cells, &case.board).unwrap();
        read_keycodes(&ours.keycodes, factory.behaviours.len() as u8).unwrap();

        let cells = live_cells(built_in, new, built_in);
        let theirs: Vec<Cell> = hexes(&case.expected["live"]["cells"]).iter().map(|cell| bytes_of(cell)).collect();
        // it also sends cells that change nothing, as it doesn't know what a label, a colour or a wing panel led is when
        // the file before has none, and keys that run a keycode of which only the file says what it does
        let first = case.board.first_behaviour();
        let is_sent = |cell: &&Cell| match cell[1] {
            6 | 7 => cell[4..] != [0, 0] || cells.contains(cell),
            8 => cell[4..] != [255, 255] || cells.contains(cell),
            1 | 4 => !(first..=0x7FFF).contains(&u16::from_be_bytes([cell[4], cell[5]])) || cells.contains(cell),
            _ => true,
        };
        let theirs: Vec<Cell> = theirs.iter().filter(is_sent).copied().collect();
        let lines = |cells: &[Cell]| cells.iter().map(hex).collect::<Vec<_>>();
        assert_same_lines(&case.folder, "a live edit's cells", &lines(&cells), &lines(&theirs));
    }
}

/// What the reference packets have for a number of their own.
const NUMBER: u16 = 0x1234;

#[test]
fn live_edits_go_the_same() {
    for case in cases() {
        let live = &case.expected["live"];
        let cells: Vec<Cell> = hexes(&live["cells"]).iter().take(MAX_LIVE_CELLS).map(|cell| bytes_of(cell)).collect();
        let [from, to] = [case.factory_file.crc, case.layers.crc];
        let edit = LiveEdit { number: 7, to, from, cells };
        let packets = [vec![edit.begin(case.board.layout_id, NUMBER)], edit.rest(NUMBER)].concat();
        let packets: Vec<_> = packets.iter().map(hex).collect();
        assert_same_lines(&case.folder, "a live edit's packets", &packets, &hexes(&live["packets"]));
    }
}

#[test]
fn every_app_layer_goes_the_same() {
    for case in cases() {
        let look = case.look(&case.setup);
        let theirs = case.expected["push"].as_object().unwrap();
        let apps = case.setup.layers.iter().filter(|layer| layer.when.is_app());
        let ours = apps.map(|layer| (layer.name.as_str(), push(&look, layer).made)).chain([("", Push::default())]);
        let ours: BTreeMap<_, _> = ours.collect();
        assert_eq!(ours.len(), theirs.len(), "{}", case.folder.display());
        for (name, push) in ours {
            let packets = push.packets(NUMBER);
            let lines: Vec<_> = packets.iter().map(hex).collect();
            assert_same_lines(&case.folder, &format!("app layer {name:?}"), &lines, &hexes(&theirs[name]));
            assert_eq!(Push::read(&packets), Ok(push));
        }
    }
}

#[test]
fn the_pedals_get_the_same() {
    for case in cases() {
        let look = case.look(&case.setup);
        let Built { made: ours, problems } = block(Source { file: &case.layers, look: &look });
        let expected = &case.expected["pedals"];
        assert_eq!(problems.len(), hexes(&expected["left_out"]).len(), "{}: {problems:?}", case.folder.display());
        let theirs = hex_bytes(expected["block"].as_str().unwrap());
        // what they say first, as that shows where they differ
        let lines = |block: &[u8]| {
            let line = |(layer, given): (u8, Given)| {
                given.into_iter().map(move |(field, number)| format!("{layer} {field:?} {number:?}"))
            };
            read_block(block).unwrap().into_iter().flat_map(line).collect::<Vec<_>>()
        };
        assert_same_lines(&case.folder, "the pedals' block", &lines(&ours), &lines(&theirs));
        assert_same(&case.folder, "the pedals' block's bytes", &hex(&ours), &hex(&theirs));
    }
}
