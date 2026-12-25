//! Saves another colour for one led, then the old one again, and measures the keyboard meanwhile. Work in the background
//! has to leave it at 1,000 scans/s or more in every second, and only a second or two may have 800.
//!
//! The seconds are the keyboard's own, which it tells one by one. Each test adds a line to `savetest.jsonl`, next to the
//! service's logs, and `telemetry.csv` in there has each second of it.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::client::{Client, Heard, error};
use crate::{find, show, value_at};

/// The least scans in a second.
const LEAST: u64 = 1000;
/// The least for [`BURST`] seconds in a row, but no longer.
const LEAST_IN_BURST: u64 = 800;
const BURST: usize = 2;

/// So many seconds give the normal rate, if they're all nearly the same.
const BEFORE: usize = 10;
/// The keyboard may still be busy with something else at first.
const SETTLE: usize = 120;
/// The most that a save can take, until the rate is normal again.
const SAVE: usize = 150;
/// It's normal again after so many normal ones in a row.
const NORMAL_AGAIN: usize = 5;
/// Without a copy to the other half this long after the files are there, that half has them already.
const NO_COPY: usize = 30;
/// A keyboard that says nothing for so long doesn't say anything at all.
const SILENCE: Duration = Duration::from_secs(10);

/// The led that changes: the key at the top left.
const PART: &str = "L_R1_C1";
const FIELD: &str = "led";

/// One of the keyboard's seconds, when it told it.
#[derive(Clone, Debug)]
struct Second {
    at: Instant,
    scans: u64,
    copy: String,
}

enum Said {
    Service(Heard),
    /// Ctrl-C
    Stop,
}

struct Test {
    client: Client,
    heard: Receiver<Said>,
    board: String,
    /// what the service last said about a save
    saved: Value,
}

/// Nearly the normal rate.
fn is_normal(scans: u64, normal: u64) -> bool {
    scans * 100 >= normal * 95
}

/// Why these seconds aren't good enough, if they aren't.
fn too_slow(scans: &[u64]) -> Option<String> {
    let lowest = scans.iter().min()?;
    let longest = scans.split(|scans| *scans >= LEAST).map(<[u64]>::len).max().unwrap_or(0);
    if *lowest < LEAST_IN_BURST {
        Some(format!("a second had only {lowest} scans"))
    } else if longest > BURST {
        Some(format!("{longest} seconds in a row had less than {LEAST} scans"))
    } else {
        None
    }
}

impl Test {
    /// The keyboard's next second.
    fn second(&mut self) -> Result<Second, Value> {
        let until = Instant::now() + SILENCE;
        loop {
            let (event, at) = match self.heard.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Said::Service(Heard::Event(event, at))) => (event, at),
                Ok(Said::Service(Heard::Closed)) => return Err(error("the service has stopped")),
                Ok(Said::Stop) => return Err(error("stopped")),
                Err(_) => return Err(error("the keyboard doesn't say how fast it scans: is it still plugged in?")),
            };
            if event["board"] != self.board {
                continue;
            }
            if event["event"] == "saved" {
                self.saved = event;
            } else if event["event"] == "telemetry" {
                let scans = event["scans"].as_u64().unwrap_or(0);
                return Ok(Second { at, scans, copy: event["copy"].as_str().unwrap_or_default().into() });
            }
        }
    }

    /// The scans in a normal second.
    fn normal(&mut self) -> Result<u64, Value> {
        for _ in 0..SETTLE / BEFORE {
            let mut seconds = (0..BEFORE).map(|_| self.second()).collect::<Result<Vec<_>, Value>>()?;
            seconds.sort_by_key(|second| second.scans);
            let [least, most] = [0, BEFORE - 1].map(|at| seconds[at].scans);
            // a copy can be slow and steady for all of it
            let is_copying = seconds.iter().any(|second| second.copy == "copying");
            if is_normal(least, most) && !is_copying {
                return Ok(seconds[BEFORE / 2].scans);
            }
            eprintln!("it's busy with something else, at {least} to {most} scans a second");
        }
        Err(error("it's still busy with something else"))
    }

    fn setup(&mut self) -> Result<Value, Value> {
        self.client.ask(json!({"do": "setup", "board": self.board}))
    }

    /// Saves one change, and says what the keyboard did until it was back to normal.
    fn save(&mut self, change: &Value, normal: u64) -> Result<Value, Value> {
        let began = Instant::now();
        self.client.ask(json!({"do": "save", "board": self.board, "changes": [change]}))?;
        let done = Instant::now();
        let ms = |at: Instant| json!((at - began).as_millis() as u64);

        let (mut scans, mut after, mut failed) = (Vec::new(), 0, 0);
        let (mut is_copying, mut copied, mut again) = (false, None, Vec::new());
        while again.len() < NORMAL_AGAIN && scans.len() < SAVE {
            let second = self.second()?;
            if second.at < began {
                continue;
            }
            scans.push(second.scans);
            after += usize::from(second.at > done);
            match second.copy.as_str() {
                "copying" => is_copying = true,
                // the keyboard tries that again by itself
                "failed" if is_copying => (is_copying, failed) = (false, failed + 1),
                "same" if is_copying || after > NO_COPY => copied = copied.or(Some(second.at)),
                _ => {}
            }
            if copied.is_some() && is_normal(second.scans, normal) {
                again.push(second.at);
            } else {
                again.clear();
            }
        }
        let is_normal_again = again.len() == NORMAL_AGAIN;
        let why = match too_slow(&scans) {
            Some(why) => Some(why),
            None if copied.is_none() => Some(format!("the other half didn't have the files after {SAVE} seconds")),
            None if !is_normal_again => Some(format!("it wasn't back to normal after {SAVE} seconds")),
            None => None,
        };
        Ok(json!({
            "now": change["now"],
            "shownMs": self.saved["shownMs"],
            "filesMs": ms(done),
            "otherHalfMs": copied.map(ms),
            "failedCopies": failed,
            "normalMs": again.first().filter(|_| is_normal_again).map(|at| ms(*at)),
            "lowest": scans.iter().min(),
            "secondsUnder1000": scans.iter().filter(|scans| **scans < LEAST).count(),
            "why": why,
        }))
    }

    /// Both saves. However it goes, the led has its old colour at the end.
    fn both(&mut self, normal: u64) -> Result<Value, Value> {
        let before = self.setup()?;
        let layers = before["setup"]["layers"].as_array();
        let layer = layers.and_then(|layers| layers.iter().find(|layer| layer["when"] == "always"));
        let layer = layer.and_then(|layer| layer["name"].as_str()).ok_or_else(|| error("it has no layers"))?;
        let was = value_at(&before["setup"], layer, Some(PART), FIELD);
        let now = if was == "RED" { "GREEN" } else { "RED" };
        let there = json!({"layer": layer, "part": PART, "field": FIELD, "was": was, "now": now});
        let mut back = there.clone();
        (back["was"], back["now"]) = (there["now"].clone(), there["was"].clone());

        eprintln!("saving {now} for the top left key of {layer}");
        let saves = self.save(&there, normal).and_then(|first| {
            eprintln!("putting the old colour back");
            Ok(json!([first, self.save(&back, normal)?]))
        });
        if saves.is_err() {
            eprintln!("putting the old colour back");
            // a new connection, as the other one may be what failed. It's all right if it's there already
            let request = json!({"do": "save", "board": self.board, "changes": [back]});
            let is_back = Client::connect().and_then(|mut client| client.ask(request));
            is_back.map_err(|why| {
                error(format!("{PART} of {layer} is still {now}, and was {was} before: {}", show::error(&why)))
            })?;
        } else if self.setup()? != before {
            return Err(error("the setup isn't what it was before the test"));
        }
        saves
    }
}

/// Says what the test found, as `savetest.jsonl` has it.
pub fn run(serial: &str) -> Result<Value, Value> {
    let stop = os::Stop::catch();
    let mut client = Client::connect()?;
    let board = find(&mut client, serial)?.ok_or_else(|| error("it isn't plugged in"))?;
    if board["product"] != "keyboard" || board["isActive"] != true || board["stage"] != "ready" {
        return Err(error("it has to be a keyboard that's ready and in use: see arc status, and arc pick"));
    }
    let (to, heard) = channel();
    let stopped = to.clone();
    thread::spawn(move || {
        stop.wait();
        _ = stopped.send(Said::Stop);
    });
    let status = Client::connect()?.watch(to, Said::Service)?;
    let id = board["id"].as_str().unwrap_or_default().to_string();
    let mut test = Test { client, heard, board: id, saved: Value::Null };
    eprintln!("measuring how fast it normally scans");
    let normal = test.normal()?;
    let saves = test.both(normal)?;
    let result = json!({
        "time": SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
        "board": board["id"],
        "version": board["version"],
        "normal": normal,
        "passed": saves.as_array().is_some_and(|saves| saves.iter().all(|save| save["why"].is_null())),
        "saves": saves,
    });
    let path = Path::new(status["logs"].as_str().unwrap_or_default()).join("savetest.jsonl");
    let file = OpenOptions::new().create(true).append(true).open(&path);
    let written = file.and_then(|mut file| file.write_all(format!("{result}\n").as_bytes()));
    written.map_err(|why| error(format!("couldn't write {}: {why}", path.display())))?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_too_slow() {
        assert_eq!(too_slow(&[]), None);
        assert_eq!(too_slow(&[3000, 1000, 1001]), None);
        assert_eq!(too_slow(&[3000, 999, 800, 1000, 900, 900]), None, "two in a row, twice");
        assert_eq!(too_slow(&[3000, 799]).unwrap(), "a second had only 799 scans");
        assert_eq!(too_slow(&[900, 900, 900, 3000]).unwrap(), "3 seconds in a row had less than 1000 scans");
    }
}
