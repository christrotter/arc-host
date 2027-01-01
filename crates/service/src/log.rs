//! What happened, in two files: `service.jsonl`, with a JSON object on each line, and `build.jsonl`, with all that the builds
//! said in the same way. The times are UTC. The user sets how much all logs may have together. What a keyboard counts itself
//! is in `scans.rs`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engine::{Level, Tag, Tags};
use serde_json::{Value, json};

use crate::days::Days;
use crate::files::{Rolled, make_room, oldest_first, size};
use crate::worker::lock;

/// How the log says that an install begins, before what's installed.
pub const INSTALLS: &str = "the user installs ";
/// The same for an app layer that has got to a keyboard.
pub const HAS: &str = "has ";
pub const SAVED: &str = "saved";
/// The names of all logs, up to the first dot. `arc savetest` writes one too, and `build.log` and `telemetry.csv` are
/// earlier versions'.
const NAMES: [&str; 4] = ["service", "build", "telemetry", "savetest"];

pub struct Log {
    folder: PathBuf,
    files: Mutex<Files>,
    /// counts what's written
    days: Option<Days>,
}

struct Files {
    lines: Rolled,
    builds: Rolled,
    /// how much all logs may have together, in bytes
    most: u64,
}

impl Files {
    /// So that it all fits, also once the ones that are written to are full.
    fn make_room(&self, folder: &Path) -> io::Result<()> {
        let all: u64 = logs_in(folder)?.iter().map(|path| size(path)).sum();
        let coming = self.lines.room() + self.builds.room();
        let older = oldest_first([self.lines.older(), self.builds.older()].concat());
        make_room(older, all + coming, self.most)
    }
}

/// All logs that are in the folder, and nothing else.
fn logs_in(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut all = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let is_log = name.to_str().and_then(|name| name.split('.').next()).is_some_and(|name| NAMES.contains(&name));
        if is_log && entry.file_type()?.is_file() {
            all.push(entry.path());
        }
    }
    Ok(all)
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

/// Whether a line of the log is about that.
pub fn has(line: &Value, tag: Tag) -> bool {
    line["tags"].as_array().is_some_and(|tags| tags.iter().any(|one| one == tag_name(tag)))
}

/// A line of the log as a mark on a graph, if it's one for that and about this board or none.
fn mark(line: &str, board: &str) -> Option<Value> {
    // most lines aren't, and reading them takes the longest
    if !["\"error\"", "\"saving\"", "\"layers\"", INSTALLS].iter().any(|some| line.contains(some)) {
        return None;
    }
    let line: Value = serde_json::from_str(line).ok()?;
    let (level, text) = (line["level"].as_str()?, line["text"].as_str()?);
    let has = |tag| has(&line, tag);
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
    /// `most` is how much all of them may have together, in bytes.
    pub fn new(folder: PathBuf, most: u64) -> Log {
        let file = |name: &str| Rolled::new(folder.join(name), "");
        let files = Files { lines: file("service.jsonl"), builds: file("build.jsonl"), most };
        Log { files: Mutex::new(files), folder, days: None }
    }

    /// The same, and it counts each day in this file. `ahead` is how many seconds the computer's clock is ahead of UTC.
    pub fn counting(self, file: PathBuf, ahead: i64) -> Log {
        let logs = lock(&self.files).lines.all();
        Log { days: Some(Days::open(file, &logs, ahead)), ..self }
    }

    pub fn days(&self) -> Option<&Days> {
        self.days.as_ref()
    }

    pub fn limit(&self, most: u64) {
        let mut files = lock(&self.files);
        files.most = most;
        self.keep(files.make_room(&self.folder));
    }

    /// How much all of them have, in bytes.
    pub fn size(&self) -> u64 {
        logs_in(&self.folder).unwrap_or_default().iter().map(|path| size(path)).sum()
    }

    /// Deletes all of them, and nothing else that's in the folder.
    pub fn clear(&self) -> io::Result<()> {
        let _held = lock(&self.files);
        logs_in(&self.folder)?.into_iter().try_for_each(fs::remove_file)
    }

    fn add(&self, line: &str, pick: impl Fn(&Files) -> &Rolled) {
        let files = lock(&self.files);
        self.keep(
            pick(&files).add(line).and_then(|is_new| if is_new { files.make_room(&self.folder) } else { Ok(()) }),
        );
    }

    /// `more` are the line's own fields.
    pub fn write(&self, level: Level, tags: Tags, board: Option<&str>, text: &str, more: &[(&str, Value)]) {
        let line = line(level, tags, board, text, more);
        if let Some(days) = &self.days {
            days.hear(&line);
        }
        self.add(&line, |files| &files.lines);
    }

    /// Something that a build said.
    pub fn build(&self, level: Level, text: &str) {
        self.add(&line(level, &[Tag::Build], None, text, &[]), |files| &files.builds);
    }

    /// What happened that a keyboard's scans can show, the first first.
    pub fn marks(&self, board: &str) -> Vec<Value> {
        let files = lock(&self.files).lines.all();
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
    fn the_oldest_go_when_theres_less_room_and_all_can_go() {
        let folder = std::env::temp_dir().join(format!("arc-host-logs-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let log = Log::new(folder.clone(), 100_000_000);
        log.write(Level::Info, &[Tag::Service], None, "one", &[]);
        // the first is the newest
        let old = ["service.1.jsonl", "build.1.jsonl", "service.2.jsonl"];
        for (name, seconds) in old.iter().zip([30, 20, 10]) {
            let file = fs::File::create(folder.join(name)).unwrap();
            file.set_len(5_000_000).unwrap();
            file.set_modified(UNIX_EPOCH + Duration::from_secs(seconds)).unwrap();
        }
        for name in ["build.log", "mine.txt"] {
            fs::write(folder.join(name), "").unwrap();
        }
        let names = || {
            let mut all: Vec<_> =
                fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        };
        assert!(log.size() > 15_000_000);
        log.limit(21_000_000);
        // two of them still need up to 5 MB each
        assert_eq!(names(), ["build.1.jsonl", "build.log", "mine.txt", "service.1.jsonl", "service.jsonl"]);
        log.limit(16_000_000);
        assert_eq!(names(), ["build.log", "mine.txt", "service.1.jsonl", "service.jsonl"]);
        log.clear().unwrap();
        assert_eq!((names(), log.size()), (vec!["mine.txt".into()], 0));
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
}
