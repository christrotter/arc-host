//! What the app's Devices page asks for: the keyboard's own settings, its backups, a later template, and what each board is.

use std::fs;

use sim::Power;
use wire::signals::Sleep;

use crate::page::{fields, look, sample};
use crate::*;

fn edit(machine: &Machine, id: &str, changes: &Value, edit: Value) -> Value {
    look(machine, id, json!({"open": "keyboard", "changes": changes, "edit": edit}))
}

fn save(machine: &Machine, id: &str, changes: &Value) -> Value {
    machine.ok(json!({"do": "save", "board": id, "changes": changes}))
}

/// Waits until the keyboard has started again, if it does.
#[track_caller]
fn wait_until_back(machine: &Machine, bench: &Bench, keyboard: Place, id: &str) {
    wait_until("it's back", || bench.is_plugged_in(keyboard) && machine.board(id)["stage"] == "ready");
}

#[test]
fn every_setting_gets_to_the_keyboard() {
    let (bench, keyboard) = bench();
    // the first that has them all
    bench.keyboard(keyboard, |keyboard| keyboard.firmware.version = [5, 50, 0]);
    let machine = Machine::new(&bench);
    let mut watcher = machine.client();
    watcher.ask(json!({"do": "watch"}));
    let id = machine.plug(&bench, keyboard);
    let mut page = look(&machine, &id, json!({"open": "keyboard"}));
    let rows = |page: &Value| -> Vec<(Value, Value)> {
        // what this version can't do has nothing to set
        let fields = fields(page).into_iter().filter(|field| field["cannot"].is_null());
        fields
            .flat_map(|f| {
                f["rows"].as_array().unwrap().iter().map(|r| (f["at"].clone(), r.clone())).collect::<Vec<_>>()
            })
            .collect()
    };
    let all = rows(&page);
    assert_eq!(all.len(), 12);
    for (at, row) in &all {
        let set = json!({"do": "set", "at": at, "path": row["path"], "now": sample(&row["input"])});
        page = edit(&machine, &id, &page["changes"], set);
    }
    assert_eq!((&page["restarts"], page["edits"].as_array().unwrap().len()), (&json!(true), 8));
    assert_eq!(save(&machine, &id, &page["changes"])["restarts"], true);
    wait_until("the app can say that it restarts", || watcher.hear("boards")["boards"][0]["stage"] == "restarting");
    wait_until_back(&machine, &bench, keyboard, &id);
    let after = look(&machine, &id, json!({"open": "keyboard", "changes": page["changes"]}));
    assert_eq!(after["changes"], json!([]), "all of them are there");
    for (_, row) in rows(&after) {
        assert_eq!(row["own"], sample(&row["input"]), "{row}");
    }
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.uses("tapping_term")), [56, 0]);

    let motor = || bench.keyboard(keyboard, |keyboard| keyboard.uses("haptic_motor"));
    let motor_was = motor();
    assert_eq!(motor_was, [2]);

    // all of it goes back at once, but for where WLED is and which motors it has
    let wled = json!({"do": "set", "at": {"keyboard": "wled"}, "now": "http://192.0.2.7/"});
    let with_wled = edit(&machine, &id, &json!([]), wled);
    assert_eq!(with_wled["restarts"], false);
    assert_eq!(save(&machine, &id, &with_wled["changes"])["restarts"], false);
    assert_eq!(machine.status()["wled"]["address"], "192.0.2.7");
    let reset = look(&machine, &id, json!({"open": "keyboard"}))["editor"]["reset"].take();
    let back = edit(&machine, &id, &json!([]), reset);
    save(&machine, &id, &back["changes"]);
    wait_until("it goes by the firmware's", || {
        bench.keyboard(keyboard, |board| board.has_power() && board.uses("tapping_term") == [0, 0])
    });
    wait_until_back(&machine, &bench, keyboard, &id);
    assert_eq!(machine.status()["wled"]["address"], "192.0.2.7");
    assert_eq!(motor(), motor_was);
}

#[test]
fn a_backup_comes_back_as_changes() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let at = json!({"layer": "_NAV", "part": "R_R1_C4", "field": "key"});
    let one = edit(&machine, &id, &json!([]), json!({"do": "set", "at": at, "now": "KC_F9"}));
    let two =
        edit(&machine, &id, &one["changes"], json!({"do": "set", "at": {"keyboard": "wled"}, "now": "192.0.2.7"}));
    save(&machine, &id, &two["changes"]);
    let backups = machine.ok(json!({"do": "backups", "board": id}));
    let differences: Vec<_> = backups.as_array().unwrap().iter().map(|backup| backup["changes"].clone()).collect();
    assert_eq!(differences, [json!(2), json!(0)], "the last one is as it is now");
    assert_eq!(backups[0]["files"], json!(["keyboard.json", "layers.json", "profiles.json"]));

    // it takes the place of what isn't saved, and nothing's saved by itself
    let mine = edit(&machine, &id, &json!([]), json!({"do": "set", "at": at, "now": "KC_F1"}));
    let back = edit(&machine, &id, &mine["changes"], json!({"do": "restore", "time": backups[0]["time"]}));
    let edits = back["edits"].as_array().unwrap();
    assert_eq!(
        (edits.len(), &edits[0]["at"], &edits[0]["was"]),
        (2, &json!({"keyboard": "wled"}), &json!("192.0.2.7"))
    );
    assert_eq!(look(&machine, &id, json!({}))["changes"], json!([]));
    save(&machine, &id, &back["changes"]);
    let backups = machine.ok(json!({"do": "backups", "board": id}));
    assert_eq!(backups[0]["changes"], 0);

    let none = |what: Value| {
        machine.ask(json!({"do": "look", "board": id, "edit": what}))["error"].as_str().unwrap().to_string()
    };
    assert_eq!(none(json!({"do": "restore", "time": 1})), "there's no such backup");
    assert_eq!(none(json!({"do": "restore"})), "it says no time and no folder");
    let folder = machine.folder.join("copies");
    let restore = || json!({"do": "restore", "folder": folder});
    assert_eq!(none(restore()), "there's no setup.json, layers.json, profiles.json or keyboard.json in there");
    // the folder that the user has the copies in, or this keyboard's in there
    fs::create_dir_all(&folder).unwrap();
    machine.ok(json!({"do": "settings", "change": {"folder": folder}}));
    let own = folder.join(&id);
    wait_until("the copies are there", || own.join("keyboard.json").exists() && own.join("profiles.json").exists());
    assert_eq!(edit(&machine, &id, &json!([]), restore())["changes"], json!([]));
    let text = fs::read_to_string(own.join("keyboard.json")).unwrap();
    let settings: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(settings, json!({"version": 1, "keyboard": {}}));
    fs::write(own.join("keyboard.json"), r#"{"version": 1, "keyboard": {"term": 180}}"#).unwrap();
    for folder in [&folder, &own] {
        let back = edit(&machine, &id, &json!([]), json!({"do": "restore", "folder": folder}));
        assert_eq!(back["edits"][0]["now"], "180 ms");
    }
    fs::write(own.join("layers.json"), "{").unwrap();
    assert!(none(restore()).starts_with("layers.json isn't JSON"), "{}", none(restore()));
}

/// Somebody flashes the keyboard with firmware that has a later version of the template.
#[test]
fn a_later_template() {
    let version = |text: &[u8], number: &str, was: &str, now: &str| -> Vec<u8> {
        let mut file: Value = serde_json::from_slice(text).unwrap();
        file["template"] = json!({"id": "made-up", "version": number});
        let text = serde_json::to_string(&file).unwrap();
        assert!(text.contains(&format!("\"{was}\"")));
        text.replace(&format!("\"{was}\""), &format!("\"{now}\"")).into_bytes()
    };
    let bench = Bench::default();
    let mut board = made_up::keyboard(1, Times::faster(FAST));
    let factory = board.firmware.factory.clone();
    board.firmware.factory = version(&factory, "1.0.0", "KC_F", "KC_F");
    // one that nobody has changed gets the new one from its firmware by itself
    let ours = version(&factory, "1.0.0", "KC_F", "KC_G");
    board.storage_mut().put("layers.json", ours, 1, b"madeup");
    let keyboard = bench.add_keyboard(board);
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let page = |more: Value| {
        let mut request = json!({"open": "keyboard"});
        request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        look(&machine, &id, request)
    };
    assert_eq!(page(json!({}))["template"], json!({"from": "made up 1.0.0", "note": null, "upgrade": null}));

    bench.unplug(keyboard, Power::Goes);
    wait_until("it's gone", || machine.board(&id).is_null());
    bench.keyboard(keyboard, |keyboard| keyboard.firmware.factory = version(&factory, "1.1.0", "KC_H", "KC_J"));
    machine.plug(&bench, keyboard);
    let before = page(json!({}));
    assert_eq!((&before["template"]["from"], &before["changes"]), (&json!("made up 1.0.0"), &json!([])));
    let upgrade = &before["template"]["upgrade"];
    assert_eq!((&upgrade["to"], &upgrade["clashes"], &upgrade["notes"]), (&json!("1.1.0"), &json!([]), &json!([])));
    let count = upgrade["count"].as_u64().unwrap();
    assert!(count > 0);
    let after = page(json!({"edit": {"do": "upgrade", "take": []}}));
    assert_eq!(after["changes"].as_array().unwrap().len() as u64, count + 1);
    assert_eq!(after["template"], json!({"from": "made up 1.1.0", "note": null, "upgrade": null}));
    save(&machine, &id, &after["changes"]);
    let saved = page(json!({"changes": after["changes"]}));
    assert_eq!((&saved["changes"], &saved["template"]), (&json!([]), &after["template"]));
    let text = bench.keyboard(keyboard, |keyboard| keyboard.storage().text("layers.json").unwrap().to_string());
    assert!(
        text.contains("KC_J") && text.contains("KC_G"),
        "it has the later one's, and the user's own is still there"
    );
}

#[test]
fn one_that_is_not_in_use_shows_off_alone() {
    let bench = Bench::default();
    let [used, spare] = [1, 2].map(|number| {
        let mut keyboard = made_up::newest_keyboard(number, Times::faster(FAST));
        keyboard.firmware.version = [6, 12, 0];
        keyboard.other_version = Some(keyboard.firmware.version);
        bench.add_keyboard(keyboard)
    });
    let machine = Machine::new(&bench);
    let used_id = machine.plug(&bench, used);
    let id = machine.plug(&bench, spare);
    assert_eq!([&used_id, &id].map(|id| machine.board(id)["isActive"] == true), [true, false]);
    let words = |id: &str| machine.board(id)["demos"]["words"].as_str().unwrap().to_string();
    assert!(words(&used_id).contains("WLED") && words(&id).starts_with("Only on this keyboard"));
    // nobody types on it, so it's asleep
    let said = bench.keyboard(spare, |keyboard| keyboard.sleep(Some(Sleep::default())));
    bench.say(spare, said);
    for (which, number) in [("wave", 2), ("animations", 1)] {
        machine.ok(json!({"do": "demo", "board": id, "on": true, "which": which}));
        wait_until("it does", || bench.keyboard(spare, |keyboard| keyboard.demo()) == number);
        wait_until("it says so", || machine.board(&id)["isDemo"] == true);
    }
    assert_eq!(bench.keyboard(used, |keyboard| keyboard.demo()), 0);
    assert_eq!(machine.board(&used_id)["isDemo"], false);
    machine.ok(json!({"do": "demo", "board": id, "on": false}));
    wait_until("it's over", || machine.board(&id)["isDemo"] == false);
    let wrong = machine.ask(json!({"do": "demo", "board": id, "on": true, "which": "disco"}));
    assert_eq!(wrong["error"], "there's no such demo");
}

#[test]
fn it_shows_off_and_says_what_it_is() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let demos = machine.board(&id)["demos"]["all"].take();
    assert_eq!([&demos[0], &demos[1]].map(|demo| demo["canStart"] == true), [true, false], "5.48 has only the first");
    assert_eq!(machine.board(&id)["isDemo"], false);
    let shows_off = |is_on: bool| wait_until("it says so", || machine.board(&id)["isDemo"] == is_on);
    machine.ok(json!({"do": "demo", "board": id, "on": true}));
    shows_off(true);
    machine.ok(json!({"do": "demo", "board": id, "on": false}));
    shows_off(false);
    machine.ok(json!({"do": "demo", "board": id, "on": true}));
    shows_off(true);
    let said = bench.keyboard(keyboard, |keyboard| keyboard.hold_a_key(true));
    bench.say(keyboard, said);
    shows_off(false);
    assert_eq!(machine.ask(json!({"do": "demo", "board": id}))["error"], "it doesn't say whether it's on");
    wait_until("both halves' firmware is known", || machine.board(&id)["facts"].as_array().unwrap().len() == 8);
    let facts = machine.board(&id)["facts"].take();
    assert_eq!(facts[0], json!({"title": "Firmware", "words": "5.48.1", "isWrong": false}));
    assert_eq!(machine.board(&id)["version"], "5.48.1");
}

#[test]
fn a_wled_somewhere_can_be_asked() {
    let (bench, _) = bench();
    let machine = Machine::new(&bench);
    let wled = crate::Wled::start();
    let ask = |address: &str| machine.ok(json!({"do": "wled", "address": address}));
    let fine = ask(&wled.address());
    assert_eq!((&fine["state"], &fine["why"]), (&json!("fine"), &Value::Null));
    assert!(fine["words"].as_str().unwrap().starts_with("“Desk”, WLED 0.15.0, in "), "{fine}");
    wled.state().segments.truncate(3);
    let few = ask(&wled.address());
    assert_eq!(few["state"], "warning");
    assert!(few["why"].as_str().unwrap().starts_with("it has 3 of the 6 segments"), "{few}");
    wled.state().is_stuck = true;
    assert_eq!(ask(&wled.address())["state"], "trouble");
    let wrong = machine.ask(json!({"do": "wled", "address": "my strip"}));
    assert!(wrong["error"].as_str().unwrap().starts_with("WLED's address is one like"));
}
