//! From one setup to another: what the keyboard has after it, by its file and by a live edit, is what the new setup says.
//! Each case's setup, the factory's and one with half of each stand in for before, after and what's built in.

use std::collections::BTreeMap;

use model::{Layer, Setup, When};
use wire::files::LayersFile;
use wire::layers_bin::{Cell, Source, layers_bin};
use wire::memory::{Memory, Place, live_cells};
use wire::numbers::Field;

use crate::cases::{Case, cases};

/// A setup with every other field of its layers, and the names it hasn't got, from another.
fn mix(ours: &Setup, theirs: &Setup) -> Setup {
    let mut out = ours.clone();
    let nothing = Layer::new("", When::Key);
    for layer in &mut out.layers {
        let theirs = theirs.layer(&layer.name).unwrap_or(&nothing);
        for field in Field::all().step_by(2) {
            match field {
                Field::Own(own) => match theirs.settings.get(own) {
                    Some(value) => layer.settings.set(value),
                    None => layer.settings.clear(own),
                },
                Field::Of(part, of) => match theirs.get(part, of) {
                    Some(value) => layer.set(part, value).unwrap(),
                    None => layer.clear(part, of),
                },
            }
        }
    }
    let missing = theirs.keycodes.iter().filter(|(name, _)| !ours.keycodes.contains_key(*name));
    out.keycodes.extend(missing.map(|(name, does)| (name.clone(), does.clone())));
    let missing = theirs.animations.iter().filter(|(name, _)| !ours.animations.contains_key(*name));
    out.animations.extend(missing.map(|(name, preset)| (name.clone(), preset.clone())));
    out
}

/// What shows at each place, with an animation itself instead of its number: two tables can have them in another order.
fn shown(memory: &Memory) -> BTreeMap<Place, Vec<[u8; 2]>> {
    let animation = |number: u8| (0..6).map(move |field| memory.cells[&[0, 10, number, field]]);
    let mut out = BTreeMap::new();
    for (place, &[a, b]) in &memory.cells {
        match place[1] {
            10 => {}
            9 | 11 if a == 255 => {}
            12 if b == 0 => {}
            9 | 11 => _ = out.insert(*place, animation(a).chain([[0, b]]).collect()),
            _ => _ = out.insert(*place, vec![[a, b]]),
        }
    }
    out
}

fn assert_same(what: &str, ours: &Memory, theirs: &Memory, is_left: impl Fn(&Place) -> bool) {
    let (ours, theirs) = (shown(ours), shown(theirs));
    for place in ours.keys().chain(theirs.keys()).filter(|place| is_left(place)) {
        assert_eq!(ours.get(place), theirs.get(place), "{what}: {place:?}");
    }
}

/// Runs something with a case's setup, the factory's and one between them.
fn with_three(case: &Case, run: impl Fn([Source; 3])) {
    let mut file = case.layers.clone();
    let text = file.write(&case.look(&mix(&case.setup, &case.factory)));
    let (file, mixed) = LayersFile::read(text.as_bytes()).unwrap();
    let looks = [&case.setup, &case.factory, &mixed].map(|setup| case.look(setup));
    run([(&case.layers, &looks[0]), (&case.factory_file, &looks[1]), (&file, &looks[2])]
        .map(|(file, look)| Source { file, look }));
}

#[test]
fn a_file_makes_it_what_the_setup_says() {
    for case in cases() {
        with_three(&case, |setups| {
            for (at, factory) in setups.iter().enumerate() {
                for (of, ours) in setups.iter().enumerate() {
                    let mut keyboard = Memory::built_in(factory.look);
                    keyboard.take(&layers_bin(*ours, *factory).made.cells, &case.board).unwrap();
                    let says = Memory::built_in(ours.look);
                    // what can't be looked up stays as it was built in
                    let what = format!("{}: {of} over {at}", case.folder.display());
                    assert_same(&what, &keyboard, &says, |place| says.cells.contains_key(place));
                }
            }
        });
    }
}

#[test]
fn a_live_edit_shows_what_its_files_will() {
    for case in cases() {
        let first = case.board.first_behaviour();
        with_three(&case, |setups| {
            let factory = setups[1];
            let files = setups.map(|source| layers_bin(source, factory).made);
            let with = |cells: &[Cell]| {
                let mut keyboard = Memory::built_in(factory.look);
                keyboard.take(cells, &case.board).unwrap();
                keyboard
            };
            for (from, old) in setups.iter().enumerate() {
                for (to, new) in setups.iter().enumerate() {
                    let what = format!("{}: {from} to {to}", case.folder.display());
                    let cells = live_cells(*old, *new, factory);
                    assert!(from != to || cells.is_empty(), "{what}: nothing has changed");
                    let (mut live, after) = (with(&files[from].cells), with(&files[to].cells));
                    live.take(&cells, &case.board).unwrap();
                    // the keys that run something wait for the file, if what they run has changed
                    let has_changed = files[from].keycodes != files[to].keycodes;
                    let waits = |place: &Place| match after.cells.get(place) {
                        Some(keycode) if matches!(place[1], 1 | 4) => {
                            has_changed && (first..=0x7FFF).contains(&u16::from_be_bytes(*keycode))
                        }
                        // a random factory file can have a keycode that there isn't
                        None => matches!(place[1], 1 | 4),
                        _ => false,
                    };
                    assert_same(&what, &live, &after, |place| !waits(place));
                    assert!(
                        !cells.iter().any(|cell| waits(&[cell[0], cell[1], cell[2], cell[3]])),
                        "{what}: too early"
                    );
                }
            }
        });
    }
}
