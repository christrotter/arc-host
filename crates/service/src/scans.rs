//! How a keyboard has been, minute by minute, for as long as it's been used here. `telemetry.csv` has each second, but it's
//! a log, and its oldest seconds go after some days. A minute here is a line in a file for each month, about 90 KB for a
//! whole day. What the service hadn't written yet when it ended, it reads from the log when it starts.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};
use wire::signals::Telemetry;

use crate::log::{seconds_of, written_at_second};
use crate::trackball::new_folder;
use crate::worker::lock;

/// Background work may not take a keyboard under this many scans in a second.
pub const FLOOR: u16 = 1_000;
/// The most points of an answer, as a graph is hardly wider.
const POINTS: u64 = 1_000;
/// For no more time than this, in seconds, each second is a point, as long as the log has them.
const EACH: u64 = 3_600;
/// How many minutes a point can be, for days and hours that start where people expect it.
const STEPS: [u64; 12] = [1, 2, 5, 10, 15, 30, 60, 120, 180, 360, 720, 1_440];
const COLUMNS: &str = "time,seconds,scans_least,scans_middle,scans_most,seconds_under_1000,longest_us,storage_ms,pages,\
erases,host_packets\n";

/// What's taken from a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Second {
    pub scans: u16,
    pub longest_us: u16,
    pub storage_ms: f64,
    pub pages: u16,
    pub erases: u16,
    pub host_packets: u16,
}

impl From<&Telemetry> for Second {
    fn from(second: &Telemetry) -> Second {
        Second {
            scans: second.scans,
            longest_us: second.longest_us,
            storage_ms: f64::from(second.storage) / 10.0,
            pages: second.pages,
            erases: second.erases,
            host_packets: second.host_packets,
        }
    }
}

/// Some time of a keyboard, as a line or a point has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Span {
    /// when it starts, in minutes since 1970
    minute: u64,
    /// how many there are of it
    seconds: u64,
    least: u16,
    middle: u16,
    most: u16,
    under: u64,
    longest_us: u16,
    storage_ms: f64,
    pages: u64,
    erases: u64,
    host_packets: u64,
}

/// The one in the middle, of some in any order.
fn middle(mut all: Vec<u16>) -> u16 {
    all.sort_unstable();
    all.get(all.len() / 2).copied().unwrap_or_default()
}

impl Span {
    fn of_seconds(minute: u64, all: &[Second]) -> Span {
        let scans = || all.iter().map(|second| second.scans);
        Span {
            minute,
            seconds: all.len() as u64,
            least: scans().min().unwrap_or_default(),
            middle: middle(scans().collect()),
            most: scans().max().unwrap_or_default(),
            under: scans().filter(|scans| *scans < FLOOR).count() as u64,
            longest_us: all.iter().map(|second| second.longest_us).max().unwrap_or_default(),
            storage_ms: all.iter().map(|second| second.storage_ms).sum(),
            pages: all.iter().map(|second| u64::from(second.pages)).sum(),
            erases: all.iter().map(|second| u64::from(second.erases)).sum(),
            host_packets: all.iter().map(|second| u64::from(second.host_packets)).sum(),
        }
    }

    fn of_spans(minute: u64, all: &[Span]) -> Span {
        Span {
            minute,
            seconds: all.iter().map(|span| span.seconds).sum(),
            least: all.iter().map(|span| span.least).min().unwrap_or_default(),
            middle: middle(all.iter().map(|span| span.middle).collect()),
            most: all.iter().map(|span| span.most).max().unwrap_or_default(),
            under: all.iter().map(|span| span.under).sum(),
            longest_us: all.iter().map(|span| span.longest_us).max().unwrap_or_default(),
            storage_ms: all.iter().map(|span| span.storage_ms).sum(),
            pages: all.iter().map(|span| span.pages).sum(),
            erases: all.iter().map(|span| span.erases).sum(),
            host_packets: all.iter().map(|span| span.host_packets).sum(),
        }
    }

    fn line(&self) -> String {
        let Span { seconds, least, middle, most, under, longest_us, storage_ms, pages, erases, host_packets, .. } =
            self;
        let time = written_at_second(self.minute * 60);
        format!(
            "{time},{seconds},{least},{middle},{most},{under},{longest_us},{storage_ms:.1},{pages},{erases},{host_packets}\n"
        )
    }

    /// `None` for the head, and for a line that was cut off.
    fn read(line: &str) -> Option<Span> {
        let fields: Vec<_> = line.split(',').collect();
        let [time, seconds, least, middle, most, under, longest_us, storage_ms, pages, erases, host_packets] =
            fields[..]
        else {
            return None;
        };
        Some(Span {
            minute: seconds_of(time)? / 60,
            seconds: seconds.parse().ok()?,
            least: least.parse().ok()?,
            middle: middle.parse().ok()?,
            most: most.parse().ok()?,
            under: under.parse().ok()?,
            longest_us: longest_us.parse().ok()?,
            storage_ms: storage_ms.parse().ok()?,
            pages: pages.parse().ok()?,
            erases: erases.parse().ok()?,
            host_packets: host_packets.parse().ok()?,
        })
    }

    /// `at` is when it starts, in seconds since 1970.
    fn json(&self, at: u64) -> Value {
        json!({
            "at": at,
            "seconds": self.seconds,
            "least": self.least,
            "middle": self.middle,
            "most": self.most,
            "under": self.under,
            "longestUs": self.longest_us,
            "storageMs": (self.storage_ms * 10.0).round() / 10.0,
            "pages": self.pages,
            "erases": self.erases,
            "hostPackets": self.host_packets,
        })
    }
}

/// A line of `telemetry.csv`: when it was, in seconds since 1970, the board and what it said.
fn logged(line: &str) -> Option<(u64, &str, Second)> {
    let fields: Vec<_> = line.split(',').collect();
    let [time, board, _, scans, longest_us, storage_ms, _, _, pages, erases, host_packets, ..] = fields[..] else {
        return None;
    };
    // it becomes a folder's name
    if board.is_empty() || !board.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-') {
        return None;
    }
    let second = Second {
        scans: scans.parse().ok()?,
        longest_us: longest_us.parse().ok()?,
        storage_ms: storage_ms.parse().ok()?,
        pages: pages.parse().ok()?,
        erases: erases.parse().ok()?,
        host_packets: host_packets.parse().ok()?,
    };
    Some((seconds_of(time)?, board, second))
}

/// The files with a keyboard's minutes, the first month first.
fn months(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut files = entries.map(|entry| Ok(entry?.path())).collect::<io::Result<Vec<_>>>()?;
    files.retain(|path| path.extension().is_some_and(|kind| kind == "csv"));
    files.sort();
    Ok(files)
}

/// What a keyboard said between two times, from the log, whose files are given with the newest first.
fn seconds_in(logs: &[PathBuf], board: &str, from: u64, to: u64) -> io::Result<Vec<Value>> {
    let mut files = Vec::new();
    for path in logs {
        let mut lines = BufReader::new(fs::File::open(path)?).lines().map_while(Result::ok);
        // the first line is the head
        let first = lines.by_ref().take(3).find_map(|line| logged(&line).map(|(at, ..)| at));
        if first.is_some_and(|first| first < to) {
            files.push(path);
        }
        if first.is_some_and(|first| first <= from) {
            break;
        }
    }
    let mut found = Vec::new();
    for path in files.into_iter().rev() {
        let text = String::from_utf8_lossy(&fs::read(path)?).into_owned();
        let seconds = text.lines().filter_map(logged).filter(|(at, of, _)| *of == board && (from..to).contains(at));
        found.extend(seconds.map(|(at, _, second)| (at, Span::of_seconds(at / 60, &[second]).json(at))));
    }
    // the computer's clock may have been set back
    found.sort_by_key(|(at, _)| *at);
    found.dedup_by_key(|(at, _)| *at);
    Ok(found.into_iter().map(|(_, second)| second).collect())
}

fn minutes_in(file: &Path) -> io::Result<Vec<Span>> {
    Ok(fs::read_to_string(file)?.lines().filter_map(Span::read).collect())
}

/// The minute that a keyboard is in, by its board's id.
type Open = BTreeMap<String, (u64, Vec<Second>)>;

pub struct Scans {
    folder: PathBuf,
    open: Mutex<Open>,
}

impl Scans {
    pub fn new(folder: PathBuf) -> Scans {
        Scans { folder, open: Mutex::default() }
    }

    /// A keyboard said how its last second was. `at` is in seconds since 1970.
    pub fn hear(&self, board: &str, at: u64, second: Second) -> io::Result<()> {
        self.add(&mut lock(&self.open), board, at, second)
    }

    fn add(&self, open: &mut Open, board: &str, at: u64, second: Second) -> io::Result<()> {
        let minute = at / 60;
        // also those of keyboards that say nothing any more
        let over: Vec<_> = open.extract_if(.., |_, (of, _)| *of != minute).collect();
        open.entry(board.into()).or_insert_with(|| (minute, Vec::new())).1.push(second);
        for (board, (minute, seconds)) in over {
            self.write(&board, &Span::of_seconds(minute, &seconds))?;
        }
        Ok(())
    }

    fn write(&self, board: &str, span: &Span) -> io::Result<()> {
        let folder = self.folder.join(board);
        fs::create_dir_all(&folder)?;
        let line = span.line();
        // the month, as `2026-12`
        let mut file =
            OpenOptions::new().create(true).append(true).open(folder.join(&line[..7]).with_extension("csv"))?;
        let head = if file.metadata()?.len() == 0 { COLUMNS } else { "" };
        file.write_all(format!("{head}{line}").as_bytes())
    }

    /// The last minute that's written, of each keyboard.
    fn written(&self) -> io::Result<BTreeMap<String, u64>> {
        let mut all = BTreeMap::new();
        let boards = match fs::read_dir(&self.folder) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(all),
            boards => boards?,
        };
        for board in boards {
            let board = board?;
            if let (Some(file), Ok(name)) = (months(&board.path())?.pop(), board.file_name().into_string()) {
                all.extend(minutes_in(&file)?.iter().map(|span| span.minute).max().map(|minute| (name, minute)));
            }
        }
        Ok(all)
    }

    /// Reads what isn't written yet from the log, whose files are given with the newest first. The last minute stays open,
    /// as the service may have started in the middle of it.
    pub fn catch_up(&self, logs: &[PathBuf]) -> io::Result<()> {
        let mut open = lock(&self.open);
        let written = self.written()?;
        let last = written.values().max();
        let mut texts = Vec::new();
        for file in logs {
            // somebody may have broken a character
            let text = String::from_utf8_lossy(&fs::read(file)?).into_owned();
            let first = text.lines().find_map(logged).map(|(at, ..)| at / 60);
            texts.push(text);
            if first.is_some_and(|first| last.is_some_and(|last| first <= *last)) {
                break;
            }
        }
        for (at, board, second) in texts.iter().rev().flat_map(|text| text.lines()).filter_map(logged) {
            if written.get(board).is_none_or(|last| at / 60 > *last) {
                self.add(&mut open, board, at, second)?;
            }
        }
        Ok(())
    }

    /// How a keyboard was between two times, in seconds since 1970, or since the first and until now. Each point has as many
    /// minutes as it takes for there not to be too many, or it's a second if the log has those. Where the keyboard wasn't
    /// there, there's no point.
    pub fn json(&self, board: &str, from: Option<u64>, to: Option<u64>, logs: &[PathBuf]) -> io::Result<Value> {
        let wanted = from.zip(to);
        let open = lock(&self.open);
        // only what's in the folder, whatever the name is
        let files = if board.contains(['/', '\\', '.']) { Vec::new() } else { months(&self.folder.join(board))? };
        let now = open.get(board).map(|(minute, seconds)| Span::of_seconds(*minute, seconds));
        let first = match files.first() {
            Some(file) => minutes_in(file)?.first().copied(),
            None => now,
        };
        let from = from.map(|from| from / 60).or(first.map(|span| span.minute)).unwrap_or_default();
        let month = written_at_second(from * 60)[..7].to_owned();
        let mut minutes = Vec::new();
        for file in files.iter().filter(|file| file.file_stem().is_some_and(|name| *name >= *month)) {
            minutes.extend(minutes_in(file)?);
        }
        drop(open);
        minutes.extend(now);
        minutes.retain(|span| span.minute >= from && to.is_none_or(|to| span.minute * 60 < to));
        // the computer's clock may have been set back
        minutes.sort_by_key(|span| span.minute);
        if let Some((from, to)) = wanted.filter(|(from, to)| to.saturating_sub(*from) <= EACH) {
            let seconds = seconds_in(logs, board, from, to)?;
            let kept: u64 = minutes.iter().map(|span| span.seconds).sum();
            // the first minute is there from its start, and `from` may be anywhere in it
            if seconds.len() as u64 + 60 >= kept && !seconds.is_empty() {
                let first = first.map(|span| span.minute * 60);
                return Ok(json!({"floor": FLOOR, "first": first, "every": 1, "points": seconds}));
            }
        }
        let long = minutes.last().map_or(0, |last| last.minute - from + 1);
        let step = STEPS.into_iter().find(|step| long.div_ceil(*step) < POINTS);
        let step = step.unwrap_or_else(|| long.div_ceil(POINTS - 1).next_multiple_of(1_440));
        let points = minutes.chunk_by(|one, next| one.minute / step == next.minute / step);
        let points = points.map(|all| {
            let minute = all[0].minute / step * step;
            Span::of_spans(minute, all).json(minute * 60)
        });
        let points: Vec<_> = points.collect();
        Ok(json!({
            "floor": FLOOR,
            "first": first.map(|span| span.minute * 60),
            "every": step * 60,
            "points": points,
        }))
    }

    /// Copies all minutes of a keyboard to a new folder in this one, and gives that.
    pub fn export(&self, board: &str, to: &Path, today: &str) -> io::Result<PathBuf> {
        let _held = lock(&self.open);
        let files = if board.contains(['/', '\\', '.']) { Vec::new() } else { months(&self.folder.join(board))? };
        let folder = new_folder(to, &format!("Scan history {today}"))?;
        for file in files {
            fs::copy(&file, folder.join(file.file_name().expect("each is a file")))?;
        }
        Ok(folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-27T14:03:00Z
    const AT: u64 = 1_798_380_180;

    struct Try {
        folder: PathBuf,
        scans: Scans,
    }

    impl Try {
        fn new(name: &str) -> Try {
            let folder = std::env::temp_dir().join(format!("arc-host-scans-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Try { scans: Scans::new(folder.join("scans")), folder }
        }

        fn hear(&self, board: &str, at: u64, scans: u16) {
            self.scans.hear(board, at, Second { scans, storage_ms: 0.5, ..Second::default() }).unwrap();
        }

        fn file(&self, name: &str) -> String {
            fs::read_to_string(self.folder.join("scans").join(name)).unwrap_or_default()
        }

        /// A log with a keyboard's seconds from here on.
        fn log(&self, name: &str, from: u64, scans: &[u16]) -> PathBuf {
            let line = |(i, scans): (u64, &u16)| {
                format!("{},ONE,7,{scans},900,0.5,1.0,0.0,1,0,4,0,1,0,0.0,0.0,\n", written_at_second(from + i))
            };
            let path = self.folder.join(name);
            let lines: String = (0..).zip(scans).map(line).collect();
            fs::write(&path, format!("time,device,second,scans\n{lines}")).unwrap();
            path
        }
    }

    impl Drop for Try {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn a_minute_is_a_line_once_its_over() {
        let one = Try::new("line");
        for (i, scans) in (0..).zip([3_000, 900, 3_100, 3_200]) {
            one.hear("ONE", AT + i, scans);
        }
        assert_eq!(one.file("ONE/2026-12.csv"), "");
        assert_eq!(
            one.scans.json("ONE", None, None, &[]).unwrap()["points"][0]["least"],
            900,
            "it's in an answer already"
        );
        // another keyboard's second ends it too
        one.hear("TWO", AT + 60, 2_000);
        let line = "2026-12-27T14:03:00.000Z,4,900,3100,3200,1,0,2.0,0,0,0\n";
        assert_eq!(one.file("ONE/2026-12.csv"), format!("{COLUMNS}{line}"));
        assert_eq!(Span::read(line.trim_end()).unwrap().line(), line);
        // 2027-01-01
        one.hear("ONE", AT + 5 * 86_400, 3_000);
        one.hear("ONE", AT + 5 * 86_400 + 60, 3_000);
        assert_eq!(one.file("ONE/2027-01.csv").lines().count(), 2);
    }

    #[test]
    fn what_isnt_written_comes_from_the_log_once() {
        let one = Try::new("log");
        let older = one.log("telemetry.1.csv", AT, &[3_000; 90]);
        let newer = one.log("telemetry.csv", AT + 90, &[2_000; 60]);
        let logs = [newer, older];
        one.scans.catch_up(&logs).unwrap();
        let points = |scans: &Scans| scans.json("ONE", None, None, &[]).unwrap()["points"].clone();
        let all = points(&one.scans);
        let counted: Vec<_> = all.as_array().unwrap().iter().map(|point| point["seconds"].as_u64().unwrap()).collect();
        assert_eq!(counted, [60, 60, 30]);
        assert_eq!((&all[1]["least"], &all[1]["most"], &all[1]["pages"]), (&json!(2_000), &json!(3_000), &json!(60)));
        // the service starts again in the third minute, which goes on
        let again = Scans::new(one.folder.join("scans"));
        again.catch_up(&logs).unwrap();
        assert_eq!(points(&again), all);
        again.hear("ONE", AT + 150, Second::default()).unwrap();
        again.hear("ONE", AT + 180, Second::default()).unwrap();
        assert_eq!(one.file("ONE/2026-12.csv").lines().count(), 4);
        assert_eq!(points(&again)[2]["seconds"], 31);
        // up to an hour is by the second, while the log has it
        let part = |logs: &[PathBuf]| again.json("ONE", Some(AT + 80), Some(AT + 100), logs).unwrap();
        let seconds = part(&logs);
        assert_eq!((&seconds["every"], seconds["points"].as_array().unwrap().len()), (&json!(1), 20));
        assert_eq!((&seconds["points"][9]["middle"], &seconds["points"][10]["at"]), (&json!(3_000), &json!(AT + 90)));
        assert_eq!(part(&[])["every"], 60);
        let copy = again.export("ONE", &one.folder, "2026-12-27").unwrap();
        assert!(copy.ends_with("Scan history 2026-12-27") && copy.join("2026-12.csv").is_file());
        // a log that somebody has cleared, or broken
        fs::write(&logs[0], b"time\n2026-12-27T14:09:00.000Z,../ONE,1,3000,0,0,0,0,0,0,0\n\xff,").unwrap();
        Scans::new(one.folder.join("scans")).catch_up(&logs[..1]).unwrap();
        assert!(!one.folder.join("ONE").exists());
    }

    #[test]
    fn a_long_time_has_no_more_points_and_loses_no_low() {
        let one = Try::new("long");
        for minute in 0..3_000 {
            // a gap of a day, and one bad second
            let at = AT + minute * 60 + if minute < 1_500 { 0 } else { 86_400 };
            one.hear("ONE", at, if minute == 700 { 640 } else { 3_000 });
        }
        let answer = one.scans.json("ONE", None, None, &[]).unwrap();
        let points = answer["points"].as_array().unwrap();
        assert_eq!((&answer["first"], &answer["every"]), (&json!(AT), &json!(300)));
        assert!(points.len() > 595 && points.len() < 605, "{}", points.len());
        assert_eq!(points.iter().filter(|point| point["least"] == 640 && point["under"] == 1).count(), 1);
        assert!(points.iter().all(|point| point["middle"] == 3_000));
        let hour = one.scans.json("ONE", Some(AT + 3_600), Some(AT + 7_200), &[]).unwrap();
        assert_eq!((&hour["every"], hour["points"].as_array().unwrap().len()), (&json!(60), 60));
        assert_eq!(one.scans.json("../scans/ONE", None, None, &[]).unwrap()["points"], json!([]));
        assert_eq!(one.scans.json("NONE", None, None, &[]).unwrap()["first"], Value::Null);
    }
}
