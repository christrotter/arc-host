//! What happened on each day, in numbers, in `days.jsonl`. The log says most of it too, but its oldest files go after a
//! while. What the service hadn't written yet when it ended, it counts from the log when it starts. For how long a keyboard
//! was used and how many keys were pressed there's nothing to count from, so up to a minute of that can be lost.
//!
//! A day starts at midnight where the computer is now. One that was somewhere else then can have a few hours of another.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use engine::{Tag, write_whole};
use serde_json::{Map, Value, json};

use crate::files::size;
use crate::log::{HAS, SAVED, has, seconds_of, written_at_second};
use crate::worker::lock;

/// How the log says that a keyboard is there, that none is, that the service has started, and that WLED is in trouble.
const IN_USE: &str = "this keyboard is in use";
const NONE_IN_USE: &str = "no keyboard is in use";
const STARTED: &str = " has started";
const WLED: &str = "WLED: ";
/// Between two times that it's written.
const KEEP: Duration = Duration::from_secs(60);
/// A day has less than 1 KB, so that's nothing.
const MOST: usize = 1_000;

/// What a keyboard did in a day.
#[derive(Clone, Debug, Default, PartialEq)]
struct Board {
    saves: u64,
    /// of all of them
    save_ms: f64,
    reconnects: u64,
    errors: u64,
    /// how many seconds it was there and awake
    used: u64,
    /// how many keys were pressed, never which. None if its firmware doesn't say
    keys: Option<u64>,
    /// how many of those with each app layer, by what the log calls it
    layers: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Day {
    /// those that aren't about a board
    errors: u64,
    dropouts: u64,
    boards: BTreeMap<String, Board>,
}

impl Board {
    fn read(from: &Value) -> Board {
        let number = |name: &str| from[name].as_u64().unwrap_or_default();
        let layers = from["layers"].as_object().into_iter().flatten();
        Board {
            saves: number("saves"),
            save_ms: from["saveMs"].as_f64().unwrap_or_default(),
            reconnects: number("reconnects"),
            errors: number("errors"),
            used: number("used"),
            keys: from["keys"].as_u64(),
            layers: layers.filter_map(|(name, seconds)| Some((name.clone(), seconds.as_u64()?))).collect(),
        }
    }

    fn json(&self) -> Value {
        let Board { saves, save_ms, reconnects, errors, used, keys, layers } = self;
        let save_ms = save_ms.round();
        json!({
            "saves": saves, "saveMs": save_ms, "reconnects": reconnects, "errors": errors, "used": used, "keys": keys,
            "layers": layers,
        })
    }
}

#[derive(Default)]
struct Counts {
    days: BTreeMap<String, Day>,
    /// when the last line was that's been counted, as the log has it
    until: String,
    /// how many seconds this computer's clock is ahead of UTC
    ahead: i64,
    /// no keyboard was there since the service started, after one was
    is_gone: bool,
    /// the app layer that each keyboard has
    layers: BTreeMap<String, String>,
    unwritten: Option<Instant>,
}

impl Counts {
    fn day(&mut self, at: u64) -> &mut Day {
        let date = date_of(at, self.ahead);
        self.unwritten.get_or_insert_with(Instant::now);
        self.days.entry(date).or_default()
    }

    fn hear(&mut self, line: &str) {
        // most lines aren't counted, and reading them takes the longest
        if !["\"error\"", "\"saving\"", "\"layers\"", IN_USE, NONE_IN_USE, STARTED, WLED]
            .iter()
            .any(|some| line.contains(some))
        {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(line) else { return };
        let (Some(time), Some(text)) = (line["time"].as_str(), line["text"].as_str()) else { return };
        let Some(at) = seconds_of(time) else { return };
        // the computer's clock may have been set back
        if time > self.until.as_str() {
            self.until = time.into();
        }
        let board = line["board"].as_str();
        let on = |day: &mut Day, count: &dyn Fn(&mut Board)| {
            if let Some(board) = board {
                count(day.boards.entry(board.into()).or_default());
            }
        };
        if line["isPrinted"] != true {
            if has(&line, Tag::Saving) && text == SAVED {
                let ms = line["ms"].as_f64().unwrap_or_default();
                on(self.day(at), &|board| {
                    board.saves += 1;
                    board.save_ms += ms;
                });
            } else if has(&line, Tag::Layers) && text.starts_with(HAS) {
                let layer = text[HAS.len()..].to_owned();
                self.layers.extend(board.map(|board| (board.into(), layer)));
            } else if text.starts_with(NONE_IN_USE) {
                self.is_gone = true;
            } else if text.starts_with(IN_USE) {
                if std::mem::take(&mut self.is_gone) {
                    on(self.day(at), &|board| board.reconnects += 1);
                }
            } else if has(&line, Tag::Service) && text.ends_with(STARTED) {
                self.is_gone = false;
            } else if has(&line, Tag::Wled) && text.starts_with(WLED) {
                self.day(at).dropouts += 1;
            }
        }
        if line["level"] == "error" && !has(&line, Tag::App) {
            match board {
                Some(_) => on(self.day(at), &|board| board.errors += 1),
                None => self.day(at).errors += 1,
            }
        }
    }

    fn write(&mut self, file: &Path) -> Result<(), String> {
        while self.days.len() > MOST {
            self.days.pop_first();
        }
        let last = self.days.len().saturating_sub(1);
        let line = |(i, (date, day)): (usize, (&String, &Day))| {
            let boards: Map<_, _> = day.boards.iter().map(|(id, board)| (id.clone(), board.json())).collect();
            let mut line = json!({"date": date, "errors": day.errors, "dropouts": day.dropouts, "boards": boards});
            if i == last {
                line["until"] = json!(self.until);
            }
            format!("{line}\n")
        };
        let text: String = self.days.iter().enumerate().map(line).collect();
        self.unwritten = None;
        write_whole(file, text.as_bytes()).map_err(|why| format!("couldn't write {}: {why}", file.display()))
    }
}

/// A day's date where the computer is.
pub fn date_of(at: u64, ahead: i64) -> String {
    written_at_second(at.saturating_add_signed(ahead))[..10].into()
}

pub struct Days {
    file: PathBuf,
    counts: Mutex<Counts>,
}

impl Days {
    /// `logs` are the files of the log, the newest first, and `ahead` is how far the clock is ahead of UTC.
    pub fn open(file: PathBuf, logs: &[PathBuf], ahead: i64) -> Days {
        let mut counts = Counts { ahead, ..Counts::default() };
        for line in fs::read_to_string(&file).unwrap_or_default().lines() {
            // one that somebody broke is left out
            let Ok(line) = serde_json::from_str::<Value>(line) else { continue };
            let Some(date) = line["date"].as_str() else { continue };
            let number = |name: &str| line[name].as_u64().unwrap_or_default();
            let boards = line["boards"].as_object().into_iter().flatten();
            let boards = boards.map(|(id, board)| (id.clone(), Board::read(board))).collect();
            let day = Day { errors: number("errors"), dropouts: number("dropouts"), boards };
            counts.until = counts.until.max(line["until"].as_str().unwrap_or_default().into());
            counts.days.insert(date.into(), day);
        }
        let mut texts = Vec::new();
        let time = |line: &str| Some(serde_json::from_str::<Value>(line).ok()?["time"].as_str()?.to_owned());
        for path in logs {
            // somebody may have broken a character
            let text = String::from_utf8_lossy(&fs::read(path).unwrap_or_default()).into_owned();
            let is_enough = text.lines().find_map(time).is_some_and(|first| first <= counts.until);
            texts.push(text);
            if is_enough {
                break;
            }
        }
        let until = counts.until.clone();
        let is_new = |line: &&str| until.is_empty() || time(line).is_some_and(|time| time > until);
        texts.iter().rev().flat_map(|text| text.lines()).filter(is_new).for_each(|line| counts.hear(line));
        Days { file, counts: Mutex::new(counts) }
    }

    /// A line has been written to the log.
    pub fn hear(&self, line: &str) {
        lock(&self.counts).hear(line);
    }

    /// A keyboard was there for another second, and didn't sleep.
    pub fn was_used(&self, board: &str, at: u64) {
        let mut counts = lock(&self.counts);
        let layer = counts.layers.get(board).cloned();
        let today = counts.day(at).boards.entry(board.into()).or_default();
        today.used += 1;
        if let Some(layer) = layer {
            *today.layers.entry(layer).or_default() += 1;
        }
    }

    /// So many keys more were pressed on a keyboard.
    pub fn were_pressed(&self, board: &str, at: u64, keys: u32) {
        let mut counts = lock(&self.counts);
        *counts.day(at).boards.entry(board.into()).or_default().keys.get_or_insert(0) += u64::from(keys);
    }

    /// Now and then: writes what's new. It stays a minute or so of work if that doesn't go.
    pub fn look(&self, ahead: i64, faster: u32) -> Result<(), String> {
        let mut counts = lock(&self.counts);
        counts.ahead = ahead;
        let is_due = counts.unwritten.is_some_and(|since| since.elapsed() > KEEP / faster);
        if is_due { counts.write(&self.file) } else { Ok(()) }
    }

    pub fn finish(&self) -> Result<(), String> {
        let mut counts = lock(&self.counts);
        if counts.unwritten.is_some() { counts.write(&self.file) } else { Ok(()) }
    }

    pub fn size(&self) -> u64 {
        size(&self.file)
    }

    /// These days of a keyboard, and how long it had each app layer in them, the longest first. What there's nothing about
    /// is null.
    pub fn json(&self, board: &str, dates: &[String]) -> (Vec<Value>, Vec<Value>) {
        let counts = lock(&self.counts);
        let mut layers = BTreeMap::new();
        let day = |date: &String| {
            let Some(day) = counts.days.get(date) else { return json!({"date": date}) };
            let of = day.boards.get(board).cloned().unwrap_or_default();
            for (name, seconds) in &of.layers {
                *layers.entry(name.clone()).or_insert(0) += seconds;
            }
            json!({
                "date": date,
                "saves": of.saves,
                "saveMs": (of.saves > 0).then(|| (of.save_ms / of.saves as f64).round()),
                "reconnects": of.reconnects,
                "errors": of.errors + day.errors,
                "dropouts": day.dropouts,
                "used": of.used,
                "keys": of.keys,
            })
        };
        let days = dates.iter().map(day).collect();
        let mut layers: Vec<(String, u64)> = layers.into_iter().collect();
        layers.sort_by_key(|(_, seconds)| std::cmp::Reverse(*seconds));
        (days, layers.into_iter().map(|(name, seconds)| json!({"layer": name, "seconds": seconds})).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-27T14:03:00Z
    const AT: u64 = 1_798_380_180;

    fn line(at: u64, level: &str, tag: &str, board: Option<&str>, text: &str) -> String {
        let time = written_at_second(at);
        json!({"time": time, "level": level, "tags": [tag], "board": board, "text": text, "ms": 300}).to_string()
    }

    #[test]
    fn a_day_is_counted_once_whenever_the_service_stopped() {
        let folder = std::env::temp_dir().join(format!("arc-host-days-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let (file, log) = (folder.join("days.jsonl"), folder.join("service.jsonl"));
        let one = Some("ONE");
        let lines = [
            line(AT, "info", "service", None, "the service 1.0 has started"),
            line(AT + 1, "info", "boards", one, "this keyboard is in use now"),
            line(AT + 2, "info", "saving", one, SAVED),
            line(AT + 3, "info", "boards", None, "no keyboard is in use now"),
            line(AT + 4, "info", "boards", one, "this keyboard is in use now"),
            line(AT + 5, "warning", "wled", None, "WLED: it doesn't answer"),
            line(AT + 6, "error", "service", None, "it's gone"),
            line(AT + 7, "error", "app", None, "the app's own"),
            line(AT + 8, "error", "saving", one, "a save failed"),
            line(AT + 9, "error", "saving", Some("TWO"), "a save failed"),
            line(AT + 10, "debug", "layers", one, "has Mail"),
            // the next day, two hours east
            line(AT + 10 * 3600, "info", "saving", one, SAVED),
        ];
        fs::write(&log, lines.join("\n")).unwrap();
        let dates = ["2026-12-26", "2026-12-27", "2026-12-28"].map(String::from);
        let days = Days::open(file.clone(), std::slice::from_ref(&log), 2 * 3600);
        let day = |date: &str, saves: u64, ms: Value, rest: [u64; 4]| {
            let [reconnects, errors, dropouts, used] = rest;
            json!({
                "date": date, "saves": saves, "saveMs": ms, "reconnects": reconnects, "errors": errors,
                "dropouts": dropouts, "used": used, "keys": null,
            })
        };
        let first = json!({"date": "2026-12-26"});
        let (got, layers) = days.json("ONE", &dates);
        let second = day("2026-12-27", 1, json!(300.0), [1, 2, 1, 0]);
        assert_eq!(got, [first.clone(), second.clone(), day("2026-12-28", 1, json!(300.0), [0; 4])]);
        assert!(layers.is_empty(), "how long isn't in the log");
        days.was_used("ONE", AT + 11 * 3600);
        days.hear(&line(AT + 11 * 3600, "debug", "layers", one, "has no app layer"));
        days.was_used("ONE", AT + 11 * 3600 + 1);
        days.was_used("ONE", AT + 11 * 3600 + 2);
        days.were_pressed("ONE", AT + 11 * 3600, 40);
        days.were_pressed("ONE", AT + 11 * 3600 + 10, 2);
        days.finish().unwrap();

        // the same log again, with one more save
        let more = line(AT + 12 * 3600, "info", "saving", one, SAVED);
        fs::write(&log, format!("{}\n{more}", lines.join("\n"))).unwrap();
        let days = Days::open(file, &[log], 2 * 3600);
        let (got, layers) = days.json("ONE", &dates);
        let mut third = day("2026-12-28", 2, json!(300.0), [0, 0, 0, 3]);
        third["keys"] = json!(42);
        assert_eq!(got, [first, second, third]);
        assert_eq!(layers, [json!({"layer": "no app layer", "seconds": 2}), json!({"layer": "Mail", "seconds": 1})]);
        fs::remove_dir_all(folder).unwrap();
    }
}
