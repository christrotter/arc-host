//! What a keyboard says of its trackballs is kept, and what the app asks about them.

use serde_json::{Value, json};
use sim::{Bench, Place, Times, made_up};
use wire::signals::{Moved, Roll};

use crate::{FAST, Machine, wait_until};

/// A keyboard whose firmware can record.
fn bench() -> (Bench, Place) {
    let bench = Bench::default();
    let keyboard = bench.add_keyboard(made_up::newest_keyboard(1, Times::faster(FAST)));
    (bench, keyboard)
}

fn ask(machine: &Machine, id: &str) -> Value {
    machine.ok(json!({"do": "trackball", "board": id}))
}

/// The right ball rolls an inch, unless the keyboard has nothing to say about it.
fn roll(bench: &Bench, keyboard: Place, time: u32) -> bool {
    let roll = Roll { is_left: false, has_cable: true, is_last: true, cpi: 500, count: 5, readings: [[100, 0]; 5] };
    let said = bench.keyboard(keyboard, |keyboard| keyboard.moves(std::time::Instant::now(), time, Moved::Ball(roll)));
    let has_said = !said.is_empty();
    bench.say(keyboard, said);
    has_said
}

#[test]
fn a_ball_is_recorded_once_its_set_to() {
    let (bench, keyboard) = bench();
    let mut machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until("it knows", || ask(&machine, &id)["records"] == "off");
    assert!(!roll(&bench, keyboard, 1_000), "it isn't set to");
    let change = json!({"keyboard": "recordMotion", "was": {"right": false, "left": false}, "now": {"right": true, "left": true}});
    machine.ok(json!({"do": "save", "board": id, "changes": [change]}));
    wait_until("it records", || machine.board(&id)["stage"] == "ready" && ask(&machine, &id)["records"] == "on");
    let mut app = machine.client();
    app.ask(json!({"do": "watch"}));
    wait_until("it says how it rolls", || roll(&bench, keyboard, 60_000));
    assert_eq!(app.hear("trackball")["board"], json!(id));
    wait_until("it's kept", || ask(&machine, &id)["balls"][0]["mm"] == 25.4);
    let answer = ask(&machine, &id);
    assert_eq!((&answer["days"][0]["date"], &answer["days"][0]["firmware"]), (&json!("2026-12-25"), &json!("6.17.0")));
    assert_eq!((&answer["recordings"]["days"], &answer["trouble"]), (&json!(1), &Value::Null));

    // only the other one, for which the keyboard has nothing to change
    let both = json!({"right": true, "left": true});
    let change = json!({"keyboard": "recordMotion", "was": both, "now": {"right": false, "left": true}});
    let saved = machine.ok(json!({"do": "save", "board": id, "changes": [change]}));
    assert_eq!(saved["restarts"], false);
    wait_until("it knows which", || ask(&machine, &id)["recorded"] == json!({"right": false, "left": true}));
    wait_until("it still says it", || roll(&bench, keyboard, 120_000));
    let click = |keyboard: &mut sim::Keyboard| keyboard.moves(std::time::Instant::now(), 121_000, Moved::Buttons(1));
    bench.say(keyboard, bench.keyboard(keyboard, click));
    wait_until("it's counted", || ask(&machine, &id)["days"][0]["clicks"] == 1);
    assert_eq!(ask(&machine, &id)["balls"][0]["mm"], 25.4);

    // the setting is about this keyboard, so none of its backups turns it off
    machine.stop();
    let folder = machine.folder.join("data/trackball").join(&id);
    assert!(folder.join("days.jsonl").is_file() && folder.join("recordings/2026-12-25.jsonl").is_file());
    assert_eq!(machine.has_logged("Motion"), 0);
}

#[test]
fn a_cleaning_and_its_reminder() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let due = || machine.board(&id)["trackballsDue"].clone();
    assert_eq!(due(), json!([]));
    let mark = |what: &str, date: &str| {
        machine.ok(json!({"do": "mark", "board": id, "what": what, "balls": ["right", "left"], "date": date}))
    };
    let answer = mark("cleaned", "2026-11-20");
    assert_eq!((&answer["balls"][0]["days"], &answer["balls"][0]["dueInDays"]), (&json!(35), &json!(10)));
    assert_eq!(due(), json!([]));
    machine.ok(json!({"do": "settings", "change": {"trackballDays": 35}}));
    assert_eq!(due(), json!(["Right trackball", "Left trackball"]));
    let first = answer["marks"][0].clone();
    machine.ok(json!({"do": "unmark", "board": id, "mark": first}));
    assert_eq!(due(), json!(["Left trackball"]));
    machine.ok(json!({"do": "settings", "change": {"trackballDays": null}}));
    assert_eq!(due(), json!([]));
    assert!(machine.ask(json!({"do": "mark", "board": id, "what": "cleaned"}))["error"].is_string());
    let answer = machine.ok(json!({"do": "deleteRecordings", "board": id}));
    assert_eq!(answer["marks"].as_array().unwrap().len(), 1, "they stay");
}

#[test]
fn older_firmware_cant() {
    let (bench, keyboard) = crate::bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    assert_eq!(ask(&machine, &id)["records"], "cannot");
    let change = json!({"keyboard": "recordMotion", "was": null, "now": {"right": true, "left": true}});
    let refused = machine.ask(json!({"do": "save", "board": id, "changes": [change]}));
    assert!(refused["error"].as_str().unwrap().contains("6.6"), "{refused}");
}

#[test]
fn how_it_rolls_against_clean_and_a_copy_of_that() {
    let (bench, keyboard) = bench();
    let mut machine = Machine::new(&bench);
    let id = bench.keyboard(keyboard, |keyboard| keyboard.id());
    let recordings = machine.folder.join("data/trackball").join(&id).join("recordings");
    std::fs::create_dir_all(&recordings).unwrap();
    for day in 1..=9 {
        // the last two are harder
        let hand = sim::rolling::Hand { friction: if day > 7 { 1.6 } else { 1.0 }, moves: 80, haste: 1.0 };
        let date = format!("2026-12-{day:02}");
        std::fs::write(recordings.join(format!("{date}.jsonl")), sim::rolling::recording(&date, day, false, &hand))
            .unwrap();
    }
    assert_eq!(machine.plug(&bench, keyboard), id);
    let wear = machine.ok(json!({"do": "wear", "board": id}));
    let slowing = &wear["balls"][0]["measures"][0];
    assert_eq!((&slowing["id"], &slowing["days"]), (&json!("slowing"), &json!(9)));
    assert!(slowing["points"][8]["worse"].as_f64().unwrap() > 20.0, "{slowing}");
    assert_eq!(wear["balls"][1]["measures"][0]["state"], "Nothing yet");

    let to = machine.folder.join("copies-of-it");
    std::fs::create_dir_all(&to).unwrap();
    let copy = |recordings: bool| {
        let request = json!({"do": "exportTrackball", "board": id, "folder": to, "recordings": recordings});
        std::path::PathBuf::from(machine.ok(request)["folder"].as_str().unwrap())
    };
    assert!(copy(false).join("days.jsonl").is_file());
    assert!(copy(true).join("recordings/2026-12-09.jsonl").is_file());
    machine.stop();
}
