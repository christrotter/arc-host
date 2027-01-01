//! `arc`, the command line. It asks the service for everything, as the app does.

mod savetest;
mod show;

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::process::{ExitCode, exit};
use std::sync::mpsc::channel;
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs, path};

use client::{Client, Heard, error};
use os::{Login, login};
use serde_json::{Value, json};

const HELP: &str = "arc COMMAND, for the arcboard keyboard and the arcpedals

  status                              what's plugged in, what's in front, and what doesn't work
  watch [SECONDS]                     what happens, a JSON object on each line
  setup BOARD                         a keyboard's setup, as JSON
  set BOARD LAYER [PART] FIELD VALUE  change one thing and save it, as in: set … _NAV R_R1_C4 key KC_F9
  set BOARD keyboard NAME VALUE       the same for one of the keyboard's own settings, as in: set … keyboard term 200
  save BOARD FILE                     save the changes in a file, or with - what comes in, as a JSON list
  check BOARD FILE                    what wouldn't work if they were saved
  savetest BOARD                      how fast the keyboard scans during a save, which takes about two minutes
  pick BOARD | none                   the keyboard to use when there are more
  backups BOARD                       the setups that this computer has kept
  restore BOARD TIME | FOLDER         put one of them back, or the files in a folder
  demo BOARD [wave | off]             the keyboard shows off, until a key is pressed. wave is a rainbow over every led
  trackball BOARD                     when its trackballs were cleaned, and what's recorded of them
  wear BOARD                          how much worse the trackballs roll than when they were clean
  wled ADDRESS                        how the WLED there is
  settings [NAME VALUE]               folder PATH | none, firmware PATH | none, logSpace MB, metricsSpace MB,
                                      debug off | service | keyboard | all, trackballDays N | none
  allow site | control                have the OS ask you for a permission
  service [on | off]                  whether the service runs, from now on and after each login

BOARD is a serial from status. With --json an answer is one line of JSON.
ARC_HOST_SOCKET is the socket of another service. There's no command that flashes: a person does that, in the app.";

/// How an answer is written for a person.
type Text = fn(&Value) -> String;

/// Ends quietly if nobody reads it any more, as in `arc watch | head`.
pub fn say(line: &str) {
    if writeln!(io::stdout(), "{line}").is_err() {
        exit(0);
    }
}

fn connect() -> Result<Client, Value> {
    Client::connect().map_err(|why| error(format!("the service doesn't run (arc service on): {why}")))
}

/// The board with this serial, plugged in or not, as the service knows it.
fn id_of(client: &mut Client, serial: &str) -> Result<String, Value> {
    let board = find(client, serial)?;
    Ok(board.as_ref().and_then(|board| board["id"].as_str()).unwrap_or(serial).into())
}

/// The board with this serial, as `status` has it.
fn find(client: &mut Client, serial: &str) -> Result<Option<Value>, Value> {
    let status = client.ask(json!({"do": "status"}))?;
    let boards = status["boards"].as_array().cloned().unwrap_or_default();
    Ok(boards.into_iter().find(|board| [&board["serial"], &board["id"]].contains(&&json!(serial))))
}

/// The changes in a file.
fn changes_in(file: &str) -> Result<Value, Value> {
    let mut text = String::new();
    let read = match file {
        "-" => io::stdin().read_to_string(&mut text).map(|_| ()),
        file => fs::read_to_string(file).map(|read| text = read),
    };
    read.map_err(|why| error(format!("couldn't read {file}: {why}")))?;
    serde_json::from_str(&text).map_err(|why| error(format!("{file} isn't JSON: {why}")))
}

/// A value from the command line: text, but for what can only be JSON.
fn value(text: &str) -> Result<Value, Value> {
    match text.chars().next() {
        _ if text == "null" => Ok(Value::Null),
        Some('{' | '[' | '"') => serde_json::from_str(text).map_err(|why| error(format!("{text} isn't JSON: {why}"))),
        _ => Ok(text.into()),
    }
}

/// What's at a place of a setup, as the app has it. Null for nothing.
fn value_at<'a>(setup: &'a Value, layer: &str, part: Option<&str>, field: &str) -> &'a Value {
    let place = Some(&setup["appPlace"]).filter(|place| place["name"] == layer);
    let layers = setup["layers"].as_array().into_iter().flatten();
    let Some(found) = place.or_else(|| layers.into_iter().find(|other| other["name"] == layer)) else {
        return &Value::Null;
    };
    match part {
        Some(part) => &found["parts"][part][field],
        None if field == "when" => &found["when"],
        None => &found["settings"][field],
    }
}

fn watch(seconds: Option<f64>) -> Result<(), Value> {
    let until = seconds.map(|seconds| Instant::now() + Duration::from_secs_f64(seconds));
    let (to, heard) = channel();
    connect()?.watch(to, |heard| heard)?;
    loop {
        let wait = until.map_or(Duration::MAX, |until| until.saturating_duration_since(Instant::now()));
        match heard.recv_timeout(wait) {
            Ok(Heard::Event(event, _)) => say(&event.to_string()),
            Ok(Heard::Closed) => return Err(error("the service has stopped")),
            Err(_) => return Ok(()),
        }
    }
}

fn service(turn: Option<bool>) -> Result<Value, Value> {
    login::leave_link().map_err(error)?;
    match turn {
        Some(true) => login::set_at_login(true).and_then(|()| login::start()).map_err(error)?,
        Some(false) => login::stop().map_err(error)?,
        None => {}
    }
    let is_wanted = turn == Some(true) && login::status() == Login::On;
    let until = Instant::now() + Duration::from_secs(5);
    while is_wanted && Client::connect().is_err() && Instant::now() < until {
        sleep(Duration::from_millis(50));
    }
    let at_login = match login::status() {
        Login::On => "on",
        Login::NotAtLogin => "not at login",
        Login::Off => "off",
        Login::NeedsUser => "needs the user",
        Login::NotFound => "not found",
    };
    Ok(json!({"atLogin": at_login, "runs": Client::connect().is_ok()}))
}

/// What a command answers, and how that's written for a person. `None` if it isn't used rightly.
fn answer(arguments: &[&str]) -> Option<Result<(Value, Text), Value>> {
    /// Asks something of the service about a board.
    fn of(serial: &str, mut request: Value) -> Result<Value, Value> {
        let mut client = connect()?;
        request["board"] = id_of(&mut client, serial)?.into();
        client.ask(request)
    }
    let ask = |request: Value| connect().and_then(|mut client| client.ask(request));
    let set = |board: &str, layer: &str, part: Option<&str>, field: &str, now: &str| {
        let setup = of(board, json!({"do": "setup"}))?;
        let was = value_at(&setup["setup"], layer, part, field);
        let mut change = BTreeMap::from([("layer", json!(layer)), ("field", json!(field)), ("was", was.clone())]);
        change.insert("now", value(now)?);
        change.extend(part.map(|part| ("part", json!(part))));
        let checked = of(board, json!({"do": "check", "changes": [change]}))?;
        let is_here = |at: &Value| ["layer", "part", "field"].iter().all(|name| at.get(name) == change.get(name));
        let problems = checked["problems"].as_array().into_iter().flatten();
        // most likely it's a typing error
        match problems.into_iter().find(|problem| is_here(&problem["at"])) {
            Some(problem) => Err(error(format!("{}, so nothing was saved", show::text(&problem["why"])))),
            None => of(board, json!({"do": "save", "changes": [change]})),
        }
    };
    let set_keyboard = |board: &str, name: &str, now: &str| {
        let was = of(board, json!({"do": "setup"}))?["setup"]["keyboard"][name].take();
        // a number is one here
        let now = serde_json::from_str(now).unwrap_or_else(|_| json!(now));
        of(board, json!({"do": "save", "changes": [{"keyboard": name, "was": was, "now": now}]}))
    };
    let (result, text): (_, Text) = match arguments {
        ["status"] => (ask(json!({"do": "status"})), show::status),
        ["setup", board] => (of(board, json!({"do": "setup"})), |setup| format!("{setup:#}")),
        ["set", board, "keyboard", name, value] => (set_keyboard(board, name, value), show::saved),
        ["set", board, layer, field, value] => (set(board, layer, None, field, value), show::saved),
        ["set", board, layer, part, field, value] => (set(board, layer, Some(part), field, value), show::saved),
        ["save", board, file] => {
            (changes_in(file).and_then(|changes| of(board, json!({"do": "save", "changes": changes}))), show::saved)
        }
        ["check", board, file] => {
            (changes_in(file).and_then(|changes| of(board, json!({"do": "check", "changes": changes}))), show::checked)
        }
        ["savetest", board] => (savetest::run(board), show::savetest),
        ["pick", "none"] => (ask(json!({"do": "pick", "board": null})), show::boards),
        ["pick", board] => {
            let pick = || {
                let mut client = connect()?;
                let found = find(&mut client, board)?.ok_or_else(|| error("it isn't plugged in"))?;
                client.ask(json!({"do": "pick", "board": found["id"]}))
            };
            (pick(), show::boards)
        }
        ["backups", board] => (of(board, json!({"do": "backups"})), show::backups),
        ["restore", board, what] => {
            let restore = || match what.parse::<u64>() {
                Ok(time) => of(board, json!({"do": "restore", "time": time})),
                Err(_) => {
                    let folder = path::absolute(what).map_err(error)?;
                    of(board, json!({"do": "restore", "folder": folder}))
                }
            };
            (restore(), show::saved)
        }
        ["demo", board] => (of(board, json!({"do": "demo", "on": true})), show::done),
        ["demo", board, "wave"] => (of(board, json!({"do": "demo", "on": true, "which": "wave"})), show::done),
        ["demo", board, "off"] => (of(board, json!({"do": "demo", "on": false})), show::done),
        ["trackball", board] => (of(board, json!({"do": "trackball"})), show::trackball),
        ["wear", board] => (of(board, json!({"do": "wear"})), show::wear),
        ["wled", address] => (ask(json!({"do": "wled", "address": address})), show::wled),
        ["settings"] => (ask(json!({"do": "settings"})), show::settings),
        ["settings", name, value] => {
            let now = match *value {
                value if *name == "debug" => Ok(json!(value)),
                number if number.parse::<u32>().is_ok() => Ok(json!(number.parse::<u32>().ok())),
                "none" => Ok(Value::Null),
                "on" => Ok(json!(true)),
                "off" => Ok(json!(false)),
                folder => path::absolute(folder).map(|folder| json!(folder)).map_err(error),
            };
            let change = |now| ask(json!({"do": "settings", "change": {*name: now}}));
            (now.and_then(change), show::settings)
        }
        ["allow", what] => (ask(json!({"do": "allow", "what": what})), show::allowed),
        ["service"] => (service(None), show::service),
        ["service", turn @ ("on" | "off")] => (service(Some(*turn == "on")), show::service),
        _ => return None,
    };
    Some(result.map(|answer| (answer, text)))
}

fn main() -> ExitCode {
    let mut arguments: Vec<String> = env::args().skip(1).collect();
    let is_json = arguments.iter().any(|argument| argument == "--json");
    arguments.retain(|argument| argument != "--json");
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        [] | ["help" | "--help" | "-h"] => {
            say(HELP);
            return ExitCode::SUCCESS;
        }
        ["--version"] => {
            say(env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        ["watch"] => watch(None).map(|()| None),
        ["watch", seconds] if seconds.parse().is_ok_and(|seconds: f64| (0.0..1e9).contains(&seconds)) => {
            watch(seconds.parse().ok()).map(|()| None)
        }
        _ => match answer(&arguments) {
            Some(result) => result.map(Some),
            None => {
                eprintln!("arc can't {}\n\n{HELP}", arguments.join(" "));
                return ExitCode::from(2);
            }
        },
    };
    match result {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some((answer, text))) => {
            say(&if is_json { answer.to_string() } else { text(&answer) });
            // a test that ran and didn't pass
            if answer["passed"] == false { ExitCode::FAILURE } else { ExitCode::SUCCESS }
        }
        Err(why) => {
            if is_json {
                say(&why.to_string());
            } else {
                eprintln!("{}", show::error(&why));
            }
            ExitCode::FAILURE
        }
    }
}
