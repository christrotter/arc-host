//! `arc` as a program, with the service on a pretend keyboard that's 50 times as fast as a real one.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{fs, io};

use engine::Timing;
use model::Os;
use serde_json::{Value, json};
use service::{Allowed, Computer, Config, May, Service};
use sim::{Bench, Keyboard, Place, Times, made_up};
use wire::signals::Time;

const FAST: u32 = 50;

/// A computer with nothing on it.
struct Empty;

impl Computer for Empty {
    fn os(&self) -> Os {
        Os::MacOs
    }

    fn name(&self) -> String {
        "testmac".into()
    }

    fn time(&self) -> Time {
        Time::default()
    }

    fn browser(&self) -> &'static str {
        "com.example.browser"
    }

    fn site(&self) -> Option<String> {
        None
    }

    fn allows(&self, _: May) -> Allowed {
        Allowed::NotAsked
    }

    fn ask(&self, _: May) -> Allowed {
        Allowed::No
    }

    fn is_old_host_running(&self) -> bool {
        false
    }

    fn start_screensaver(&self) -> io::Result<()> {
        Ok(())
    }

    fn find_wled(&self) -> io::Result<Vec<String>> {
        Ok(vec![])
    }
}

struct Machine {
    service: Service,
    folder: PathBuf,
    bench: Bench,
    keyboard: Place,
    /// the keyboard's serial
    board: String,
}

/// What the program wrote, and whether it was happy.
#[derive(Debug, PartialEq)]
struct Ran {
    out: String,
    err: String,
    code: i32,
}

impl From<Output> for Ran {
    fn from(output: Output) -> Ran {
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        Ran { out: text(output.stdout), err: text(output.stderr), code: output.status.code().unwrap() }
    }
}

#[track_caller]
fn wait_until(what: &str, mut is_so: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(8);
    while !is_so() {
        assert!(Instant::now() < until, "this never happened: {what}");
        sleep(Duration::from_millis(1));
    }
}

impl Machine {
    /// With a keyboard that's plugged in and ready.
    #[track_caller]
    fn new() -> Machine {
        Machine::with(made_up::keyboard(1, Times::faster(FAST)))
    }

    #[track_caller]
    fn with(keyboard: Keyboard) -> Machine {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        // short, as a socket's path can't be long
        let folder = std::env::temp_dir().join(format!("arc-cli-{}-{number}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let config = Config {
            data: folder.join("data"),
            logs: folder.join("logs"),
            meeting_helper: folder.join("no-helper"),
            dfu_util: None,
            only: None,
            timing: Timing::faster(FAST),
            faster: FAST,
        };
        let bench = Bench::default();
        let keyboard = bench.add_keyboard(keyboard);
        let computer = bench.add_computer();
        bench.plug(keyboard, computer.number());
        let service = Service::start(computer, Arc::new(Empty), config).unwrap();
        let board = bench.keyboard(keyboard, |keyboard| keyboard.serial());
        let machine = Machine { service, folder, bench, keyboard, board };
        wait_until("the keyboard is ready", || machine.json(&["status"])["boards"][0]["stage"] == "ready");
        machine
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut arc = Command::new(env!("CARGO_BIN_EXE_arc"));
        arc.args(arguments).env("ARC_HOST_SOCKET", self.folder.join("data").join(os::SOCKET));
        arc.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        arc
    }

    fn arc(&self, arguments: &[&str]) -> Ran {
        self.command(arguments).output().unwrap().into()
    }

    /// The same with the answer as JSON.
    fn json(&self, arguments: &[&str]) -> Value {
        let ran = self.arc(&[arguments, &["--json"]].concat());
        assert_eq!(ran.out.lines().count(), 1, "{ran:?}");
        serde_json::from_str(&ran.out).unwrap()
    }

    fn layers(&self) -> String {
        self.bench.keyboard(self.keyboard, |keyboard| {
            let storage = keyboard.storage();
            let of_each = |name: &&str| name.starts_with("l-") && keyboard.has_layer_files();
            let names: Vec<_> = storage.names().filter(|name| *name == "layers.json" || of_each(name)).collect();
            let text = |name| String::from_utf8_lossy(&storage.get(name).unwrap().bytes).into_owned();
            names.into_iter().map(text).collect()
        })
    }

    fn feed(&self, arguments: &[&str], text: &str) -> Ran {
        let mut arc = self.command(arguments).stdin(Stdio::piped()).spawn().unwrap();
        arc.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        arc.wait_with_output().unwrap().into()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        self.service.stop();
        _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn what_it_shows() {
    let machine = Machine::new();
    let board = &machine.board;
    let status = machine.arc(&["status"]);
    assert_eq!((status.code, status.err.as_str()), (0, ""));
    let first = format!("keyboard  5.48.1  {board}  ready, in use");
    assert!(status.out.starts_with(&first), "{}", status.out);
    assert_eq!(machine.json(&["status"])["boards"][0]["serial"], json!(board));
    let setup = machine.json(&["setup", board]);
    assert!(setup["setup"]["layers"].as_array().unwrap().len() > 7);
    assert!(machine.arc(&["setup", board]).out.contains("\"name\": \"_QWERTY\""));
    assert_eq!(
        machine.arc(&["settings", "metricsSpace", "100"]).out,
        "debug          off\nfirmware       none\nfolder         none\nlogSpace       250\nmetricsSpace   100\ntrackballDays  45\n"
    );
    assert_eq!(machine.arc(&["settings", "folder", "/nobody/here"]).code, 0);
    assert_eq!(machine.arc(&["settings", "logSpace", "50"]).code, 0);
    assert_eq!(machine.arc(&["settings", "debug", "off"]).code, 0);
    assert_eq!(machine.arc(&["settings", "trackballDays", "none"]).code, 0);
    let settings = json!({"firmware": null, "folder": "/nobody/here", "logSpace": 50, "metricsSpace": 100, "debug": "off", "trackballDays": null, "app": {}});
    assert_eq!(machine.json(&["settings"]), settings);
    assert_eq!(machine.json(&["allow", "site"]), json!("no"));
    assert!(machine.arc(&["allow", "site"]).out.starts_with("it isn't allowed"));
    let events = machine.arc(&["watch", "0.2"]).out;
    let events: Vec<Value> = events.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let is_second = |event: &Value| event["event"] == "telemetry" && event["scans"].as_u64() >= Some(1500);
    assert!(events.iter().any(is_second), "{events:?}");
}

#[test]
fn one_change() {
    let machine = Machine::new();
    let board = &machine.board;
    let saved = Ran { out: "saved\n".into(), err: String::new(), code: 0 };
    assert_eq!(machine.arc(&["set", board, "_NAV", "R_R1_C4", "key", "KC_F9"]), saved);
    assert!(machine.layers().contains("KC_F9"));
    assert_eq!(machine.arc(&["set", board, "_NAV", "R_R1_C4", "key", "null"]), saved);
    assert!(!machine.layers().contains("KC_F9"));
    assert_eq!(machine.arc(&["set", board, "_NAV", "colour", "RED"]), saved);
    assert_eq!(machine.arc(&["set", board, "_NAV", "R_R1_C4", "led", "[10, 200]"]), saved);
    assert_eq!(machine.arc(&["set", board, "_APP", "label", "Apps"]), saved);
    let before = machine.layers();
    let mistake = machine.arc(&["set", board, "_NAV", "R_R1_C4", "key", "KC_F99"]);
    assert_eq!(
        (mistake.err.as_str(), mistake.code),
        ("a change is wrong\n  _NAV R_R1_C4 key: there's no keycode KC_F99\n", 1)
    );
    assert_eq!(machine.arc(&["set", board, "_NAV", "R_R9_C4", "key", "KC_A"]).code, 1);
    assert_eq!(machine.arc(&["set", "ABC", "_NAV", "R_R1_C4", "key", "KC_A"]).code, 1);
    assert_eq!(machine.layers(), before);
}

#[test]
fn the_keyboards_own_settings() {
    let machine = Machine::new();
    let board = &machine.board;
    let saved = machine.arc(&["set", board, "keyboard", "term", "180"]);
    assert_eq!((saved.out.as_str(), saved.code), ("saved, and the keyboard starts again now\n", 0), "{saved:?}");
    let term =
        || machine.bench.keyboard(machine.keyboard, |board| board.has_power().then(|| board.uses("tapping_term")));
    wait_until("it goes by that", || term() == Some(vec![181, 0]));
    wait_until("it's back", || machine.json(&["status"])["boards"][0]["stage"] == "ready");
    assert_eq!(machine.json(&["setup", board])["setup"]["keyboard"], json!({"term": 180}));
    let wrong = machine.arc(&["set", board, "keyboard", "term", "5"]);
    assert_eq!((wrong.err.as_str(), wrong.code), ("a change is wrong\n  keyboard term: 5 isn't 50 to 1000\n", 1));
    let backups = machine.arc(&["backups", board]).out;
    assert!(backups.contains("1 thing different") && backups.contains("as it is now"), "{backups}");

    let trackball = machine.arc(&["trackball", board]).out;
    assert!(
        trackball.starts_with("Its firmware can't record. It can from 6.6 on, on both halves\nRight trackball"),
        "{trackball}"
    );
    assert!(trackball.ends_with("recordings: 0 days, 0.0 MB\n"), "{trackball}");
    let wear = machine.arc(&["wear", board]).out;
    assert!(wear.starts_with("Right trackball\n") && wear.contains("Deceleration    0 days    Nothing yet"), "{wear}");

    assert_eq!(machine.arc(&["demo", board]).out, "done\n");
    wait_until("it shows off", || machine.bench.keyboard(machine.keyboard, |keyboard| keyboard.demo() == 1));
    assert_eq!(machine.arc(&["demo", board, "off"]).out, "done\n");
    assert!(machine.arc(&["demo", board, "wave"]).err.contains("only from 6.12 on"));
    assert!(machine.arc(&["wled", "my strip"]).err.starts_with("WLED's address is one like"));
    // nothing's there
    assert!(machine.arc(&["wled", "127.0.0.1:9"]).out.starts_with("trouble: "));
}

#[test]
fn a_list_of_changes() {
    let machine = Machine::new();
    let board = &machine.board;
    let before = machine.layers();
    let change = |was: Value, now: &str| {
        json!([{"layer": "_NAV", "part": "R_R1_C4", "field": "key", "was": was, "now": now}]).to_string()
    };
    let first = change(Value::Null, "KC_F9");
    assert_eq!(machine.feed(&["check", board, "-"], &first).out, "it can be saved\n");
    assert_eq!(machine.layers(), before);
    assert_eq!(machine.feed(&["save", board, "-"], &first).out, "saved\n");
    // another one that began before that
    let late = machine.feed(&["save", board, "-"], &change(Value::Null, "KC_F8"));
    let expected = "it was changed on another computer too\n  _NAV R_R1_C4 key: it's KC_F9 there now\n";
    assert_eq!((late.err.as_str(), late.code), (expected, 1));
    let unknown = machine.feed(&["save", board, "-"], &change(json!("KC_F9"), "KC_F99"));
    assert_eq!(unknown.err, "a change is wrong\n  _NAV R_R1_C4 key: there's no keycode KC_F99\n");
    // and back to how it was at the start
    let backups = machine.json(&["backups", board]);
    assert_eq!(backups.as_array().unwrap().len(), 2);
    assert_eq!(machine.arc(&["backups", board]).out.lines().count(), 2);
    let oldest = backups.as_array().unwrap().iter().map(|backup| backup["time"].as_u64().unwrap()).min().unwrap();
    assert_eq!(machine.arc(&["restore", board, &oldest.to_string()]).out, "saved\n");
    assert_eq!(machine.layers(), before);
}

#[test]
fn the_save_test_leaves_nothing_behind() {
    leaves_nothing_behind(made_up::keyboard(1, Times::faster(FAST)));
}

#[test]
fn the_save_test_with_a_file_for_each_layer() {
    leaves_nothing_behind(made_up::new_keyboard(1, Times::faster(FAST)));
}

fn leaves_nothing_behind(keyboard: Keyboard) {
    let machine = Machine::with(keyboard);
    let before = machine.layers();
    let test = machine.arc(&["savetest", &machine.board]);
    assert_eq!((test.code, test.out.lines().last()), (0, Some("passed")), "{test:?}");
    assert_eq!(machine.layers(), before);
    let log = fs::read_to_string(machine.folder.join("logs/savetest.jsonl")).unwrap();
    let result: Value = serde_json::from_str(&log).unwrap();
    assert_eq!((&result["normal"], &result["passed"]), (&json!(3168), &json!(true)));
    for save in result["saves"].as_array().unwrap() {
        let ms = ["shownMs", "filesMs", "otherHalfMs", "normalMs"].map(|name| save[name].as_f64().unwrap());
        assert!(ms.is_sorted(), "{save}");
        assert_eq!([&save["lowest"], &save["secondsUnder1000"], &save["why"]], [&json!(1500), &json!(0), &Value::Null]);
    }
}

#[test]
fn a_keyboard_that_gets_too_slow_fails_the_save_test() {
    // for so long that it counts on a busy computer too
    let times = Times { copy: Duration::from_secs(1), ..Times::faster(FAST) };
    let machine = Machine::with(made_up::keyboard(1, times));
    machine.bench.keyboard(machine.keyboard, |keyboard| keyboard.scans_while_copying = 900);
    let before = machine.layers();
    let test = machine.arc(&["savetest", &machine.board]);
    assert_eq!((test.code, test.out.lines().last()), (1, Some("failed")), "{test:?}");
    assert!(test.out.contains("seconds in a row had less than 1000 scans"), "{test:?}");
    assert_eq!(machine.layers(), before);
}

#[test]
fn a_save_test_that_is_stopped_puts_the_led_back() {
    let machine = Machine::new();
    let before = machine.layers();
    let test: Child = machine.command(&["savetest", &machine.board]).spawn().unwrap();
    wait_until("the test's first save", || machine.layers() != before);
    // not Ctrl-C's signal: a shell that runs the tests in the background has it ignored
    assert!(Command::new("kill").args(["-TERM", &test.id().to_string()]).status().unwrap().success());
    let test = Ran::from(test.wait_with_output().unwrap());
    assert_eq!((test.code, test.err.lines().last()), (1, Some("stopped")), "{test:?}");
    assert_eq!(machine.layers(), before);
}

#[test]
fn what_it_cant_do() {
    let machine = Machine::new();
    let wrong = machine.arc(&["flash", &machine.board]);
    assert_eq!((wrong.code, wrong.out.as_str()), (2, ""));
    assert!(wrong.err.starts_with("arc can't flash"), "{wrong:?}");
    let mut alone = machine.command(&["status"]);
    alone.env("ARC_HOST_SOCKET", machine.folder.join("no.sock"));
    let alone = Ran::from(alone.output().unwrap());
    assert!(alone.code == 1 && alone.err.contains("arc service on"), "{alone:?}");
    assert_eq!(machine.json(&["pick", "ABC"]), json!({"error": "it isn't plugged in"}));
}

/// Without an end, it goes on until nobody reads it any more or the service stops.
#[test]
fn watching_goes_on_until_the_service_stops() {
    let machine = Machine::new();
    let mut watch = machine.command(&["watch"]).spawn().unwrap();
    let mut heard = BufReader::new(watch.stdout.take().unwrap()).lines();
    for _ in 0..4 {
        heard.next().expect("it goes on").unwrap();
    }
    machine.service.stop();
    assert!(heard.all(|line| line.is_ok()));
    let watch = Ran::from(watch.wait_with_output().unwrap());
    assert_eq!((watch.code, watch.err.as_str()), (1, "the service has stopped\n"));
}
