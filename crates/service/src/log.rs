//! What happened, in two files: `service.jsonl`, with a JSON object on each line, and `telemetry.csv`, with each second of
//! a keyboard as it counted it itself. The times are UTC. A file that's full gets a number, and the oldest one goes.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engine::Level;
use serde_json::{Value, json};
use wire::signals::Telemetry;

use crate::worker::lock;

const FULL: u64 = 5_000_000;
/// The old host's columns, so what reads its file can read this one.
const COLUMNS: &str = "time,device,second,scans,longest_us,storage_ms,idle_ms,other_ms,pages,erases,host_packets,\
split_rpcs,copy,reads,read_kb,storage_run_ms,cache_hit_pct\n";

pub struct Log {
    lines: Mutex<File>,
    telemetry: Mutex<File>,
}

struct File {
    path: PathBuf,
    /// the first line of each
    head: &'static str,
    /// how many there are at most, this one and those that are full
    most: u32,
    full: u64,
}

impl File {
    fn numbered(&self, number: u32) -> PathBuf {
        let kind = self.path.extension().expect("a log has a kind").to_string_lossy();
        self.path.with_extension(format!("{number}.{kind}"))
    }

    /// Opens it each time, so nothing's lost if somebody moves it away.
    fn add(&self, line: &str) -> io::Result<()> {
        let size = fs::metadata(&self.path).map_or(0, |meta| meta.len());
        if size > 0 && size + line.len() as u64 > self.full {
            for number in (1..self.most - 1).rev() {
                // most of the time there aren't as many yet
                _ = fs::rename(self.numbered(number), self.numbered(number + 1));
            }
            fs::rename(&self.path, self.numbered(1))?;
        }
        self.path.parent().map_or(Ok(()), fs::create_dir_all)?;
        let mut file = OpenOptions::new().create(true).append(true).open(&self.path)?;
        let head = if file.metadata()?.len() == 0 { self.head } else { "" };
        file.write_all(format!("{head}{line}").as_bytes())
    }
}

/// A moment as `2026-12-25T07:17:06.416Z`.
fn written(since_1970: Duration) -> String {
    let (days, second) = (since_1970.as_secs() / 86_400, since_1970.as_secs() % 86_400);
    // Howard Hinnant's way from a day's number to its date, in years that start in March
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = era * 400 + year + u64::from(month <= 2);
    let (hour, minute, second) = (second / 3600, second / 60 % 60, second % 60);
    format!("{year}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z", since_1970.subsec_millis())
}

fn now() -> String {
    written(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default())
}

fn telemetry_line(time: &str, board: &str, second: &Telemetry) -> String {
    let tenths = |of: u16| format!("{:.1}", f32::from(of) / 10.0);
    let fields = [
        time.into(),
        board.into(),
        second.second.to_string(),
        second.scans.to_string(),
        second.longest_us.to_string(),
        tenths(second.storage),
        tenths(second.idle),
        tenths(second.other),
        second.pages.to_string(),
        second.erases.to_string(),
        second.host_packets.to_string(),
        second.split_rpcs.to_string(),
        (second.copy as u8).to_string(),
        second.reads.to_string(),
        format!("{:.1}", f32::from(second.read) * 16.0 / 1024.0),
        tenths(second.storage_run),
        second.cache_hits.map_or(String::new(), |share| share.to_string()),
    ];
    fields.join(",") + "\n"
}

impl Log {
    pub fn new(folder: PathBuf) -> Log {
        let file = |name: &str, head, most| Mutex::new(File { path: folder.join(name), head, most, full: FULL });
        Log { lines: file("service.jsonl", "", 5), telemetry: file("telemetry.csv", COLUMNS, 10) }
    }

    /// `more` are the line's own fields.
    pub fn write(&self, level: Level, board: Option<&str>, text: &str, more: &[(&str, Value)]) {
        let level = if level == Level::Warning { "warning" } else { "info" };
        let mut fields = vec![("time", json!(now())), ("level", json!(level))];
        fields.extend(board.map(|board| ("board", json!(board))));
        fields.push(("text", json!(text)));
        fields.extend_from_slice(more);
        // by hand, as serde_json would sort them
        let fields: Vec<_> = fields.iter().map(|(name, value)| format!("\"{name}\":{value}")).collect();
        self.keep(lock(&self.lines).add(&format!("{{{}}}\n", fields.join(","))));
    }

    pub fn telemetry(&self, board: &str, second: &Telemetry) {
        self.keep(lock(&self.telemetry).add(&telemetry_line(&now(), board, second)));
    }

    /// There's nowhere else to say it.
    fn keep(&self, written: io::Result<()>) {
        if let Err(why) = written {
            eprintln!("couldn't write the log: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments() {
        let at = |seconds: u64, ms| written(Duration::from_millis(seconds * 1000 + ms));
        assert_eq!(at(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(at(951_782_399, 999), "2000-02-28T23:59:59.999Z");
        assert_eq!(at(951_782_400, 0), "2000-02-29T00:00:00.000Z");
        assert_eq!(at(1_798_183_026, 416), "2026-12-25T07:17:06.416Z");
        assert_eq!(at(4_107_542_400, 5), "2100-03-01T00:00:00.005Z");
    }

    #[test]
    fn a_full_file_gets_a_number() {
        let folder = std::env::temp_dir().join(format!("arc-host-log-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let file = File { path: folder.join("some.csv"), head: "head\n", most: 3, full: 16 };
        for line in ["one\n", "two\n", "three\n", "four\n", "five\n", "six\n"] {
            file.add(line).unwrap();
        }
        let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(read("some.csv"), "head\nfive\nsix\n");
        assert_eq!(read("some.1.csv"), "head\nthree\nfour\n");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3, "the oldest went");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_second_has_the_old_hosts_columns() {
        let second = Telemetry { second: 7, scans: 3168, storage: 12, read: 544, ..Default::default() };
        let line = telemetry_line("T", "BOARD", &second);
        assert_eq!(line, "T,BOARD,7,3168,0,1.2,0.0,0.0,0,0,0,0,0,0,8.5,0.0,\n");
        assert_eq!(line.matches(',').count(), COLUMNS.matches(',').count());
    }
}
