//! What's new with firmware 6.0: a file for each layer, and `setup`, which says which of them count.

use serde_json::json;
use sim::{Fate, Power};
use wire::layer_files::RESET;
use wire::packet::Kind;

use crate::*;

/// A keyboard whose setup is in the older firmware's files still.
fn just_flashed() -> (Bench, Place) {
    let bench = Bench::default();
    let keyboard = bench.add_keyboard(made_up::just_flashed(1, times()));
    (bench, keyboard)
}

/// The same before somebody flashes it.
fn older() -> (Bench, Place) {
    let (bench, keyboard) = just_flashed();
    bench.keyboard(keyboard, |keyboard| {
        keyboard.firmware.version = [5, 50, 0];
        keyboard.other_version = Some([5, 50, 0]);
    });
    (bench, keyboard)
}

fn flash(bench: &Bench, keyboard: Place, version: [u8; 3]) {
    bench.unplug(keyboard, Power::Goes);
    bench.keyboard(keyboard, |keyboard| {
        keyboard.firmware.version = version;
        keyboard.other_version = Some(version);
    });
}

fn as_the_app_has_it(machine: &Machine, id: &str) -> Value {
    machine.setup(id).json(None)["layers"].clone()
}

/// A key's led that's named white shows the base effect with the older firmware, and that's what it's called from then on.
fn as_on_the_new_one(layers: &Value) -> Value {
    let mut layers = layers.clone();
    for layer in layers.as_array_mut().unwrap() {
        for (_, part) in layer["parts"].as_object_mut().unwrap().iter_mut().filter(|(name, _)| name.contains("_R")) {
            if part["led"] == "WHITE" {
                part["led"] = json!("___b___");
            }
        }
    }
    layers
}

/// The setup comes along to the new firmware, and flashing the old one again brings back what that had.
#[test]
fn it_moves_from_the_older_firmware_and_back() {
    let (bench, keyboard) = older();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    machine.save(&id, &[machine.change(&id, "_NAV", "R_R1_C4", "KC_F9")]).unwrap();
    let before = as_the_app_has_it(&machine, &id);
    let old_files = |bench: &Bench| {
        bench.keyboard(keyboard, |keyboard| {
            ["layers.json", "profiles.json"].map(|name| keyboard.storage().text(name).unwrap().to_string())
        })
    };
    let files = old_files(&bench);

    flash(&bench, keyboard, [6, 0, 0]);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    assert_eq!(as_the_app_has_it(&machine, &id), as_on_the_new_one(&before));
    machine.save(&id, &[machine.change(&id, "_NAV", "R_R1_C4", "KC_F10")]).unwrap();
    assert_eq!(old_files(&bench), files, "they stay as they were");

    flash(&bench, keyboard, [5, 50, 0]);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    assert_eq!(as_the_app_has_it(&machine, &id), before);
    assert_eq!(machine.key(&id, "_NAV", "R_R1_C4"), "KC_F9");

    // and the new one goes on from where it was
    flash(&bench, keyboard, [6, 0, 1]);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    assert_eq!(machine.key(&id, "_NAV", "R_R1_C4"), "KC_F10");
}

/// A keyboard that never had a setup has the factory's.
#[test]
fn a_new_keyboard_gets_its_first_files() {
    let (bench, keyboard) = just_flashed();
    bench.keyboard(keyboard, |keyboard| {
        assert!(["layers.json", "profiles.json"].iter().all(|name| keyboard.storage_mut().delete(name)));
    });
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let setup = machine.setup(&id);
    let names = |setup: &model::Setup| setup.layers.iter().map(|layer| layer.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&setup.setup), names(setup.factory()));
}

/// The cable's pulled anywhere while the first files are written.
#[test]
fn moving_can_be_cut_off() {
    let mut commits = 1;
    loop {
        let (bench, keyboard) = just_flashed();
        let machine = Machine::new(&bench);
        let mut left = commits;
        bench.on_packet(move |_, packet| {
            left -= usize::from(packet[2..4] == [Kind::Files as u8, 6] && left > 0);
            if left == 0 { Fate::UnplugsAfter(Power::Goes) } else { Fate::Arrives }
        });
        bench.plug(keyboard, machine.number);
        let id = bench.keyboard(keyboard, |keyboard| keyboard.id());
        let is_whole = || bench.keyboard(keyboard, |keyboard| keyboard.has_power() && keyboard.in_use().is_some());
        wait_until("it's cut off or done", || !bench.is_plugged_in(keyboard) || is_whole());
        let was_cut = !bench.is_plugged_in(keyboard);
        bench.off_packet();
        if was_cut {
            machine.wait_until_gone();
            machine.plug(&bench, keyboard);
        }
        wait_until_settled(&bench, keyboard);
        assert!(machine.setup(&id).setup.layer("Grove").is_some(), "cut off after {commits}");
        if !was_cut {
            break;
        }
        commits += 1;
    }
    assert!(commits > 5, "there's a file for each layer, not {commits}");
}

/// A save writes the files of the layers that it changes, and the list.
#[test]
fn only_what_changed_is_written() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let written = Arc::new(Mutex::new(Vec::new()));
    let seen = written.clone();
    bench.on_packet(move |_, packet| {
        if packet[2..4] == [Kind::Files as u8, 4] {
            seen.lock().unwrap().push(wire::packet::text(&packet[10..]));
        }
        Fate::Arrives
    });
    let take = || std::mem::take(&mut *written.lock().unwrap());
    machine.save(&id, &[machine.change(&id, "_NAV", "R_R1_C4", "KC_F9")]).unwrap();
    assert_eq!(take(), [file("_NAV"), SETUP.into()]);
    // an app layer is saved in the same way
    machine.save(&id, &[machine.change(&id, "Grove", "R_R1_C4", "KC_F9")]).unwrap();
    assert_eq!(take(), [file("Grove"), SETUP.into()]);
    // and nothing's written when it's plugged in again
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    assert_eq!(take(), Vec::<String>::new());
}

#[test]
fn a_layer_that_goes_takes_its_file_along() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    assert!(texts(&bench, keyboard).contains_key(&file("Grove")));
    let setup = machine.setup(&id).json(None);
    let was = setup["layers"].as_array().unwrap().iter().find(|layer| layer["name"] == "Grove").unwrap().clone();
    let mut change = json!({"layer": "Grove", "was": was, "now": null});
    change["was"].as_object_mut().unwrap().remove("name");
    machine.save(&id, &[change]).unwrap();
    assert!(!texts(&bench, keyboard).contains_key(&file("Grove")));
    wait_until_settled(&bench, keyboard);
}

/// Somebody resets the layers on the keyboard's own screen. Its own are the factory's then, and the app layers stay.
#[test]
fn a_reset_on_the_keyboard_goes_into_the_setup() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    machine.save(&id, &[machine.change(&id, "_NAV", "R_R1_C4", "KC_F9")]).unwrap();
    bench.keyboard(keyboard, |keyboard| keyboard.reset_layers());
    let is_there = || bench.keyboard(keyboard, |keyboard| keyboard.storage().get(RESET).is_some());
    wait_until("the reset is done", || !is_there());
    wait_until("the app has it", || machine.key(&id, "_NAV", "R_R1_C4") != "KC_F9");
    wait_until_settled(&bench, keyboard);
    let setup = machine.setup(&id);
    assert_eq!(setup.setup.layer("_NAV"), setup.factory().layer("_NAV"));
    assert!(setup.setup.layer("Grove").is_some());
    // it was one with the cable out too
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    assert!(machine.setup(&id).setup.layer("Grove").is_some());
}

/// It was unplugged after it had the edit and before it had its file, so it showed what it doesn't have.
#[test]
fn an_edit_that_was_never_saved_does_not_stay() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let (before, files) = (shown(&bench, keyboard), texts(&bench, keyboard));
    bench.on_packet(|_, packet| {
        if packet[2..4] == [Kind::Files as u8, 5] { Fate::UnplugsFirst(Power::Stays) } else { Fate::Arrives }
    });
    let refused = machine.save(&id, &[machine.change(&id, "_QWERTY", "L_R1_C2", "KC_F9")]);
    assert_eq!(refused, Err(NotSaved::Failed("it was unplugged".into())));
    bench.off_packet();
    assert_ne!(shown(&bench, keyboard), before);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    wait_until("it shows what its files have", || shown(&bench, keyboard) == before);
    assert_eq!(texts(&bench, keyboard), files);
}

/// Another program wrote a file, or one was lost.
#[test]
fn what_isnt_right_is_put_right() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let files = texts(&bench, keyboard);
    // a layer's file that the setup doesn't list
    bench.keyboard(keyboard, |keyboard| keyboard.storage_mut().put(&file("_NAV"), vec![1, 2, 3], 2, b"other"));
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    wait_until("the right one is there again", || texts(&bench, keyboard) == files);
    // one that's gone, with every version of it
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    bench.keyboard(keyboard, |keyboard| assert!(keyboard.storage_mut().delete(&file("_NAV"))));
    machine.plug(&bench, keyboard);
    wait_until("this computer still had it", || texts(&bench, keyboard) == files);
    wait_until_settled(&bench, keyboard);
    assert_eq!(machine.setup(&id).setup.unread, []);
}

/// Named keycodes are numbers in the keyboard's file, so a new one can change the others'. Then nothing shows until all
/// of the files are there.
#[test]
fn keycodes_with_new_numbers_come_all_at_once() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let sets = Arc::new(AtomicU32::new(0));
    let count = sets.clone();
    let place = bench.keyboard(keyboard, |keyboard| keyboard.firmware.board.app_place().unwrap());
    bench.on_packet(move |_, packet| {
        let is_own = packet[2..4] == [Kind::Layers as u8, 8] && packet[7] != place;
        count.fetch_add(u32::from(is_own), Ordering::Relaxed);
        Fate::Arrives
    });
    let new = json!({"keycode": "AAA", "was": null, "now": {"kind": "text", "text": "first of all"}});
    machine.save(&id, &[new, machine.change(&id, "_NAV", "R_R1_C4", "AAA")]).unwrap();
    assert_eq!(sets.load(Ordering::Relaxed), 0);
    wait_until_settled(&bench, keyboard);
    assert_eq!(machine.key(&id, "_NAV", "R_R1_C4"), "AAA");
}

/// A backup from the older firmware can be put back on the new one, and the other way round.
#[test]
fn a_backup_from_the_other_firmware_can_be_put_back() {
    let (bench, keyboard) = older();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let before = as_the_app_has_it(&machine, &id);
    let backup = || machine.engine.backups(&id).pop().map(|backup| backup.files);
    wait_until("there's a backup", || backup().is_some());
    let old = backup().unwrap();
    flash(&bench, keyboard, [6, 0, 0]);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    let changes = [machine.change(&id, "_NAV", "R_R1_C4", "KC_F9"), machine.change(&id, "Grove", "R_R1_C4", "KC_F9")];
    machine.save(&id, &changes).unwrap();
    let new = backup().unwrap();
    assert!(new.contains_key("setup.json") && !new.contains_key("layers.json"));
    let changed = as_the_app_has_it(&machine, &id);
    machine.engine.save(&id, machine.setup(&id).changes_to(&old).unwrap()).unwrap();
    assert_eq!(as_the_app_has_it(&machine, &id), as_on_the_new_one(&before));
    flash(&bench, keyboard, [5, 50, 0]);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    machine.engine.save(&id, machine.setup(&id).changes_to(&new).unwrap()).unwrap();
    assert_eq!(as_the_app_has_it(&machine, &id), changed);
}
