//! What happens on the computer: the app in front, the old host, meetings, and the screensaver.

use std::os::unix::fs::PermissionsExt;

use sim::Power;
use wire::signals::{Meeting, MeetingKey, OnOff, Signal};

use crate::*;

/// The app layer that a keyboard has, by its first label. The made-up setup has one, "Grove".
fn has_app_layer(bench: &Bench, keyboard: Place) -> bool {
    bench.keyboard(keyboard, |keyboard| !keyboard.app_layer().entries.is_empty())
}

#[test]
fn the_app_in_front_has_its_layer() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    machine.front("com.example.atlas");
    let id = machine.plug(&bench, keyboard);
    wait_until("what was in front before the keyboard was there counts", || has_app_layer(&bench, keyboard));
    wait_until("the app can show it", || machine.board(&id)["appLayer"] == "Grove");
    let mut watcher = machine.client();
    watcher.ask(json!({"do": "watch"}));
    machine.front("com.example.other");
    assert_eq!(watcher.hear("front")["front"], json!({"bundleId": "com.example.other", "name": null, "site": null}));
    let pushed = watcher.hear("pushed");
    assert_eq!((&pushed["board"], &pushed["layer"]), (&json!(id), &Value::Null));
    assert!(pushed["ms"].as_f64().unwrap() < 1000.0, "{pushed}");
    assert!(!has_app_layer(&bench, keyboard));
    let line = machine.log().into_iter().rfind(|line| line["text"] == "has no app layer").unwrap();
    assert_eq!((&line["board"], line["ms"].is_number()), (&json!(id), true));
    assert_eq!((&line["level"], &line["tags"]), (&json!("debug"), &json!(["layers"])));
}

#[test]
fn the_browsers_site_counts() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    machine.computer.state().site = Some("mail.example.org".into());
    machine.front(BROWSER);
    sleep(Duration::from_millis(100));
    // macOS would ask the user
    assert_eq!(machine.computer.state().reads, 0, "it isn't allowed yet");
    assert!(!has_app_layer(&bench, keyboard));
    assert_eq!(machine.status()["allowed"]["site"], "not asked");
    assert_eq!(machine.ok(json!({"do": "allow", "what": "site"})), "yes");
    machine.front(BROWSER);
    // it looks again whether it may every 2 s
    wait_until("the site's layer", || has_app_layer(&bench, keyboard));
    machine.computer.state().site = Some("other.example.org".into());
    wait_until("the other site has none", || !has_app_layer(&bench, keyboard));
    machine.front("com.example.other");
    wait_until("the service knows", || machine.status()["front"]["bundleId"] == "com.example.other");
    let reads = machine.computer.state().reads;
    sleep(Duration::from_millis(300));
    assert_eq!(machine.computer.state().reads, reads, "it's only read while it's in front");
    // where the user goes is nobody's business
    let logs = std::fs::read_to_string(machine.folder.join("logs/service.jsonl")).unwrap();
    assert!(!logs.contains("example.org"));
}

#[test]
fn the_old_app_has_the_boards_while_it_runs() {
    let (bench, keyboard) = bench();
    let computer = Pretend::default();
    computer.state().is_old_host_running = true;
    let packets = Arc::new(AtomicU32::new(0));
    let count = packets.clone();
    bench.on_packet(move |_, _| {
        count.fetch_add(1, Ordering::Relaxed);
        sim::Fate::Arrives
    });
    let machine = Machine::with(&bench, computer, |_| {});
    bench.plug(keyboard, machine.number);
    sleep(Duration::from_millis(100));
    assert_eq!(packets.load(Ordering::Relaxed), 0, "not one packet, from the start");
    assert_eq!(machine.status()["away"], "the old app is running, and it has the boards");
    machine.computer.state().is_old_host_running = false;
    wait_until("the keyboard is used", || machine.status()["boards"][0]["stage"] == "ready");
    machine.computer.state().is_old_host_running = true;
    wait_until("it's let go of again", || machine.status()["boards"] == json!([]));
}

/// For a bench board, while the old host has the user's own keyboard.
#[test]
fn only_a_named_board_is_used_beside_the_old_app() {
    let (bench, keyboard) = bench();
    let other = bench.add_keyboard(made_up::keyboard(2, Times::faster(FAST)));
    let computer = Pretend::default();
    computer.state().is_old_host_running = true;
    let serial = bench.keyboard(other, |keyboard| keyboard.serial());
    let machine = Machine::with(&bench, computer, |config| config.only = Some(vec![serial.clone()]));
    bench.plug(keyboard, machine.number);
    machine.plug(&bench, other);
    // the old host is looked for every second
    sleep(Duration::from_millis(1500));
    let status = machine.status();
    assert_eq!((status["boards"].as_array().unwrap().len(), &status["boards"][0]["serial"]), (1, &json!(serial)));
}

const HELPERS_FOLDER: &str = "ARC_TEST_HELPERS_FOLDER";

/// Not a test, but a pretend helper, which [`helper`] starts. It says what a test puts in a file, and writes down what it
/// hears.
#[test]
#[ignore = "it's a program for the tests"]
fn pretend_helper() {
    let Some(folder) = std::env::var_os(HELPERS_FOLDER).map(PathBuf::from) else { return };
    let add = |name: &str, line: &str| {
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(folder.join(name)).unwrap();
        writeln!(file, "{line}").unwrap();
    };
    add("starts", "once");
    let say = folder.join("say");
    std::thread::spawn(move || {
        loop {
            if let Ok(line) = std::fs::read_to_string(&say) {
                std::fs::remove_file(&say).unwrap();
                print!("{line}");
            }
            sleep(Duration::from_millis(5));
        }
    });
    for line in io::stdin().lines().map_while(Result::ok) {
        add("heard", &line);
        if line == "mic" {
            println!("state 4 1 2");
        }
    }
}

fn helper(folder: &Path) -> PathBuf {
    let this = std::env::current_exe().unwrap();
    let run = format!("exec '{}' --exact computer::pretend_helper --ignored --nocapture", this.display());
    script(folder, &format!("{HELPERS_FOLDER}='{}' {run}", folder.display()))
}

fn script(folder: &Path, text: &str) -> PathBuf {
    let path = folder.join("helper.sh");
    std::fs::write(&path, format!("#!/bin/sh\n{text}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path
}

/// The pretend helper says this.
fn says(folder: &Path, line: &str) {
    std::fs::write(folder.join("new"), format!("{line}\n")).unwrap();
    std::fs::rename(folder.join("new"), folder.join("say")).unwrap();
}

#[test]
fn the_meeting_keys_work() {
    let (bench, keyboard, wled) = bench_with_wled();
    let folder = new_folder();
    std::fs::create_dir_all(&folder).unwrap();
    let path = helper(&folder);
    let mut machine = Machine::with(&bench, Pretend::default(), |config| config.meeting_helper = path);
    machine.plug(&bench, keyboard);
    let shown = || bench.keyboard(keyboard, |keyboard| keyboard.meeting());
    let sides = || [4, 0].map(|id| (wled.segment(id)["col"][0].clone(), wled.segment(id)["fx"].clone()));
    let (red, green, white) = (json!([255, 0, 0]), json!([0, 255, 0]), json!([255, 255, 255]));
    wait_until("the strip shows that there's none", || {
        sides() == [(white.clone(), json!(0)), (white.clone(), json!(0))]
    });

    says(&folder, "state 4 2 2");
    wait_until("the keyboard shows it", || shown() == Meeting { app: 4, mic: OnOff::Live, camera: OnOff::Live });
    assert_eq!(machine.status()["meeting"], json!({"app": "Meet", "mic": "live", "camera": "live"}));
    wait_until("it glitters as it starts", || sides()[0] == (green.clone(), json!(103)));
    wait_until("and settles", || sides() == [(green.clone(), json!(0)), (green.clone(), json!(0))]);

    let press = |key| bench.say(keyboard, vec![Signal::MeetingKey(key).packet()]);
    press(MeetingKey::Mic);
    wait_until("the microphone is off", || shown().mic == OnOff::Off);
    wait_until("the strip shows that", || sides() == [(red.clone(), json!(0)), (green.clone(), json!(0))]);
    // something else changes the strip
    wled.set(4, "col", json!([[9, 9, 9], [0, 0, 0], [0, 0, 0]]));
    wait_until("it's put right", || sides()[0].0 == red);
    press(MeetingKey::Camera);
    let heard = || std::fs::read_to_string(folder.join("heard")).unwrap_or_default();
    wait_until("the helper hears each press", || heard() == "mic\ncam\n");

    machine.stop();
    assert_eq!(sides(), [(white.clone(), json!(0)), (white, json!(0))], "nobody would change it any more");
    std::fs::remove_dir_all(folder).unwrap();
}

/// It does that once it's allowed to see more.
#[test]
fn a_helper_that_ends_is_started_again() {
    let (bench, _) = bench();
    let folder = new_folder();
    std::fs::create_dir_all(&folder).unwrap();
    let path = script(&folder, &format!("echo x >> '{}/starts'", folder.display()));
    let machine = Machine::with(&bench, Pretend::default(), |config| config.meeting_helper = path);
    let starts = || std::fs::read_to_string(folder.join("starts")).unwrap_or_default().lines().count();
    wait_until("it's started a few times", || starts() > 3);
    assert_eq!(machine.has_logged("the meeting helper ended"), 1, "the same thing is logged once");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_sleeping_keyboard_starts_the_screensaver() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    bench.say(keyboard, vec![Signal::Screensaver.packet()]);
    wait_until("the screensaver", || machine.computer.state().screensavers == 1);
}

#[test]
fn every_second_of_a_keyboard_is_kept() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let mut watcher = machine.client();
    watcher.ask(json!({"do": "watch"}));
    let second = watcher.hear("telemetry");
    assert_eq!((&second["board"], second["scans"].as_u64().unwrap() >= 1500), (&json!(id), true));
    let kept = || std::fs::read_to_string(machine.folder.join("data/telemetry/telemetry.csv")).unwrap_or_default();
    wait_until("a few seconds are there", || kept().lines().count() > 3);
    let (kept, serial) = (kept(), format!(",{id},"));
    let mut lines = kept.lines();
    assert!(lines.next().unwrap().starts_with("time,device,second,scans,"));
    assert!(lines.all(|line| line.contains(&serial)));
    let seconds = || {
        let scans = machine.ok(json!({"do": "scans", "board": id}));
        let points = scans["points"].as_array().unwrap().clone();
        points.iter().map(|point| point["seconds"].as_u64().unwrap()).sum::<u64>()
    };
    assert!(seconds() >= 3, "they're in its minutes too");
    let marks = || machine.ok(json!({"do": "marks", "board": id}))["marks"].take();
    let is_layer = |mark: &serde_json::Value| mark["what"] == "layer" && mark["words"] == "no app layer";
    wait_until("the layer that it got is a mark", || marks().as_array().unwrap().iter().any(is_layer));
    let days = || machine.ok(json!({"do": "days", "board": id, "days": 3}));
    wait_until("today's seconds are counted, with the app layer", || {
        let all = days();
        let today = &all["days"][2];
        today["used"].as_u64() > Some(1) && today["under"] == 0 && all["layers"][0]["layer"] == "no app layer"
    });
    assert_eq!(days()["days"][0]["used"], Value::Null, "there's nothing about that day");
    assert_eq!(days()["days"][2]["keys"], Value::Null, "its firmware hasn't said");
    bench.say(keyboard, vec![Signal::Keys(40).packet()]);
    bench.say(keyboard, vec![Signal::Keys(2).packet()]);
    wait_until("the keys that were pressed are counted", || days()["days"][2]["keys"] == 42);
    let copy = machine.ok(json!({"do": "exportScans", "board": id, "folder": machine.folder}));
    assert!(std::path::Path::new(copy["folder"].as_str().unwrap()).is_dir());
    bench.unplug(keyboard, Power::Goes);
}
