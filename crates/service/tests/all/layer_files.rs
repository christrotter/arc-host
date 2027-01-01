//! A keyboard with firmware 6.0, as the app sees it: nothing's different but the names of the files.

use std::fs;

use sim::Power;

use crate::firmware::with_folder;
use crate::*;

fn new_bench() -> (Bench, Place) {
    let bench = Bench::default();
    let keyboard = bench.add_keyboard(made_up::new_keyboard(1, Times::faster(FAST)));
    (bench, keyboard)
}

fn key(machine: &Machine, id: &str, layer: &str) -> Value {
    let setup = machine.ok(json!({"do": "setup", "board": id}));
    setup["setup"]["layers"].as_array().unwrap().iter().find(|one| one["name"] == layer).unwrap()["parts"]["R_R1_C4"]["key"].clone()
}

fn save(machine: &Machine, id: &str, layer: &str, now: &str) {
    let was = key(machine, id, layer);
    let change = json!({"layer": layer, "part": "R_R1_C4", "field": "key", "was": was, "now": now});
    machine.ok(json!({"do": "save", "board": id, "changes": [change]}));
}

#[test]
fn it_is_saved_backed_up_copied_and_restored() {
    let (bench, keyboard) = new_bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let folder = machine.folder.join("copies");
    fs::create_dir_all(folder.join(&id)).unwrap();
    // from before it had this firmware
    for name in ["layers.json", "profiles.json"] {
        let old = bench.keyboard(keyboard, |keyboard| keyboard.storage().text(name).unwrap().to_string());
        fs::write(folder.join(&id).join(name), old).unwrap();
    }
    machine.ok(json!({"do": "settings", "change": {"folder": folder}}));
    for layer in ["_NAV", "Grove"] {
        save(&machine, &id, layer, "KC_F9");
        assert_eq!(key(&machine, &id, layer), "KC_F9");
    }
    let backups = machine.ok(json!({"do": "backups", "board": id}));
    let last = backups.as_array().unwrap().last().unwrap();
    assert_eq!(last["files"], json!(["keyboard.json", "setup.json"]));
    let copy = || fs::read_to_string(folder.join(&id).join("setup.json")).unwrap_or_default();
    wait_until("each change gets to the folder", || copy().matches("KC_F9").count() == 2);

    for layer in ["_NAV", "Grove"] {
        save(&machine, &id, layer, "KC_F10");
    }
    let restore = |what: Value| {
        let mut request = json!({"do": "restore", "board": id});
        request.as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
        machine.ok(request);
        ["_NAV", "Grove"].map(|layer| key(&machine, &id, layer))
    };
    assert_eq!(restore(json!({"time": last["time"]})), ["KC_F9", "KC_F9"]);
    save(&machine, &id, "_NAV", "KC_F11");
    wait_until("the last one's in the folder", || copy().contains("KC_F11"));
    let other = machine.folder.join("other");
    fs::create_dir_all(&other).unwrap();
    fs::copy(folder.join(&id).join("setup.json"), other.join("setup.json")).unwrap();
    save(&machine, &id, "_NAV", "KC_F12");
    assert_eq!(restore(json!({"folder": other})), ["KC_F11", "KC_F9"]);
    wait_until("the folder has that too", || copy().contains("KC_F11"));
    assert_eq!(restore(json!({"folder": folder})), ["KC_F11", "KC_F9"], "not the older files that are there still");
}

/// The firmware's template is a `layers.json` still.
#[test]
fn its_layers_become_the_template() {
    let (bench, keyboard) = new_bench();
    let (machine, id, folder) = with_folder(&bench, keyboard);
    save(&machine, &id, "_NAV", "KC_F9");
    machine.ok(json!({"do": "releaseTemplate", "board": id, "kind": "minor", "note": "F9 on a key."}));
    let path = fs::read_dir(folder.join("board-templates")).unwrap().next().unwrap().unwrap().path();
    let template = fs::read(path.join("template.json")).unwrap();
    let after: Value = serde_json::from_slice(&template).unwrap();
    let names: Vec<_> = after["layers"].as_array().unwrap().iter().map(|layer| layer["name"].clone()).collect();
    assert!(names.contains(&json!("_NAV")) && !names.contains(&json!("Grove")), "{names:?}");

    // a new keyboard with firmware that has it is as this one is
    let own = |place: Place| bench.keyboard(place, |keyboard| keyboard.cells());
    let expected = own(keyboard);
    bench.unplug(keyboard, Power::Goes);
    wait_until("it's gone", || machine.status()["boards"] == json!([]));
    let mut other = made_up::just_flashed(2, Times::faster(FAST));
    // as the build puts it in the firmware
    let mut factory = after.clone();
    factory["version"] = json!(1);
    ["format", "id"].iter().for_each(|name| _ = factory.as_object_mut().unwrap().remove(*name));
    other.firmware.factory = serde_json::to_vec(&factory).unwrap();
    assert!(["layers.json", "profiles.json"].iter().all(|name| other.storage_mut().delete(name)));
    let other = bench.add_keyboard(other);
    machine.plug(&bench, other);
    assert_eq!(own(other), expected);
}

#[test]
fn a_motor_can_be_tried() {
    let (bench, keyboard) = new_bench();
    bench.keyboard(keyboard, |keyboard| keyboard.firmware.version = [6, 3, 0]);
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let soft = json!({"motor": "lra", "lra": {"rated": 1_000, "peak": 1_200}});
    machine.ok(json!({"do": "play", "board": id, "motor": soft}));
    wait_until("it plays", || {
        bench.keyboard(keyboard, |keyboard| keyboard.tried()) == Some([1, 21, 25, 136, 14, 0, 4, 2, 2])
    });
    let played = bench.keyboard(keyboard, |keyboard| keyboard.played()).unwrap();
    assert!(played.0 > 0 && played.1 == 2, "something, on both halves: {played:?}");
    let much = json!({"motor": "lra", "lra": {"rated": 3_000}});
    let failed = machine.ask(json!({"do": "play", "board": id, "motor": much}));
    assert_eq!(failed["error"], "rated can't be 3000, only 500 to 1800");
}
