//! What the app can ask for.

use std::fs;

use sim::Power;
use wire::signals::Signal;

use crate::*;

/// What a part's key does, as the app would show it.
fn key(machine: &Machine, id: &str, layer: &str, part: &str) -> Value {
    let setup = machine.ok(json!({"do": "setup", "board": id}))["setup"].take();
    let layer = setup["layers"].as_array().unwrap().iter().find(|other| other["name"] == layer).unwrap();
    layer["parts"][part]["key"].clone()
}

fn change(was: Value, now: &str) -> Value {
    json!([{"layer": "_NAV", "part": "R_R1_C4", "field": "key", "was": was, "now": now}])
}

fn save(machine: &Machine, id: &str, now: &str) {
    let was = key(machine, id, "_NAV", "R_R1_C4");
    machine.ok(json!({"do": "save", "board": id, "changes": change(was, now)}));
}

#[test]
fn a_save_goes_to_the_keyboard_and_the_app_hears_of_it() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let mut watcher = machine.client();
    let status = watcher.ask(json!({"id": 7, "do": "watch"}));
    assert_eq!((&status["id"], &status["ok"]["boards"]), (&json!(7), &json!([])));
    let id = machine.plug(&bench, keyboard);
    assert_eq!(watcher.hear("setup")["board"], json!(id));
    let was = key(&machine, &id, "_NAV", "R_R1_C4");
    let check = json!({"id": "x", "do": "check", "board": id, "changes": change(was.clone(), "KC_F9")});
    assert_eq!(machine.ask(check)["ok"], json!({"problems": [], "restarts": false}));
    assert_eq!(key(&machine, &id, "_NAV", "R_R1_C4"), was, "nothing's saved yet");
    save(&machine, &id, "KC_F9");
    assert_eq!(watcher.hear("setup")["board"], json!(id));
    let moved = watcher.hear("moved");
    assert!(moved["done"].as_u64().unwrap() <= moved["of"].as_u64().unwrap());
    let saved = watcher.hear("saved");
    assert_eq!(saved["board"], json!(id));
    assert!(saved["shownMs"].as_f64().unwrap() < saved["ms"].as_f64().unwrap(), "{saved}");
    let line = machine.log().into_iter().rfind(|line| line["text"] == "saved").unwrap();
    assert_eq!((&line["level"], &line["tags"]), (&json!("info"), &json!(["saving"])));
    assert_eq!([&line["board"], &line["shownMs"], &line["ms"]], [&saved["board"], &saved["shownMs"], &saved["ms"]]);
    assert_eq!(key(&machine, &id, "_NAV", "R_R1_C4"), "KC_F9");
    let text = bench.keyboard(keyboard, |keyboard| keyboard.storage().text("layers.json").unwrap().to_string());
    assert!(text.contains("KC_F9"));
}

#[test]
fn what_cant_be_done_says_why() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let error = |request: Value| machine.ask(request)["error"].as_str().unwrap().to_string();
    assert_eq!(error(json!({"do": "setup", "board": "NOBODY"})), "it isn't plugged in, or not read yet");
    assert_eq!(error(json!({"do": "save", "board": "NOBODY", "changes": []})), "it isn't plugged in");
    assert_eq!(error(json!({"do": "save"})), "it doesn't say which board");
    assert_eq!(error(json!({"do": "flash"})), "the service can't flash");
    assert_eq!(error(json!({})), "it doesn't say which do");
    assert_eq!(error(json!({"do": "settings", "change": {"colour": 1}})), "there's no setting colour");
    let mut client = machine.client();
    client.send("hello");
    assert!(client.next().unwrap()["error"].as_str().unwrap().starts_with("that isn't JSON"));

    let id = machine.plug(&bench, keyboard);
    // another computer changed it after this edit began
    save(&machine, &id, "KC_F9");
    let mut refused = machine.ask(json!({"do": "save", "board": id, "changes": change(json!("KC_F1"), "KC_F2")}));
    assert_eq!(refused["error"], "it was changed on another computer too");
    let at = json!({"layer": "_NAV", "part": "R_R1_C4", "field": "key"});
    assert_eq!(refused["refused"].take(), json!([{"at": at, "why": "changed", "now": "KC_F9"}]));
    let wrong =
        machine.ask(json!({"do": "save", "board": id, "changes": [{"layer": "_NAV", "part": "X", "field": "key"}]}));
    assert_eq!(wrong["error"], "the keyboard and the pedals have no X");
}

#[test]
fn an_earlier_version_can_come_back() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let was = key(&machine, &id, "_NAV", "R_R1_C4");
    save(&machine, &id, "KC_F9");
    let backups = machine.ok(json!({"do": "backups", "board": id}));
    let times: Vec<_> = backups.as_array().unwrap().iter().map(|backup| backup["time"].clone()).collect();
    assert_eq!(times.len(), 2);
    assert_eq!(backups[0]["files"], json!(["keyboard.json", "layers.json", "profiles.json"]));
    machine.ok(json!({"do": "restore", "board": id, "time": times[0]}));
    assert_eq!(key(&machine, &id, "_NAV", "R_R1_C4"), was);
    let none = machine.ask(json!({"do": "restore", "board": id, "time": 1}));
    assert_eq!(none["error"], "there's no such backup");
}

#[test]
fn a_folder_gets_copies() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let folder = machine.folder.join("copies");
    machine.ok(json!({"do": "settings", "change": {"folder": folder}}));
    wait_until("the app can say that it isn't there", || !machine.status()["copies"]["trouble"].is_null());
    fs::create_dir_all(&folder).unwrap();
    let copy = || fs::read_to_string(folder.join(&id).join("layers.json")).unwrap_or_default();
    let on_keyboard =
        || bench.keyboard(keyboard, |keyboard| keyboard.storage().text("layers.json").unwrap().to_string());
    save(&machine, &id, "KC_F9");
    wait_until("each change gets there", || copy() == on_keyboard() && copy().contains("KC_F9"));
    assert!(machine.status()["copies"]["trouble"].is_null());
    assert!(folder.join(&id).join("profiles.json").exists());

    // nothing is read from there by itself
    let edited = copy().replace("KC_F9", "KC_F10");
    fs::write(folder.join(&id).join("layers.json"), &edited).unwrap();
    bench.unplug(keyboard, Power::Goes);
    wait_until("it's gone", || machine.status()["boards"] == json!([]));
    machine.plug(&bench, keyboard);
    wait_until("the copy is the keyboard's again", || copy() == on_keyboard());
    assert_eq!(key(&machine, &id, "_NAV", "R_R1_C4"), "KC_F9");
    // unless the user restores it
    fs::write(folder.join("layers.json"), &edited).unwrap();
    machine.ok(json!({"do": "restore", "board": id, "folder": folder}));
    assert_eq!(key(&machine, &id, "_NAV", "R_R1_C4"), "KC_F10");
}

#[test]
fn a_keyboard_can_be_picked() {
    let (bench, one) = bench();
    let two = bench.add_keyboard(made_up::keyboard(2, Times::faster(FAST)));
    let machine = Machine::new(&bench);
    let [first, second] = [one, two].map(|keyboard| machine.plug(&bench, keyboard));
    let is_active = |id: &str| machine.board(id)["isActive"] == true;
    assert!(is_active(&first) && !is_active(&second));
    let picked = machine.ok(json!({"do": "pick", "board": second}));
    assert_eq!(picked["picked"], json!(second));
    assert!(!is_active(&first) && is_active(&second));
    assert_eq!(machine.ok(json!({"do": "pick", "board": null}))["picked"], Value::Null);
}

#[test]
fn there_is_only_one_service() {
    let (bench, _) = bench();
    let mut machine = Machine::new(&bench);
    let config = |folder: &PathBuf| Config {
        data: folder.join("data"),
        logs: folder.join("logs"),
        meeting_helper: folder.join("no-helper"),
        dfu_util: Some(sim::firmware_folder::dfu_util(&folder.join("firmware"))),
        only: None,
        timing: Timing::faster(FAST),
        faster: FAST,
    };
    let start = || Service::start(bench.add_computer(), Arc::new(Pretend::default()), config(&machine.folder));
    let Err(why) = start() else { panic!("two of them ran") };
    assert_eq!(why, "it's running already");
    let mut watcher = machine.client();
    watcher.ask(json!({"do": "watch"}));
    assert_eq!(machine.status()["version"], env!("CARGO_PKG_VERSION"));
    let folder = machine.folder.clone();
    machine.stop();
    while watcher.next().is_some() {}
    assert!(!folder.join("data").join(os::SOCKET).exists());
    Service::start(bench.add_computer(), Arc::new(Pretend::default()), config(&folder)).unwrap().stop();
}

/// One app that doesn't read what it's told holds nobody up.
#[test]
fn an_app_that_hangs_is_left() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let mut stuck = machine.client();
    stuck.send(&json!({"do": "watch"}).to_string());
    machine.plug(&bench, keyboard);
    let start = Instant::now();
    for number in 0..5000 {
        machine.front(&format!("com.example.{number}"));
        if number % 500 == 0 {
            machine.status();
        }
    }
    machine.status();
    assert!(start.elapsed() < Duration::from_secs(5), "it took {:?}", start.elapsed());
}

#[test]
fn more_is_logged_when_the_user_wants_it() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let signal = |is_on| bench.say(keyboard, vec![Signal::DragScroll(is_on).packet()]);
    signal(true);
    machine.status();
    assert_eq!(machine.has_logged("asked for") + machine.has_logged("it says"), 0);
    machine.ok(json!({"do": "settings", "change": {"debug": "keyboard"}}));
    for is_on in [false, false, true] {
        signal(is_on);
    }
    // the one from before can come late, and is one more then
    let said = || {
        let texts = machine.log().into_iter().map(|line| line["text"].as_str().unwrap().to_string());
        texts.filter(|text| text.starts_with("it says DragScroll")).collect::<Vec<_>>()
    };
    let is_each = |all: &[String]| all.ends_with(&[false, true].map(|is_on| format!("it says DragScroll({is_on})")));
    wait_until("each change is there", || is_each(&said()));
    assert!(said().windows(2).all(|two| two[0] != two[1]), "only changes: {:?}", said());
    assert_eq!(machine.has_logged("asked for"), 0);
    let line = machine.log().into_iter().find(|line| line["text"] == "it says DragScroll(true)").unwrap();
    assert_eq!([&line["level"], &line["tags"], &line["board"]], [&json!("debug"), &json!(["layers"]), &json!(id)]);
    machine.ok(json!({"do": "settings", "change": {"debug": "service"}}));
    machine.status();
    wait_until("so is what's asked", || machine.has_logged("asked for status") > 0);
    machine.ok(json!({"do": "clearLogs"}));
    assert_eq!(machine.has_logged("asked for status"), 0);
    assert_eq!(machine.has_logged("were deleted"), 1);
}

#[test]
fn what_a_keyboard_prints_is_logged() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let print = |line: &str| bench.keyboard(keyboard, |keyboard| keyboard.print(line));
    wait_until("the test when it starts", || machine.has_logged("run 0") == 2);
    bench.keyboard(keyboard, |keyboard| keyboard.self_test(1, Some("no answer")));
    print("Raw-hid: received unexpected type: 44 ");
    print("chip: left haptic: no answer, i2c timed out: FAULT");
    print("chip: right ball: id 0x42, inverse 0xBD, revision 0x01, its firmware 0x04, qmk's init 0");
    print("chip: right flash: id 0xEF4018, boot test 2 (2 is right), a sector erased in 45 ms");
    print("Layer changed to: 1024");
    print("matrix scan frequency: 3150");
    print("Raw-hid: Send WLED layer data: 240 34 5 1 rgb 126 0 255");
    // what's typed is nobody's business
    print("keyboard_report: 02 | 04 00 00 00 00 00 ");
    print("something new");
    wait_until("the last one", || machine.has_logged("something new") == 1);
    assert_eq!(machine.has_logged("keyboard_report"), 0);
    let is_too_much = "that's too much for every day";
    for text in ["Layer changed", "Send WLED", "scan frequency"] {
        assert_eq!(machine.has_logged(text), 0, "{text}: {is_too_much}");
    }
    let log = machine.log();
    let line = |text: &str| log.iter().rfind(|line| line["text"].as_str().unwrap().contains(text)).unwrap();
    for (text, level, tags) in [
        ("run 1: BALL ok, HAPTIC ok", "info", json!(["boards", "haptic"])),
        ("HAPTIC FAIL no answer", "error", json!(["boards", "haptic"])),
        ("unexpected type: 44", "warning", json!(["boards"])),
        ("chip: left haptic", "warning", json!(["boards", "haptic"])),
        ("chip: right ball", "info", json!(["boards", "trackball"])),
        ("chip: right flash", "info", json!(["boards", "storage"])),
        ("something new", "debug", json!(["boards"])),
    ] {
        let line = line(text);
        assert_eq!([&line["level"], &line["tags"], &line["isPrinted"]], [&json!(level), &tags, &json!(true)], "{text}");
        assert_eq!(line["board"], json!(id));
    }
    machine.ok(json!({"do": "settings", "change": {"debug": "keyboard"}}));
    print("Raw-hid: Send WLED layer data: 240 34 5 1 rgb 126 0 255");
    print("Layer changed to: 1024");
    wait_until("the user wants those too", || machine.has_logged("Layer changed to: 1024") == 1);
    let line = machine.log().into_iter().find(|line| line["text"].as_str().unwrap().contains("rgb 126 0 255")).unwrap();
    assert_eq!([&line["level"], &line["tags"]], [&json!("debug"), &json!(["layers", "wled"])]);
    wait_until("and what it says each second", || machine.has_logged("scan frequency") > 0);
}
