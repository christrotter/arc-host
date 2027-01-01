//! How the trackballs move, kept on this computer, so that a bearing that needs cleaning can be seen in it. Each keyboard
//! has a folder with its recordings, a file for each day; `days.jsonl`, with what came of each day; and `marks.jsonl`,
//! with the cleanings. `docs/trackball-care.md` has why, and what the lines mean.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use engine::write_whole;
use model::Recorded;
use serde_json::{Map, Value, json};
use wire::signals::{Motion, Moved, READING_MS, READINGS, Roll, Time};

use crate::log::written_at;
use crate::motion::{self, Motions};
use crate::wear;
use crate::worker::lock;

/// How much of a keyboard's recordings is kept.
const LIMIT: u64 = 500_000_000;
/// A line's most readings, so that little is lost if the service ends.
const LONGEST: usize = 3_000;
/// A ball that hasn't said anything for this long is still, though the packet that says so was lost.
const STILL: Duration = Duration::from_secs(1);
/// Between two times that the days are written.
const KEEP: Duration = Duration::from_secs(60);
/// A clock that's so much behind is another one: the keyboard has started again.
const BEHIND_MS: i32 = -1_000;
const MM: f64 = 25.4;

const RECORDINGS: &str = "recordings";
const DAYS: &str = "days.jsonl";
const MARKS: &str = "marks.jsonl";
/// The version that the keyboard had on a day.
const FIRMWARE: &str = "firmware";
/// What a day says about the bearings.
const MEASURES: &str = "measures";

/// The balls by what they're called in the files, the one for the pointer first.
const BALLS: [(&str, &str); 2] = [("right", "Right trackball"), ("left", "Left trackball")];

/// The day's name, as `2026-12-27`.
pub fn date(Time { year, month, day, .. }: Time) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// A date's number, counted from some day long ago, in years that start in March. `None` if there's no such date.
fn day_number(date: &str) -> Option<i64> {
    let is_written_right = date.len() == 10
        && date
            .bytes()
            .enumerate()
            .all(|(i, byte)| if i == 4 || i == 7 { byte == b'-' } else { byte.is_ascii_digit() });
    if !is_written_right {
        return None;
    }
    let part = |from: usize, to: usize| date[from..to].parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [31, 28 + i64::from(is_leap), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=*days.get(usize::try_from(month - 1).ok()?)?).contains(&day) {
        return None;
    }
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    Some(365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day)
}

/// How many seconds the computer's clock is ahead of UTC.
pub fn ahead(time: Time) -> i64 {
    // from that day long ago to 1970
    const TO_1970: i64 = 719_469;
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let Some(day) = day_number(&date(time)) else { return 0 };
    let here =
        (day - TO_1970) * 86_400 + i64::from(time.hour) * 3600 + i64::from(time.minute) * 60 + i64::from(time.second);
    // it's whole quarters of an hour everywhere
    ((here - now) as f64 / 900.0).round() as i64 * 900
}

/// How many days it's been.
fn days_since(date: &str, today: &str) -> Option<i64> {
    Some(day_number(today)? - day_number(date)?)
}

/// Makes a folder with this name in another one, or with a number after it: one from before isn't touched.
pub fn new_folder(to: &Path, name: &str) -> io::Result<PathBuf> {
    let names = (1..).map(|n| if n == 1 { name.into() } else { format!("{name} {n}") });
    let folder = names.map(|name| to.join(name)).find(|folder| !folder.exists()).expect("there's no end of them");
    fs::create_dir(&folder)?;
    Ok(folder)
}

/// Rounded: the rest is noise.
fn tenths(number: f64) -> f64 {
    (number * 10.0).round() / 10.0
}

/// What a ball did in a day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rolled {
    mm: f64,
    /// how long it moved
    ms: f64,
    stretches: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Day {
    date: String,
    /// as in [`BALLS`]
    balls: [Rolled; 2],
    clicks: u64,
    /// packets that never came
    lost: u64,
    /// what a later version keeps here too
    more: Map<String, Value>,
}

impl Day {
    fn read(line: &str) -> Option<Day> {
        let Value::Object(mut all) = serde_json::from_str(line).ok()? else { return None };
        let date = all.remove("date")?.as_str().filter(|date| day_number(date).is_some())?.to_string();
        let balls = BALLS.map(|(name, _)| {
            let ball = all.remove(name).unwrap_or_default();
            Rolled {
                mm: ball["mm"].as_f64().unwrap_or_default(),
                ms: ball["ms"].as_f64().unwrap_or_default(),
                stretches: ball["stretches"].as_u64().unwrap_or_default(),
            }
        });
        let mut number = |name: &str| all.remove(name).and_then(|value| value.as_u64()).unwrap_or_default();
        Some(Day { date, balls, clicks: number("clicks"), lost: number("lost"), more: all })
    }

    fn json(&self) -> Value {
        let mut out = self.more.clone();
        out.insert("date".into(), json!(self.date));
        for ((name, _), Rolled { mm, ms, stretches }) in BALLS.iter().zip(self.balls) {
            out.insert((*name).into(), json!({"mm": tenths(mm), "ms": ms.round() as u64, "stretches": stretches}));
        }
        out.insert("clicks".into(), json!(self.clicks));
        out.insert("lost".into(), json!(self.lost));
        out.into()
    }

    fn add_stretch(&mut self, ball: usize, cpi: u16, every: f64, xy: &[[i16; 2]]) {
        let to = &mut self.balls[ball];
        to.stretches += 1;
        to.ms += xy.len() as f64 * every;
        // over a few readings at a time: a single one is so coarse that a slow ball would seem to go zigzag
        for some in xy.chunks(READINGS) {
            let along = |axis: usize| some.iter().map(|reading| f64::from(reading[axis])).sum::<f64>();
            to.mm += along(0).hypot(along(1)) / f64::from(cpi) * MM;
        }
    }

    /// The same from its recording.
    fn of(date: &str, recording: &str) -> (Day, Motions) {
        let mut day = Day { date: date.into(), ..Day::default() };
        let mut motions = Motions::default();
        let mut down = 0;
        // the last line can be half a one
        for line in recording.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
            day.lost += line["lost"].as_u64().unwrap_or_default();
            if let Some(buttons) = line["buttons"].as_u64() {
                day.clicks += newly_down(down, buttons as u8);
                down = buttons as u8;
                motions.press(line["at"].as_u64().unwrap_or_default() as u32, down);
            }
            let ball = BALLS.iter().position(|(name, _)| line["ball"] == *name);
            let xy = serde_json::from_value::<Vec<[i16; 2]>>(line["xy"].clone());
            let cpi = line["cpi"].as_u64().and_then(|cpi| u16::try_from(cpi).ok()).filter(|cpi| *cpi > 0);
            if let (Some(ball), Ok(xy), Some(cpi)) = (ball, xy, cpi) {
                let every = line["every"].as_f64().filter(|every| *every > 0.0).unwrap_or(READING_MS.into());
                day.add_stretch(ball, cpi, every, &xy);
                let at = line["at"].as_u64().unwrap_or_default() as u32;
                let has_cable = line["cable"] == true;
                motions.roll(motion::Stretch { ball, at, cpi, has_cable, every, xy: &xy });
            }
        }
        (day, motions)
    }

    fn mm(&self) -> f64 {
        self.balls.iter().map(|ball| ball.mm).sum()
    }
}

fn newly_down(before: u8, now: u8) -> u64 {
    (now & !before).count_ones().into()
}

/// A ball that's moving.
struct Stretch {
    /// by this computer's clock, and by the keyboard's
    began: SystemTime,
    at: u32,
    cpi: u16,
    has_cable: bool,
    xy: Vec<[i16; 2]>,
    /// the last packet's time, and how many readings there were before it
    last: (u32, usize),
    heard: Instant,
    lost: u64,
}

impl Stretch {
    fn goes_on(&self, time: u32, roll: &Roll) -> bool {
        let expected = self.last.0.wrapping_add((self.xy.len() - self.last.1) as u32 * READING_MS);
        // the keyboard is a little late with each, but not by a whole reading
        let late = time.wrapping_sub(expected) as i32;
        roll.cpi == self.cpi
            && roll.has_cable == self.has_cable
            && (-2..READING_MS as i32).contains(&late)
            && self.xy.len() < LONGEST
    }

    /// How many ms there really were from one reading to the next.
    fn every(&self) -> f64 {
        let (time, readings) = self.last;
        let ms = f64::from(time.wrapping_sub(self.at));
        if readings == 0 { READING_MS.into() } else { (ms / readings as f64 * 100.0).round() / 100.0 }
    }

    /// Without the still end that tells that it's over.
    fn moved(&self) -> &[[i16; 2]] {
        let end = self.xy.iter().rposition(|reading| *reading != [0; 2]).map_or(0, |last| last + 1);
        &self.xy[..end]
    }
}

/// What's kept of one keyboard.
struct Board {
    folder: PathBuf,
    /// oldest first
    days: Vec<Day>,
    /// lines of the days that this version can't read. They stay
    unread: Vec<String>,
    marks: Vec<Value>,
    /// its recordings' sizes, by their dates
    sizes: BTreeMap<String, u64>,
    /// as in [`BALLS`]
    open: [Option<Stretch>; 2],
    /// the last packet's number and time
    last: Option<(u8, u32)>,
    /// packets that are missing since the last line
    lost: u64,
    buttons: u8,
    /// when the days were written last, if they've changed since
    unwritten: Option<Instant>,
    has_news: bool,
    /// the last day's motion, and its date
    motions: (String, Motions),
    /// days whose recording can't be worked out again
    given_up: BTreeSet<String>,
}

fn read_lines(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(format!("couldn't read {}: {why}", path.display())),
        read => Ok(read.unwrap_or_default()),
    }
}

fn write_lines(path: &Path, lines: impl Iterator<Item = String>) -> Result<(), String> {
    let text: String = lines.map(|line| line + "\n").collect();
    write_whole(path, text.as_bytes()).map_err(|why| format!("couldn't write {}: {why}", path.display()))
}

impl Board {
    fn open(folder: PathBuf) -> Result<Board, String> {
        let (mut days, mut unread) = (Vec::new(), Vec::new());
        for line in read_lines(&folder.join(DAYS))?.lines().filter(|line| !line.trim().is_empty()) {
            match Day::read(line) {
                Some(day) => days.push(day),
                None => unread.push(line.into()),
            }
        }
        let marks = read_lines(&folder.join(MARKS))?;
        let marks = marks.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
        let mut sizes = BTreeMap::new();
        for entry in fs::read_dir(folder.join(RECORDINGS)).into_iter().flatten().flatten() {
            let name = entry.file_name().into_string().unwrap_or_default();
            if let Some(date) = name.strip_suffix(".jsonl").filter(|date| day_number(date).is_some()) {
                sizes.insert(date.to_string(), entry.metadata().map_or(0, |meta| meta.len()));
            }
        }
        let mut board = Board {
            folder,
            days,
            unread,
            marks,
            sizes,
            open: [None, None],
            last: None,
            lost: 0,
            buttons: 0,
            unwritten: None,
            has_news: false,
            motions: Default::default(),
            given_up: BTreeSet::new(),
        };
        // the service can have ended before it wrote what came of the last day
        let last = board.sizes.keys().next_back().cloned();
        let missing = |date: &&String| !board.days.iter().any(|day| day.date == **date) || last.as_ref() == Some(*date);
        for date in board.sizes.keys().filter(missing).cloned().collect::<Vec<_>>() {
            // the days that are known are still right if one can't be read
            let text = fs::read(board.recording(&date)).unwrap_or_default();
            let (again, motions) = Day::of(&date, &String::from_utf8_lossy(&text));
            let day = board.day(&date);
            // there's less in it if the recordings were deleted that day
            if again.mm() > day.mm() || again.clicks > day.clicks {
                let more = std::mem::take(&mut day.more);
                *day = Day { more, ..again };
            }
            board.motions = (date, motions);
            board.work_out();
        }
        board.days.sort_by(|a, b| a.date.cmp(&b.date));
        Ok(board)
    }

    /// Works out what the last day says so far.
    fn work_out(&mut self) {
        let found = self.motions.1.json(BALLS.map(|(name, _)| name));
        if !self.motions.0.is_empty() {
            self.found(&self.motions.0.clone(), found);
        }
    }

    fn found(&mut self, date: &str, found: Value) {
        let has = self.day(date).more.entry(MEASURES).or_insert(Value::Null);
        // there's less in it if the recordings were deleted that day
        if has["formulas"] != found["formulas"] || motion::moved_ms(has) <= motion::moved_ms(&found) {
            *has = found;
        }
    }

    /// The day's motion so far.
    fn motions(&mut self, today: &str) -> &mut Motions {
        if self.motions.0 != today {
            self.work_out();
            self.motions = (today.into(), Motions::default());
        }
        &mut self.motions.1
    }

    /// Works out one of the days again that another version did, or none, if it still has its recording.
    fn catch_up(&mut self) {
        let is_old = |day: &&Day| {
            day.date != self.motions.0
                && day.more.get(MEASURES).is_none_or(|has| has["formulas"] != motion::FORMULAS)
                && self.sizes.contains_key(&day.date)
                && !self.given_up.contains(&day.date)
        };
        // the last ones are looked at first
        let Some(date) = self.days.iter().rev().find(is_old).map(|day| day.date.clone()) else { return };
        match fs::read(self.recording(&date)) {
            Ok(text) => {
                let (_, motions) = Day::of(&date, &String::from_utf8_lossy(&text));
                self.found(&date, motions.json(BALLS.map(|(name, _)| name)));
                self.unwritten.get_or_insert_with(Instant::now);
                self.has_news = true;
            }
            Err(_) => _ = self.given_up.insert(date),
        }
    }

    fn recording(&self, date: &str) -> PathBuf {
        self.folder.join(RECORDINGS).join(format!("{date}.jsonl"))
    }

    fn day(&mut self, date: &str) -> &mut Day {
        let at = self.days.iter().position(|day| day.date == date).unwrap_or_else(|| {
            self.days.push(Day { date: date.into(), ..Day::default() });
            self.days.len() - 1
        });
        &mut self.days[at]
    }

    fn add_line(&mut self, today: &str, line: &str) -> Result<(), String> {
        self.unwritten.get_or_insert_with(Instant::now);
        let path = self.recording(today);
        let add = || {
            path.parent().map_or(Ok(()), fs::create_dir_all)?;
            OpenOptions::new().create(true).append(true).open(&path)?.write_all(format!("{line}\n").as_bytes())
        };
        add().map_err(|why| format!("couldn't write {}: {why}", path.display()))?;
        self.has_news = true;
        *self.sizes.entry(today.into()).or_default() += line.len() as u64 + 1;
        Ok(())
    }

    /// Writes down what a ball did, now that it's over.
    fn close(&mut self, ball: usize, today: &str) -> Result<(), String> {
        let Some(stretch) = self.open[ball].take() else { return Ok(()) };
        let (xy, every) = (stretch.moved(), stretch.every());
        if xy.is_empty() {
            self.lost += stretch.lost;
            return Ok(());
        }
        let Stretch { began, at, cpi, has_cable, lost, .. } = stretch;
        let day = self.day(today);
        day.add_stretch(ball, cpi, every, xy);
        day.lost += lost;
        self.motions(today).roll(motion::Stretch { ball, at, cpi, has_cable, every, xy });
        let line = format!(
            r#"{{"time":"{}","at":{at},"ball":"{}","cable":{has_cable},"cpi":{cpi},"every":{every},"xy":{},"lost":{lost}}}"#,
            written_at(began),
            BALLS[ball].0,
            json!(xy),
        );
        self.add_line(today, &line)
    }

    fn hear(
        &mut self,
        Motion { number, time, what }: Motion,
        today: &str,
        recorded: Recorded,
        firmware: impl FnOnce() -> Option<String>,
    ) -> Result<(), String> {
        let mut results = vec![];
        let has_started = self.last.is_none_or(|(_, at)| (time.wrapping_sub(at) as i32) < BEHIND_MS);
        if (has_started || !self.day(today).more.contains_key(FIRMWARE))
            && let Some(version) = firmware()
        {
            // another one could change how the balls seem to move. It isn't in the recording, so it's written at once
            self.day(today).more.insert(FIRMWARE.into(), json!(version));
            results.push(self.write_days());
        }
        if let Some((before, _)) = self.last {
            let missing = number.wrapping_sub(before).wrapping_sub(1);
            if has_started || missing > 0 {
                results.extend([self.close(0, today), self.close(1, today)]);
            }
            if has_started {
                self.buttons = 0;
            } else {
                self.lost += u64::from(missing);
            }
        }
        self.last = Some((number, time));
        match what {
            // it says how both move if either is recorded
            Moved::Ball(Roll { is_left, .. }) if !(if is_left { recorded.left } else { recorded.right }) => {
                results.push(self.close(usize::from(is_left), today));
            }
            Moved::Ball(roll) => {
                let ball = usize::from(roll.is_left);
                if !self.open[ball].as_ref().is_some_and(|open| open.goes_on(time, &roll)) {
                    results.push(self.close(ball, today));
                }
                let lasts = Duration::from_millis(u64::from(READING_MS) * u64::from(roll.count));
                let lost = std::mem::take(&mut self.lost);
                let open = self.open[ball].get_or_insert_with(|| Stretch {
                    // it has just ended
                    began: SystemTime::now() - lasts,
                    at: time,
                    cpi: roll.cpi,
                    has_cable: roll.has_cable,
                    xy: Vec::new(),
                    last: (time, 0),
                    heard: Instant::now(),
                    lost: 0,
                });
                open.lost += lost;
                (open.last, open.heard) = ((time, open.xy.len()), Instant::now());
                open.xy.extend(roll.readings());
                if roll.is_last {
                    results.push(self.close(ball, today));
                }
            }
            Moved::Buttons(down) => {
                let clicks = newly_down(self.buttons, down);
                self.buttons = down;
                self.motions(today).press(time, down);
                let lost = std::mem::take(&mut self.lost);
                let day = self.day(today);
                day.clicks += clicks;
                day.lost += lost;
                let line = format!(
                    r#"{{"time":"{}","at":{time},"buttons":{down},"lost":{lost}}}"#,
                    written_at(SystemTime::now())
                );
                results.push(self.add_line(today, &line));
            }
        }
        results.into_iter().collect()
    }

    fn write_days(&mut self) -> Result<(), String> {
        self.work_out();
        let days = self.days.iter().map(|day| day.json().to_string());
        write_lines(&self.folder.join(DAYS), self.unread.iter().cloned().chain(days))?;
        self.unwritten = None;
        Ok(())
    }

    /// Lets the oldest days' recordings go once there's too much. Today's stays.
    fn limit(&mut self, limit: u64, today: &str) -> Result<(), String> {
        while self.sizes.values().sum::<u64>() > limit {
            let Some(oldest) = self.sizes.keys().next().filter(|date| *date != today).cloned() else { break };
            self.delete(&oldest)?;
        }
        Ok(())
    }

    fn delete(&mut self, date: &str) -> Result<(), String> {
        let path = self.recording(date);
        match fs::remove_file(&path) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => {
                Err(format!("couldn't delete {}: {why}", path.display()))
            }
            _ => {
                self.sizes.remove(date);
                self.has_news = true;
                Ok(())
            }
        }
    }

    /// The last of these marks for a ball.
    fn last_mark(&self, what: &str, ball: &str) -> Option<&Value> {
        let all = self.marks.iter().filter(|mark| mark["what"] == what && mark["ball"] == ball);
        all.max_by_key(|mark| mark["date"].as_str())
    }

    /// How a ball is since it was cleaned. Without a reminder it's never due.
    fn ball(&self, ball: usize, today: &str, reminder: Option<u32>) -> Value {
        let (name, title) = BALLS[ball];
        let cleaned = self.last_mark("cleaned", name);
        let on = cleaned.and_then(|mark| mark["date"].as_str());
        // on the day itself it's known only if the cleaning was entered that day
        let before = cleaned.and_then(|mark| mark["mm"].as_f64());
        let counts = |day: &&Day| match on {
            Some(on) if before.is_some() => day.date.as_str() >= on,
            Some(on) => day.date.as_str() > on,
            None => true,
        };
        let mm: f64 = self.days.iter().filter(counts).map(|day| day.balls[ball].mm).sum();
        let days = on.and_then(|on| days_since(on, today));
        let due_in = days.zip(reminder).map(|(days, reminder)| i64::from(reminder) - days);
        json!({
            "ball": name,
            "title": title,
            "cleaned": on,
            "days": days,
            "mm": tenths((mm - before.unwrap_or_default()).max(0.0)),
            "dueInDays": due_in,
        })
    }

    /// How much worse each ball rolls than when it was clean.
    fn wear(&mut self) -> Value {
        self.work_out();
        let mut days: Vec<_> = self.days.iter().filter_map(|day| Some((day_number(&day.date)?, day))).collect();
        days.sort_by_key(|(number, _)| *number);
        let balls = BALLS.iter().enumerate().map(|(at, (name, title))| {
            let of_ball = |(number, day): &(i64, &'_ Day)| (*number, day.balls[at].mm);
            let found = |day: &'_ Day| day.more.get(MEASURES).map_or(Value::Null, |all| all[*name].clone());
            let found: Vec<_> = days.iter().map(|(_, day)| found(day)).collect();
            let all: Vec<_> = days
                .iter()
                .zip(&found)
                .map(|(one, found)| {
                    let (number, mm) = of_ball(one);
                    let firmware = one.1.more.get(FIRMWARE).and_then(Value::as_str);
                    wear::Day { date: &one.1.date, number, mm, found, firmware }
                })
                .collect();
            let marks = |what: &'static str| {
                self.marks.iter().filter(move |mark| mark["what"] == what && mark["ball"] == *name)
            };
            let mut cleanings: Vec<_> = marks("cleaned")
                .filter_map(|mark| {
                    Some(wear::Cleaning { number: day_number(mark["date"].as_str()?)?, mm: mark["mm"].as_f64() })
                })
                .collect();
            cleanings.sort_by_key(|cleaning| cleaning.number);
            let dates = |what| marks(what).map(|mark| mark["date"].clone()).collect::<Vec<_>>();
            let mut out = wear::json(&all, &cleanings);
            out["ball"] = json!(name);
            out["title"] = json!(title);
            out["cleaned"] = json!(dates("cleaned"));
            out
        });
        json!({"balls": balls.collect::<Vec<_>>()})
    }

    fn json(&self, today: &str, reminder: Option<u32>) -> Value {
        // the measures are a lot, and `wear` has what's made of them
        let day = |day: &Day| {
            let mut out = day.json();
            out.as_object_mut().expect("it's made as one").remove(MEASURES);
            out
        };
        json!({
            "today": today,
            "balls": [self.ball(0, today, reminder), self.ball(1, today, reminder)],
            "days": self.days.iter().map(day).collect::<Vec<_>>(),
            // before 0.4 that a ball needed cleaning could be entered too. It stays in the file
            "marks": self.marks.iter().filter(|mark| mark["what"] == "cleaned").collect::<Vec<_>>(),
            "recordings": {
                "bytes": self.sizes.values().sum::<u64>(),
                "days": self.sizes.len(),
                "from": self.sizes.keys().next(),
                "to": self.sizes.keys().next_back(),
            },
            "reminder": reminder,
        })
    }
}

pub struct Trackballs {
    folder: PathBuf,
    limit: u64,
    faster: u32,
    boards: Mutex<BTreeMap<String, Board>>,
}

impl Trackballs {
    pub fn new(folder: PathBuf, faster: u32) -> Trackballs {
        Trackballs { folder, limit: LIMIT, faster, boards: Mutex::default() }
    }

    fn with<T>(&self, id: &str, run: impl FnOnce(&mut Board) -> Result<T, String>) -> Result<T, String> {
        let mut boards = lock(&self.boards);
        if !boards.contains_key(id) {
            // it's the name of a folder
            if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte)) {
                return Err("there's no such board".into());
            }
            boards.insert(id.into(), Board::open(self.folder.join(id))?);
        }
        run(boards.get_mut(id).expect("it's just been put there"))
    }

    /// What a keyboard said. An error is one of writing it down, and it goes on after that.
    pub fn hear(
        &self,
        id: &str,
        motion: Motion,
        today: &str,
        recorded: Recorded,
        firmware: impl FnOnce() -> Option<String>,
    ) -> Result<(), String> {
        self.with(id, |board| board.hear(motion, today, recorded, firmware))
    }

    /// Now and then: closes what's over, and writes the days. The keyboards that have something new.
    pub fn look(&self, today: &str) -> (Vec<String>, Result<(), String>) {
        let mut result = Ok(());
        let mut news = Vec::new();
        for (id, board) in &mut *lock(&self.boards) {
            for ball in 0..board.open.len() {
                if board.open[ball].as_ref().is_some_and(|open| open.heard.elapsed() > STILL / self.faster) {
                    result = result.and(board.close(ball, today));
                }
            }
            board.catch_up();
            if board.unwritten.is_some_and(|since| since.elapsed() > KEEP / self.faster) {
                result = result.and(board.write_days()).and(board.limit(self.limit, today));
            }
            if std::mem::take(&mut board.has_news) {
                news.push(id.clone());
            }
        }
        (news, result)
    }

    /// Writes down all that isn't yet.
    pub fn finish(&self, today: &str) -> Result<(), String> {
        let mut result = Ok(());
        for board in lock(&self.boards).values_mut() {
            result = result.and(board.close(0, today)).and(board.close(1, today));
            if board.unwritten.is_some() {
                result = result.and(board.write_days());
            }
        }
        result
    }

    pub fn json(&self, id: &str, today: &str, reminder: Option<u32>) -> Result<Value, String> {
        self.with(id, |board| Ok(board.json(today, reminder)))
    }

    pub fn wear(&self, id: &str) -> Result<Value, String> {
        self.with(id, |board| Ok(board.wear()))
    }

    /// Copies a keyboard's history to a new folder in this one, and gives that. The recordings are the most of it.
    pub fn export(&self, id: &str, to: &Path, today: &str, has_recordings: bool) -> Result<PathBuf, String> {
        let mut files = self.with(id, |board| {
            board.close(0, today)?;
            board.close(1, today)?;
            board.write_days()?;
            let mut files = vec![board.folder.join(DAYS), board.folder.join(MARKS)];
            if has_recordings {
                files.extend(board.sizes.keys().map(|date| board.recording(date)));
            }
            Ok(files)
        })?;
        // there may be none yet, and it can't be known of the others without the board
        files.retain(|file| file.is_file());
        let why = |why: io::Error| format!("couldn't write to {}: {why}", to.display());
        let folder = new_folder(to, &format!("Trackball history {today}")).map_err(why)?;
        if has_recordings {
            fs::create_dir(folder.join(RECORDINGS)).map_err(why)?;
        }
        for file in files {
            let name = file.file_name().expect("each is a file");
            let is_recording = file.parent().is_some_and(|parent| parent.ends_with(RECORDINGS));
            let to = if is_recording { folder.join(RECORDINGS) } else { folder.clone() };
            fs::copy(&file, to.join(name)).map_err(why)?;
        }
        Ok(folder)
    }

    /// The balls that should be cleaned by now, by what they're called.
    pub fn due(&self, id: &str, today: &str, reminder: Option<u32>) -> Vec<&'static str> {
        let due = |board: &mut Board| {
            let is_due =
                |ball: &usize| board.ball(*ball, today, reminder)["dueInDays"].as_i64().is_some_and(|days| days <= 0);
            Ok((0..BALLS.len()).filter(is_due).map(|ball| BALLS[ball].1).collect())
        };
        self.with(id, due).unwrap_or_default()
    }

    /// That balls were cleaned on a day.
    pub fn mark(&self, id: &str, what: &str, balls: &[&str], date: &str, today: &str) -> Result<(), String> {
        if what != "cleaned" {
            return Err(format!("a trackball can't be {what}"));
        }
        if balls.is_empty() || !balls.iter().all(|ball| BALLS.iter().any(|(name, _)| name == ball)) {
            return Err("it doesn't say which ball: right or left".into());
        }
        match days_since(date, today) {
            None => return Err(format!("{date} isn't a date, as in 2026-12-27")),
            Some(days) if days < 0 => return Err("that day hasn't come yet".into()),
            Some(_) => {}
        }
        self.with(id, |board| {
            // what's rolled until now was before it
            board.close(0, today)?;
            board.close(1, today)?;
            let mut marks = board.marks.clone();
            for (at, (name, _)) in BALLS.iter().enumerate().filter(|(_, (name, _))| balls.contains(name)) {
                let mut mark = json!({"date": date, "what": what, "ball": name});
                if date == today {
                    let mm = board.days.iter().find(|day| day.date == today).map_or(0.0, |day| day.balls[at].mm);
                    mark["mm"] = json!(tenths(mm));
                }
                // another one on the same day takes the first one's place
                marks.retain(|other| ["date", "what", "ball"].iter().any(|field| other[*field] != mark[*field]));
                marks.push(mark);
            }
            board.set_marks(marks)
        })
    }

    /// Takes back one that was a mistake.
    pub fn unmark(&self, id: &str, mark: &Value) -> Result<(), String> {
        self.with(id, |board| {
            let left: Vec<_> = board.marks.iter().filter(|other| *other != mark).cloned().collect();
            if left.len() == board.marks.len() {
                return Err("it isn't there any more".into());
            }
            board.set_marks(left)
        })
    }

    /// Deletes the recordings. What came of each day stays, and so do the marks.
    pub fn delete_recordings(&self, id: &str, today: &str) -> Result<(), String> {
        self.with(id, |board| {
            board.close(0, today)?;
            board.close(1, today)?;
            // it can't be made again after this
            board.write_days()?;
            for date in board.sizes.keys().cloned().collect::<Vec<_>>() {
                board.delete(&date)?;
            }
            Ok(())
        })
    }
}

impl Board {
    fn set_marks(&mut self, mut marks: Vec<Value>) -> Result<(), String> {
        marks.sort_by(|a, b| a["date"].as_str().cmp(&b["date"].as_str()));
        write_lines(&self.folder.join(MARKS), marks.iter().map(Value::to_string))?;
        self.marks = marks;
        self.has_news = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: &str = "2026-12-27";

    struct Try {
        folder: PathBuf,
        balls: Trackballs,
        recorded: Recorded,
        number: u8,
        time: u32,
    }

    impl Try {
        fn new(name: &str) -> Try {
            let folder = std::env::temp_dir().join(format!("arc-host-trackball-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&folder);
            Try { balls: Trackballs::new(folder.clone(), 1), recorded: Recorded::BOTH, folder, number: 0, time: 5_000 }
        }

        fn say(&mut self, what: Moved) {
            self.balls
                .hear("ONE", Motion { number: self.number, time: self.time, what }, TODAY, self.recorded, || {
                    Some("6.6.0".into())
                })
                .unwrap();
            self.number = self.number.wrapping_add(1);
        }

        /// 5 readings of the right ball.
        fn roll(&mut self, x: i16, is_last: bool) {
            self.say(Moved::Ball(Roll {
                is_left: false,
                has_cable: true,
                is_last,
                cpi: 1_000,
                count: 5,
                readings: [[x, 0]; 5],
            }));
            self.time = self.time.wrapping_add(50);
        }

        fn lines(&self, file: &str) -> Vec<Value> {
            let text = fs::read_to_string(self.folder.join("ONE").join(file)).unwrap_or_default();
            text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
        }

        fn recording(&self) -> Vec<Value> {
            self.lines("recordings/2026-12-27.jsonl")
        }

        fn json(&self) -> Value {
            self.balls.json("ONE", TODAY, Some(45)).unwrap()
        }

        fn again(&mut self) {
            self.balls = Trackballs::new(self.folder.clone(), 1);
        }
    }

    impl Drop for Try {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn dates() {
        assert_eq!(days_since("2026-12-27", "2027-01-01"), Some(5));
        assert_eq!(days_since("2024-02-28", "2024-03-01"), Some(2));
        assert_eq!(days_since("2025-02-28", "2025-03-01"), Some(1));
        assert_eq!(days_since("2024-12-27", "2026-12-27"), Some(730));
        for wrong in ["2025-02-29", "2026-13-01", "2026-00-01", "2026-1-1", "26-12-2027", "", "2026-12-é"] {
            assert_eq!(day_number(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_stretch_is_a_line() {
        let mut one = Try::new("line");
        one.roll(20, false);
        one.roll(20, false);
        assert!(one.recording().is_empty(), "it's still going");
        one.roll(0, true);
        let line = one.recording().remove(0);
        assert_eq!((&line["ball"], &line["cable"], &line["cpi"]), (&json!("right"), &json!(true), &json!(1_000)));
        assert_eq!((&line["at"], &line["every"], &line["lost"]), (&json!(5_000), &json!(10), &json!(0)));
        assert_eq!(line["xy"], json!(vec![[20, 0]; 10]), "without the still end");
        let days = one.json()["days"].clone();
        let [day] = &days.as_array().unwrap()[..] else { panic!("there's one day") };
        assert_eq!(day["right"], json!({"mm": 5.1, "ms": 100, "stretches": 1}), "200 counts at 1,000 an inch");
        assert_eq!(day["firmware"], "6.6.0");
        assert_eq!(day["left"], json!({"mm": 0.0, "ms": 0, "stretches": 0}));
    }

    #[test]
    fn a_new_line_begins_where_something_is_missing() {
        let mut one = Try::new("missing");
        one.roll(20, false);
        one.time += 30;
        one.roll(20, false);
        assert_eq!(one.recording().len(), 1, "a reading came late");
        one.number += 3;
        one.roll(20, true);
        let lines = one.recording();
        assert_eq!(lines.iter().map(|line| line["lost"].as_u64().unwrap()).collect::<Vec<_>>(), [0, 0, 3]);
        (one.number, one.time) = (0, 900);
        one.roll(20, true);
        assert_eq!(one.recording()[3]["lost"], 0, "it has started again");
        assert_eq!(one.json()["days"][0]["lost"], 3);
        // its numbers and its clock go round
        (one.number, one.time) = (255, u32::MAX - 20);
        one.last_is(254);
        one.roll(20, false);
        one.time = 29;
        one.roll(20, true);
        assert_eq!(one.recording().len(), 5);
        assert_eq!(one.recording()[4]["xy"].as_array().unwrap().len(), 10);
        assert_eq!(one.json()["days"][0]["lost"], 3);
    }

    impl Try {
        /// As if the packet before was this one.
        fn last_is(&mut self, number: u8) {
            let time = self.time;
            lock(&self.balls.boards).get_mut("ONE").unwrap().last = Some((number, time));
        }
    }

    #[test]
    fn clicks_and_what_a_restart_finds() {
        let mut one = Try::new("clicks");
        for down in [1, 3, 2, 0, 1, 0] {
            one.say(Moved::Buttons(down));
        }
        one.roll(20, true);
        one.roll(-40, true);
        assert_eq!(one.lines(DAYS)[0]["clicks"], 0, "they're not written at once");
        let before = one.json();
        assert_eq!((&before["days"][0]["clicks"], &before["days"][0]["right"]["mm"]), (&json!(3), &json!(7.6)));
        // it ended without having written them, in the middle of a line
        let path = one.folder.join("ONE/recordings/2026-12-27.jsonl");
        OpenOptions::new().append(true).open(path).unwrap().write_all(b"{\"time\":").unwrap();
        one.again();
        assert_eq!(one.json()["days"], before["days"]);
        assert_eq!(one.json()["balls"], before["balls"]);
    }

    #[test]
    fn what_a_later_version_wrote_stays() {
        let mut one = Try::new("later");
        fs::create_dir_all(one.folder.join("ONE")).unwrap();
        let old = r#"{"date":"2026-12-01","right":{"mm":10.0,"ms":5,"stretches":1},"flicks":{"right":3}}"#;
        fs::write(one.folder.join("ONE/days.jsonl"), format!("{old}\nnot JSON\n")).unwrap();
        one.roll(20, true);
        one.balls.finish(TODAY).unwrap();
        let text = fs::read_to_string(one.folder.join("ONE/days.jsonl")).unwrap();
        assert!(text.starts_with("not JSON\n"), "{text}");
        assert!(text.contains(r#""flicks":{"right":3}"#), "{text}");
        assert_eq!(text.lines().count(), 3);
    }

    #[test]
    fn cleanings() {
        let mut one = Try::new("cleanings");
        one.roll(20, true);
        let ball = |one: &Try| one.json()["balls"][0].clone();
        assert_eq!(
            (&ball(&one)["mm"], &ball(&one)["cleaned"], &ball(&one)["dueInDays"]),
            (&json!(2.5), &Value::Null, &Value::Null)
        );
        one.balls.mark("ONE", "cleaned", &["right"], TODAY, TODAY).unwrap();
        one.roll(20, true);
        one.roll(20, true);
        assert_eq!(
            (&ball(&one)["mm"], &ball(&one)["days"], &ball(&one)["dueInDays"]),
            (&json!(5.1), &json!(0), &json!(45))
        );
        assert_eq!(one.json()["balls"][1]["cleaned"], Value::Null, "only that one");
        let due = |one: &Try, today: &str, reminder| one.balls.due("ONE", today, reminder);
        assert_eq!(due(&one, "2027-02-09", Some(45)), [""; 0]);
        assert_eq!(due(&one, "2027-02-10", Some(45)), ["Right trackball"]);
        assert_eq!(due(&one, "2027-02-10", None), [""; 0]);

        // as it was entered before 0.4
        let needed = json!({"date": TODAY, "what": "needed", "ball": "right"});
        let file = one.folder.join("ONE").join(MARKS);
        fs::write(&file, format!("{}{needed}\n", fs::read_to_string(&file).unwrap())).unwrap();
        one.again();
        assert_eq!(one.json()["marks"].as_array().unwrap().len(), 1);
        one.balls.mark("ONE", "cleaned", &["right"], TODAY, TODAY).unwrap();
        assert_eq!(one.lines(MARKS).len(), 2, "the same day again takes its place, and the old one stays");
        for (what, balls, date) in [
            ("needed", vec!["right"], TODAY),
            ("cleaned", vec![], TODAY),
            ("cleaned", vec!["middle"], TODAY),
            ("cleaned", vec!["right"], "2026-12-28"),
            ("cleaned", vec!["right"], "yesterday"),
        ] {
            one.balls.mark("ONE", what, &balls, date, TODAY).unwrap_err();
        }
        let mark = one.lines(MARKS).into_iter().find(|mark| mark["what"] == "cleaned").unwrap();
        one.again();
        one.balls.unmark("ONE", &mark).unwrap();
        one.balls.unmark("ONE", &mark).unwrap_err();
        assert_eq!(ball(&one)["cleaned"], Value::Null);
        one.balls.mark("ONE", "cleaned", &["left", "right"], "2026-12-20", TODAY).unwrap();
        assert_eq!((&ball(&one)["days"], &ball(&one)["mm"]), (&json!(7), &json!(7.6)));
        assert!(one.balls.json("../ONE", TODAY, None).is_err(), "it's the name of a folder");
    }

    #[test]
    fn a_ball_thats_off_isnt_kept() {
        let mut one = Try::new("one-ball");
        one.recorded = Recorded { right: false, left: true };
        one.roll(20, true);
        one.say(Moved::Buttons(1));
        one.balls.finish(TODAY).unwrap();
        assert!(one.lines("recordings/2026-12-27.jsonl").iter().all(|line| line["ball"].is_null()));
        let now = one.json();
        assert_eq!((&now["balls"][0]["mm"], &now["days"][0]["clicks"]), (&json!(0.0), &json!(1)));
        assert_eq!(now["days"][0]["lost"], 0, "what's left out isn't lost");
        one.recorded = Recorded::BOTH;
        one.roll(20, true);
        assert_eq!(one.json()["balls"][0]["mm"], 2.5);
    }

    #[test]
    fn the_oldest_recordings_go() {
        let mut one = Try::new("oldest");
        let folder = one.folder.join("ONE/recordings");
        fs::create_dir_all(&folder).unwrap();
        for name in ["2026-12-01.jsonl", "2026-12-02.jsonl", "mine.txt"] {
            fs::write(folder.join(name), "x".repeat(1_000)).unwrap();
        }
        one.roll(20, true);
        let names = || {
            let mut all: Vec<_> =
                fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        };
        let limit = |one: &Try, limit| lock(&one.balls.boards).get_mut("ONE").unwrap().limit(limit, TODAY).unwrap();
        limit(&one, 1_500);
        assert_eq!(names(), ["2026-12-02.jsonl", "2026-12-27.jsonl", "mine.txt"]);
        limit(&one, 0);
        assert_eq!(names(), ["2026-12-27.jsonl", "mine.txt"], "never today's");
        let days = one.json()["days"].clone();
        one.balls.delete_recordings("ONE", TODAY).unwrap();
        assert_eq!(names(), ["mine.txt"]);
        assert_eq!(one.json()["days"], days);
        one.again();
        assert_eq!(one.json()["days"], days, "what came of them is still there");
        assert_eq!(one.json()["recordings"]["bytes"], 0);
    }

    /// 60 days from November 1 on, with the right ball cleaned on December 11 and the left one never.
    fn weeks(name: &str, friction: impl Fn(i64, bool) -> f64, haste: impl Fn(i64) -> f64) -> (Try, Value) {
        let one = Try::new(name);
        let folder = one.folder.join("ONE/recordings");
        fs::create_dir_all(&folder).unwrap();
        for day in 0..60 {
            let date = if day < 30 { format!("2026-11-{:02}", day + 1) } else { format!("2026-12-{:02}", day - 29) };
            let hand = |is_left| sim::rolling::Hand { friction: friction(day, is_left), moves: 150, haste: haste(day) };
            let of =
                |is_left| sim::rolling::recording(&date, day as u64 * 2 + u64::from(is_left), is_left, &hand(is_left));
            fs::write(folder.join(format!("{date}.jsonl")), of(false) + &of(true)).unwrap();
        }
        one.balls.mark("ONE", "cleaned", &["right"], "2026-12-11", "2026-12-30").unwrap();
        let wear = one.balls.wear("ONE").unwrap();
        (one, wear)
    }

    /// The line of a measure on a day, in percent.
    fn line(wear: &Value, ball: usize, id: &str, date: &str) -> f64 {
        let measures = wear["balls"][ball]["measures"].as_array().unwrap();
        let points = measures.iter().find(|one| one["id"] == id).unwrap()["points"].as_array().unwrap();
        let point = points.iter().find(|one| one["date"] == date);
        point.unwrap_or_else(|| panic!("{id} has no {date}"))["line"].as_f64().unwrap()
    }

    #[test]
    fn dirt_shows_and_goes_with_a_cleaning() {
        // half as much again after 40 days, and clean from then on. The left ball stays as it is
        let friction = |day: i64, is_left| if is_left || day >= 40 { 1.0 } else { 1.0 + 0.5 * day as f64 / 40.0 };
        let (_one, wear) = weeks("dirt", friction, |_| 1.0);
        for (id, least) in [("slowing", 20.0), ("gentle", 20.0), ("distance", 15.0), ("slow", 10.0)] {
            let [before, after] = ["2026-12-10", "2026-12-20"].map(|date| line(&wear, 0, id, date));
            assert!(before > least && after.abs() < 6.0, "{id}: {before} before the cleaning and {after} after it");
        }
        for id in ["slowing", "gentle", "distance", "slow", "speeding"] {
            for date in ["2026-11-20", "2026-12-10", "2026-12-20", "2026-12-30"] {
                let still = line(&wear, 1, id, date);
                assert!(still.abs() < 6.0, "{id} of the ball that stays clean: {still} on {date}");
            }
        }
        // the same push as before
        assert!(line(&wear, 0, "speeding", "2026-12-10").abs() < 6.0);
    }

    #[test]
    fn a_hand_in_more_of_a_hurry_isnt_dirt() {
        let (_one, wear) = weeks("haste", |_, _| 1.0, |day| if day < 20 { 1.0 } else { 1.4 });
        for id in ["slowing", "distance"] {
            let now = line(&wear, 1, id, "2026-12-30");
            assert!(now.abs() < 6.0, "{id}: {now}");
        }
    }

    #[test]
    fn what_another_version_worked_out_is_done_again() {
        let mut one = Try::new("again");
        let folder = one.folder.join("ONE");
        fs::create_dir_all(folder.join("recordings")).unwrap();
        let hand = sim::rolling::Hand { friction: 1.0, moves: 60, haste: 1.0 };
        for date in ["2026-12-02", "2026-12-03"] {
            fs::write(folder.join(format!("recordings/{date}.jsonl")), sim::rolling::recording(date, 1, false, &hand))
                .unwrap();
        }
        let old = |date: &str| json!({"date": date, "right": {"mm": 9e9, "ms": 5, "stretches": 1}, "measures": {"formulas": 0, "right": {"movedMs": 9e9}}});
        // the first one's recording is gone, so it stays as it is
        let lines = ["2026-12-01", "2026-12-02"].map(|date| old(date).to_string() + "\n");
        fs::write(folder.join(DAYS), lines.concat()).unwrap();
        one.json();
        for _ in 0..3 {
            one.balls.look(TODAY).1.unwrap();
        }
        one.balls.finish(TODAY).unwrap();
        let days = one.lines(DAYS);
        let formulas: Vec<_> = days.iter().map(|day| day["measures"]["formulas"].as_u64().unwrap()).collect();
        assert_eq!(formulas, [0, motion::FORMULAS, motion::FORMULAS]);
        assert_eq!(days[1]["measures"]["right"], days[2]["measures"]["right"]);
        assert_eq!(days[1]["right"]["mm"], 9e9, "that isn't one of the measures");
        assert_eq!(one.json()["days"][2]["measures"], Value::Null, "they aren't sent with the days");

        // as it rolls, it's the same as from the recording
        for i in 0..80 {
            one.roll(if i % 4 == 0 { 40 } else { 10 }, i % 4 == 3);
            one.say(Moved::Buttons(u8::from(i % 5 == 0)));
        }
        let live = one.balls.wear("ONE").unwrap();
        one.balls.finish(TODAY).unwrap();
        let kept = one.lines(DAYS)[3].clone();
        let mut without = one.lines(DAYS);
        without.pop();
        fs::write(folder.join(DAYS), without.iter().map(|day| format!("{day}\n")).collect::<String>()).unwrap();
        one.again();
        assert_eq!(one.balls.wear("ONE").unwrap()["balls"][0]["measures"], live["balls"][0]["measures"]);
        one.roll(1, true);
        one.balls.finish(TODAY).unwrap();
        assert!(kept["measures"]["right"]["movedMs"].as_u64().unwrap() > 3_000);
    }

    #[test]
    fn an_export_has_all_of_it() {
        let mut one = Try::new("export");
        one.roll(20, true);
        one.balls.mark("ONE", "cleaned", &["left"], TODAY, TODAY).unwrap();
        let to = one.folder.join("to");
        fs::create_dir_all(&to).unwrap();
        let first = one.balls.export("ONE", &to, TODAY, false).unwrap();
        assert!(first.ends_with("Trackball history 2026-12-27"), "{first:?}");
        assert!(first.join(DAYS).is_file() && first.join(MARKS).is_file() && !first.join(RECORDINGS).exists());
        let second = one.balls.export("ONE", &to, TODAY, true).unwrap();
        assert!(second.ends_with("Trackball history 2026-12-27 2"), "the first one stays");
        assert_eq!(
            fs::read(second.join("recordings/2026-12-27.jsonl")).unwrap(),
            fs::read(one.folder.join("ONE/recordings/2026-12-27.jsonl")).unwrap()
        );
        one.balls.export("ONE", &one.folder.join("nowhere"), TODAY, false).unwrap_err();
    }
}
