//! Installing firmware and building it, from a made-up firmware folder.

use std::fs;

use sim::firmware_folder;

use crate::*;

/// A keyboard that may be flashed, and a computer with a firmware folder.
pub fn with_folder(bench: &Bench, keyboard: Place) -> (Machine, String, PathBuf) {
    bench.keyboard(keyboard, |keyboard| keyboard.may_flash = true);
    let factory = bench.keyboard(keyboard, |keyboard| keyboard.firmware.factory.clone());
    let machine = Machine::new(bench);
    let folder = machine.folder.join("firmware");
    firmware_folder::write(&folder, &factory).unwrap();
    let folder = folder.join("arcboard_mk22");
    machine.ok(json!({"do": "settings", "change": {"firmware": folder}}));
    let id = machine.plug(bench, keyboard);
    wait_until("both halves' firmware is known", || {
        let version = bench.keyboard(keyboard, |keyboard| keyboard.firmware.version);
        machine.board(&id)["facts"].to_string().contains(&version.map(|part| part.to_string()).join("."))
    });
    (machine, id, folder)
}

fn titles(list: &Value) -> Vec<(String, bool)> {
    let one = |one: &Value| (one["title"].as_str().unwrap().into(), one["isOpened"] == true);
    list.as_array().unwrap().iter().map(one).collect()
}

fn install(machine: &Machine, board: &str, firmware: &str) -> Value {
    let remarks = machine.ok(json!({"do": "lookOver", "board": board, "firmware": firmware}));
    let accepted: Vec<_> = remarks.as_array().unwrap().iter().map(|remark| remark["words"].clone()).collect();
    machine.ask(json!({"do": "install", "board": board, "firmware": firmware, "accepted": accepted}))
}

#[test]
fn a_build_goes_on_the_keyboard() {
    let (bench, keyboard, wled) = bench_with_wled();
    let (machine, id, _) = with_folder(&bench, keyboard);
    let list = machine.ok(json!({"do": "firmware", "board": id}));
    assert_eq!(titles(&list), [("5.49.0".into(), false), ("5.48.0".into(), false)]);
    assert_eq!(list[0]["words"], "Built 2026-12-24, 10:00");
    assert_eq!((&list[1]["words"], &list[1]["isOn"]), (&json!("Built 2026-12-20, 09:00, tested"), &json!(null)));
    // the older one has something to say
    let remarks = machine.ok(json!({"do": "lookOver", "board": id, "firmware": list[1]["id"]}));
    assert_eq!(
        remarks[0],
        json!({"words": "It's older than the firmware that's on the board.", "stops": false, "isKnown": true})
    );

    wait_until("WLED is known", || machine.status()["wled"]["state"] == "fine");
    let mut client = machine.client();
    client.ask(json!({"do": "watch"}));
    assert_eq!(install(&machine, &id, list[0]["id"].as_str().unwrap())["error"], Value::Null);
    let mut heard = vec![];
    let ended = loop {
        let now = client.hear("install")["install"].take();
        if !now["ended"].is_null() {
            break now["ended"].clone();
        }
        let (steps, done) = (now["now"]["steps"].as_array().map_or(0, Vec::len), now["now"]["done"].as_u64());
        assert!(now["now"].is_null() || done.unwrap() < steps as u64, "{now}");
        heard.extend(now["now"]["words"].as_str().map(String::from));
    };
    assert_eq!(
        ended,
        json!({
            "board": id, "product": "keyboard", "name": "ArcBoard mk22", "firmware": list[0]["id"],
            "title": "5.49.0", "words": "", "isDone": true, "isBad": false,
        })
    );
    // it's told how it stands by then, so a step that's this fast can be over already. The log has them all
    assert!(!heard.is_empty());
    assert_eq!(machine.has_logged("Checking the left half, and keeping what it's set to."), 1);
    assert_eq!(machine.has_logged("The keyboard writes the firmware of the right half. Leave the cable in."), 1);
    assert_eq!(
        bench.keyboard(keyboard, |keyboard| (keyboard.firmware.version, keyboard.other_version)),
        ([5, 49, 0], Some([5, 49, 0]))
    );
    wait_until("the list says so", || machine.ok(json!({"do": "firmware", "board": id}))[0]["isOn"] == "Installed");
    wait_until("the strip shows the meeting keys again", || wled.segment(4)["fx"] == 0);
    assert_eq!(machine.has_logged("the user installs"), 1);
}

#[test]
fn it_waits_with_stripes_and_can_be_stopped() {
    let (bench, keyboard, wled) = bench_with_wled();
    let (machine, id, _) = with_folder(&bench, keyboard);
    wait_until("WLED is known", || machine.status()["wled"]["state"] == "fine");
    // a drive that takes nothing three times leaves it in its bootloader
    bench.set_drive_fates(vec![sim::DriveFate::TakesNothing; 3]);
    let list = machine.ok(json!({"do": "firmware", "board": id}));
    let build = list[0]["id"].as_str().unwrap();
    assert_eq!(install(&machine, &id, build)["error"], Value::Null);
    wait_until("the stripes are there", || wled.segment(4)["fx"] == 37 && wled.segment(0)["fx"] == 37);
    wait_until("it has ended", || !machine.status()["install"]["ended"].is_null());
    let ended = machine.status()["install"]["ended"].take();
    assert!(ended["isBad"] == true && ended["words"].as_str().unwrap().contains("Nothing was written"), "{ended}");
    wait_until("the stripes are gone", || wled.segment(4)["fx"] == 0);
    assert!(bench.is_in_bootloader(keyboard));
    // and it goes on from there, though the board isn't in the list
    assert_eq!(machine.board(&id), Value::Null);
    assert_eq!(install(&machine, &id, build)["error"], Value::Null);
    wait_until("it has it", || machine.status()["install"]["ended"]["isBad"] == false);
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.other_version), Some([5, 49, 0]));
    machine.ok(json!({"do": "stopInstall"}));
    assert_eq!(machine.status()["install"], json!({"now": null, "ended": null}), "the user has seen it");
}

#[test]
fn a_release_file_works_on_another_computer() {
    let (bench, keyboard) = bench();
    let (machine, id, _) = with_folder(&bench, keyboard);
    let list = machine.ok(json!({"do": "firmware", "board": id}));
    let made = machine.ok(json!({"do": "makeRelease", "firmware": list[0]["id"]}));
    assert_eq!(made["name"], "keyboard-5.49.0-pedals-1.9.0.arcfirmware");

    bench.unplug(keyboard, sim::Power::Goes);
    let other = Machine::new(&bench);
    let id = other.plug(&bench, keyboard);
    assert_eq!(other.ok(json!({"do": "firmware", "board": id})), json!([]));
    let opened = other.ok(json!({"do": "openFirmware", "text": made["text"]}));
    let list = other.ok(json!({"do": "firmware", "board": id}));
    assert_eq!((titles(&list), &list[0]["id"]), (vec![("5.49.0".into(), true)], &opened["id"]));
    assert_eq!(install(&other, &id, opened["id"].as_str().unwrap())["error"], Value::Null);
    wait_until("it has it", || other.status()["install"]["ended"]["isBad"] == false);
    other.ok(json!({"do": "forgetFirmware", "firmware": opened["id"]}));
    assert_eq!(other.ok(json!({"do": "firmware", "board": id})), json!([]));
    for wrong in ["{}", "nothing"] {
        assert!(other.ask(json!({"do": "openFirmware", "text": wrong}))["error"].is_string());
    }
    let elsewhere = json!({"do": "lookOver", "board": id, "firmware": "file/../../../etc/passwd"});
    assert_eq!(other.ask(elsewhere)["error"], "it isn't there any more");
}

#[test]
fn it_runs_the_firmwares_own_build() {
    let (bench, keyboard) = bench();
    let (machine, id, folder) = with_folder(&bench, keyboard);
    let build = || {
        machine.ok(json!({"do": "build"}));
        assert!(machine.ask(json!({"do": "build"}))["error"].is_string(), "one at a time");
        wait_until("it has ended", || machine.status()["building"]["isRunning"] == false);
        machine.status()["building"].take()
    };
    let ended = build();
    assert_eq!(ended["trouble"], Value::Null, "{ended}");
    assert!(ended["lines"].as_array().unwrap().contains(&json!("Compiling: keys.c")));
    let list = machine.ok(json!({"do": "firmware", "board": id}));
    assert_eq!(titles(&list)[0].0, "5.49.1");
    fs::write(folder.join("broken"), "").unwrap();
    assert_eq!(build()["trouble"], "it is broken");
    let log = fs::read_to_string(machine.folder.join("logs/build.jsonl")).unwrap();
    let log: Vec<Value> = log.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let has = |level: &str, text: &str| {
        log.iter().any(|line| line["level"] == level && line["tags"] == json!(["build"]) && line["text"] == text)
    };
    assert!(has("info", "Compiling: keys.c") && has("info", "built"), "the first one is still there");
    assert!(has("error", "ERROR: it is broken") && has("error", "nothing was built: it is broken"));
}

#[test]
fn the_keyboards_layers_become_the_template() {
    let (bench, keyboard) = bench();
    let (machine, id, folder) = with_folder(&bench, keyboard);
    let [path, changes] = ["template.json", "CHANGELOG.md"].map(|name| {
        let templates = fs::read_dir(folder.join("board-templates")).unwrap().next().unwrap().unwrap().path();
        templates.join(name)
    });
    let read = || serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap();
    let before = read();
    assert_eq!(machine.ok(json!({"do": "template"}))["next"][1], json!({"kind": "minor", "version": "1.3.0"}));
    let release =
        |note: &str| machine.ask(json!({"do": "releaseTemplate", "board": id, "kind": "minor", "note": note}));
    assert_eq!(release(" ")["error"], "say what has changed");
    assert_eq!(release("F9 on a key.")["ok"], json!({"version": "1.3.0"}));
    let (after, layers) = (
        read(),
        bench.keyboard(keyboard, |keyboard| {
            serde_json::from_str::<Value>(keyboard.storage().text("layers.json").unwrap()).unwrap()
        }),
    );
    assert_eq!(
        (&after["layers"], &after["version"], &after["id"]),
        (&layers["layers"], &json!("1.3.0"), &before["id"])
    );
    let text = fs::read_to_string(&changes).unwrap();
    assert!(text.contains("Newest first.\n\n## 1.3.0 (2026-12-25)\n\n- F9 on a key.\n\n## 1.2.0"), "{text}");

    // what the firmware's own check turns down leaves everything as it was
    let checks = folder.join("keymaps/me/gen-layers.py");
    fs::write(&checks, "import sys\nsys.exit('ERROR: no key leads to the bootloader')\n").unwrap();
    let refused = release("Something else.");
    assert_eq!(refused["error"], "the template stays as it is: no key leads to the bootloader");
    assert_eq!((read(), fs::read_to_string(&changes).unwrap()), (after, text));
}

/// How it goes with the new half.
fn bare(machine: &Machine) -> Value {
    machine.status()["bare"].take()
}

fn wait_for_words(machine: &Machine, words: &str) {
    wait_until(words, || bare(machine)["words"].as_str().is_some_and(|now| now.contains(words)));
}

#[test]
fn a_half_with_nothing_on_it_gets_a_bootloader_and_firmware() {
    let (bench, keyboard) = bench();
    let (machine, _, _) = with_folder(&bench, keyboard);
    let folder = machine.folder.join("firmware");
    let chip = folder.join("chip.bin");
    let build = machine.ok(json!({"do": "firmware"}))[0]["id"].take();
    let begin = || machine.ok(json!({"do": "bare", "firmware": build}));
    assert!(machine.ask(json!({"do": "writeBare"}))["error"].is_string());

    begin();
    assert!(machine.ask(json!({"do": "bare", "firmware": build}))["error"].is_string(), "one at a time");
    wait_for_words(&machine, "Hold BOOT");
    wait_for_words(&machine, "unplug the cable between the halves");
    // it's written only once the user says so
    let new = sim::made_up::keyboard(7, Times::faster(FAST));
    let serial = flash::dfu_serial(&new.serial()).unwrap();
    firmware_folder::plug_bare_half(&folder, &serial).unwrap();
    wait_for_words(&machine, "Ready for firmware 5.49.0.");
    assert!(fs::read(&chip).unwrap().iter().all(|byte| *byte == 0xFF));
    fs::write(folder.join("fails"), "").unwrap();
    machine.ok(json!({"do": "writeBare"}));
    wait_for_words(&machine, "It wasn't written: Error during download. It's still there to be written");
    let failed = bare(&machine);
    assert_eq!(
        (&failed["isBad"], &failed["steps"][3], &failed["done"]),
        (&json!(true), &json!("Flash bootloader and firmware"), &json!(3))
    );

    // it isn't empty any more, but it was begun here
    fs::remove_file(folder.join("fails")).unwrap();
    begin();
    wait_for_words(&machine, "Ready for firmware");
    machine.ok(json!({"do": "writeBare"}));
    wait_for_words(&machine, "Press RESET");
    let (flash, (_, firmware)) = (fs::read(&chip).unwrap(), firmware_folder::keyboard_build([5, 49, 0]));
    assert!(flash.starts_with(firmware_folder::BOOTLOADER) && flash[0x1_0000..].starts_with(&firmware));

    fs::remove_file(&chip).unwrap();
    let new = bench.add_keyboard(new);
    bench.keyboard(new, |keyboard| keyboard.firmware.version = [5, 49, 0]);
    bench.plug(new, machine.number);
    wait_for_words(&machine, "Firmware 5.49.0 runs on it.");
    machine.ok(json!({"do": "stopBare"}));
    assert_eq!(bare(&machine), Value::Null);
}

#[test]
fn a_half_with_something_on_it_isnt_a_new_one() {
    let (bench, keyboard) = bench();
    let (machine, _, _) = with_folder(&bench, keyboard);
    let folder = machine.folder.join("firmware");
    let build = machine.ok(json!({"do": "firmware"}))[0]["id"].take();
    firmware_folder::plug_bare_half(&folder, "0123").unwrap();
    let mut flash = vec![0xFF; 1 << 20];
    flash[0x1_0000] = 0;
    fs::write(folder.join("chip.bin"), &flash).unwrap();
    machine.ok(json!({"do": "bare", "firmware": build}));
    wait_for_words(&machine, "There's something on this half, so it isn't a new one. Nothing was written.");
    assert!(machine.ask(json!({"do": "writeBare"}))["error"].is_string());
    // and with two of them there's no telling
    firmware_folder::plug_bare_half(&folder, "0123 4567").unwrap();
    machine.ok(json!({"do": "bare", "firmware": build}));
    wait_for_words(&machine, "more than one chip");
    machine.ok(json!({"do": "stopBare"}));
    assert_eq!(bare(&machine), Value::Null);
}
