//! What happened, in three files: `service.jsonl`, with a JSON object on each line, `build.jsonl`, with all that the builds
//! said in the same way, and `telemetry.csv`, with each second of a keyboard as it counted it itself. The times are UTC. A
//! file that's full gets a number, and the oldest one goes. The user sets how many are kept.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engine::{Level, Tag, Tags};
use serde_json::{Value, json};
use wire::signals::Telemetry;

use crate::settings::Logs;
use crate::worker::lock;

/// How the log says that an install begins, before what's installed.
pub const INSTALLS: &str = "the user installs ";
/// The same for an app layer that has got to a keyboard.
pub const HAS: &str = "has ";
pub const SAVED: &str = "saved";
/// The names of all logs, up to the first dot. `arc savetest` writes one too, and `build.log` is an earlier version's.
const NAMES: [&str; 4] = ["service", "build", "telemetry", "savetest"];
/// The old host's columns, so what reads its file can read this one.
const COLUMNS: &str = "time,device,second,scans,longest_us,storage_ms,idle_ms,other_ms,pages,erases,host_packets,\
split_rpcs,copy,reads,read_kb,storage_run_ms,cache_hit_pct\n";

pub struct Log {
    folder: PathBuf,
    builds: Mutex<File>,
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
    fn limit(&mut self, Logs { files, megabytes }: Logs) {
        if files < self.most {
            for number in files..self.most {
                // there may not be as many yet
                _ = fs::remove_file(self.numbered(number));
            }
        }
        (self.most, self.full) = (files, u64::from(megabytes) * 1_000_000);
    }

    fn numbered(&self, number: u32) -> PathBuf {
        let kind = self.path.extension().expect("a log has a kind").to_string_lossy();
        self.path.with_extension(format!("{number}.{kind}"))
    }

    /// Those that there are, the newest first.
    fn all(&self) -> Vec<PathBuf> {
        let older = (1..self.most).map(|number| self.numbered(number));
        [self.path.clone()].into_iter().chain(older).filter(|path| path.is_file()).collect()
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

/// The same for a whole second since 1970.
pub fn written_at_second(second: u64) -> String {
    written(Duration::from_secs(second))
}

/// The second since 1970 that a written moment is in.
pub fn seconds_of(written: &str) -> Option<u64> {
    let part = |from: usize, to: usize| written.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let (hour, minute, second) = (part(11, 13)?, part(14, 16)?, part(17, 19)?);
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // the way back from the one in `written`
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let (era, year) = (year / 400, year % 400);
    let days = era * 146_097 + year * 365 + year / 4 - year / 100 + (153 * month + 2) / 5 + day - 1;
    Some((days - 719_468) * 86_400 + hour * 3600 + minute * 60 + second)
}

fn now() -> String {
    written_at(SystemTime::now())
}

pub fn written_at(moment: SystemTime) -> String {
    written(moment.duration_since(UNIX_EPOCH).unwrap_or_default())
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

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Error => "error",
        Level::Warning => "warning",
        Level::Info => "info",
        Level::Debug => "debug",
    }
}

fn tag_name(tag: Tag) -> &'static str {
    match tag {
        Tag::Layers => "layers",
        Tag::Saving => "saving",
        Tag::Boards => "boards",
        Tag::Pedals => "pedals",
        Tag::Haptic => "haptic",
        Tag::Trackball => "trackball",
        Tag::Storage => "storage",
        Tag::Wled => "wled",
        Tag::Meetings => "meetings",
        Tag::Firmware => "firmware",
        Tag::Build => "build",
        Tag::Service => "service",
        Tag::App => "app",
    }
}

/// A line of the log as a mark on a graph, if it's one for that and about this board or none.
fn mark(line: &str, board: &str) -> Option<Value> {
    // most lines aren't, and reading them takes the longest
    if !["\"error\"", "\"saving\"", "\"layers\"", INSTALLS].iter().any(|some| line.contains(some)) {
        return None;
    }
    let line: Value = serde_json::from_str(line).ok()?;
    let (level, text) = (line["level"].as_str()?, line["text"].as_str()?);
    let has = |tag: Tag| line["tags"].as_array().is_some_and(|tags| tags.iter().any(|one| one == tag_name(tag)));
    let is_its = line["board"] == board;
    let what = if is_its && has(Tag::Saving) && text == SAVED {
        "save"
    } else if is_its && has(Tag::Layers) && line["isPrinted"] != true && text.starts_with(HAS) {
        "layer"
    } else if is_its && text.starts_with(INSTALLS) {
        "install"
    } else if level == "error" && !has(Tag::App) && (is_its || line["board"].is_null()) {
        "error"
    } else {
        return None;
    };
    let words = text.strip_prefix(HAS).filter(|_| what == "layer").or(text.strip_prefix(INSTALLS)).unwrap_or(text);
    Some(json!({"at": seconds_of(line["time"].as_str()?)?, "what": what, "words": words, "ms": line["ms"]}))
}

fn line(level: Level, tags: Tags, board: Option<&str>, text: &str, more: &[(&str, Value)]) -> String {
    let tags: Vec<_> = tags.iter().map(|tag| tag_name(*tag)).collect();
    let mut fields = vec![("time", json!(now())), ("level", json!(level_name(level))), ("tags", json!(tags))];
    fields.extend(board.map(|board| ("board", json!(board))));
    fields.push(("text", json!(text)));
    fields.extend_from_slice(more);
    // by hand, as serde_json would sort them
    let fields: Vec<_> = fields.iter().map(|(name, value)| format!("\"{name}\":{value}")).collect();
    format!("{{{}}}\n", fields.join(","))
}

impl Log {
    pub fn new(folder: PathBuf, limits: Logs) -> Log {
        let (most, full) = (limits.files, u64::from(limits.megabytes) * 1_000_000);
        let file = |name: &str, head| Mutex::new(File { path: folder.join(name), head, most, full });
        let (lines, builds) = (file("service.jsonl", ""), file("build.jsonl", ""));
        Log { lines, builds, telemetry: file("telemetry.csv", COLUMNS), folder }
    }

    pub fn limit(&self, limits: Logs) {
        for file in [&self.lines, &self.builds, &self.telemetry] {
            lock(file).limit(limits);
        }
    }

    /// Deletes all of them, and nothing else that's in the folder.
    pub fn clear(&self) -> io::Result<()> {
        let _held = [&self.lines, &self.builds, &self.telemetry].map(lock);
        for entry in fs::read_dir(&self.folder)? {
            let entry = entry?;
            let name = entry.file_name();
            let is_log =
                name.to_str().and_then(|name| name.split('.').next()).is_some_and(|name| NAMES.contains(&name));
            if is_log && entry.file_type()?.is_file() {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    /// `more` are the line's own fields.
    pub fn write(&self, level: Level, tags: Tags, board: Option<&str>, text: &str, more: &[(&str, Value)]) {
        self.keep(lock(&self.lines).add(&line(level, tags, board, text, more)));
    }

    /// Something that a build said.
    pub fn build(&self, level: Level, text: &str) {
        self.keep(lock(&self.builds).add(&line(level, &[Tag::Build], None, text, &[])));
    }

    pub fn telemetry(&self, board: &str, second: &Telemetry) {
        self.keep(lock(&self.telemetry).add(&telemetry_line(&now(), board, second)));
    }

    /// The files with the seconds, the newest first.
    pub fn telemetry_files(&self) -> Vec<PathBuf> {
        lock(&self.telemetry).all()
    }

    /// What happened that a keyboard's scans can show, the first first.
    pub fn marks(&self, board: &str) -> Vec<Value> {
        let files = lock(&self.lines).all();
        // one can have got another number since
        let texts = files.iter().rev().filter_map(|path| fs::read(path).ok());
        texts
            .flat_map(|text| {
                String::from_utf8_lossy(&text).lines().filter_map(|line| mark(line, board)).collect::<Vec<_>>()
            })
            .collect()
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
        for second in [0, 951_782_399, 951_782_400, 1_798_183_026, 4_107_542_400] {
            assert_eq!(seconds_of(&written_at_second(second)), Some(second));
        }
        assert_eq!([seconds_of("time"), seconds_of("2026-13-01T00:00:00Z"), seconds_of("")], [None; 3]);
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
    fn fewer_files_are_kept_at_once_and_all_can_go() {
        let folder = std::env::temp_dir().join(format!("arc-host-logs-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let log = Log::new(folder.clone(), Logs { files: 5, megabytes: 1 });
        log.write(Level::Info, &[Tag::Service], None, "one", &[]);
        for name in ["service.1.jsonl", "service.2.jsonl", "service.4.jsonl", "build.log", "mine.txt"] {
            fs::write(folder.join(name), "").unwrap();
        }
        let names = || {
            let mut all: Vec<_> =
                fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        };
        log.limit(Logs { files: 2, megabytes: 1 });
        assert_eq!(names(), ["build.log", "mine.txt", "service.1.jsonl", "service.jsonl"]);
        log.clear().unwrap();
        assert_eq!(names(), ["mine.txt"]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn marks_are_what_scans_can_show() {
        let of = |level, tags, board, text: &str| {
            mark(&line(level, tags, board, text, &[("ms", json!(12.5))]), "ONE").map(|mark| {
                assert_eq!((mark["at"].is_u64(), &mark["ms"]), (true, &json!(12.5)));
                format!("{} {}", mark["what"].as_str().unwrap(), mark["words"].as_str().unwrap())
            })
        };
        let one = Some("ONE");
        assert_eq!(of(Level::Info, &[Tag::Saving], one, SAVED).unwrap(), "save saved");
        assert_eq!(of(Level::Debug, &[Tag::Layers], one, "has Mail").unwrap(), "layer Mail");
        assert_eq!(of(Level::Info, &[Tag::Firmware], one, "the user installs 6.0").unwrap(), "install 6.0");
        assert_eq!(of(Level::Error, &[Tag::Wled], None, "it's gone").unwrap(), "error it's gone");
        assert_eq!(of(Level::Info, &[Tag::Saving], Some("TWO"), SAVED), None);
        assert_eq!(of(Level::Error, &[Tag::App], None, "the app: hm"), None);
        assert_eq!(of(Level::Warning, &[Tag::Saving], one, "it's slow"), None);
        assert_eq!(mark("not JSON, \"error\"", "ONE"), None);
    }

    #[test]
    fn a_second_has_the_old_hosts_columns() {
        let second = Telemetry { second: 7, scans: 3168, storage: 12, read: 544, ..Default::default() };
        let line = telemetry_line("T", "BOARD", &second);
        assert_eq!(line, "T,BOARD,7,3168,0,1.2,0.0,0.0,0,0,0,0,0,0,8.5,0.0,\n");
        assert_eq!(line.matches(',').count(), COLUMNS.matches(',').count());
    }
}
