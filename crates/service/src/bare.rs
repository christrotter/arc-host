//! Half of a new keyboard, with nothing on it: its bootloader and its firmware go on through the bootloader that's in the
//! chip itself. The user starts that by hand, and nobody can break it, so a half can always be begun again. Only a half
//! that reads as empty is written, or one that was begun here, so it's never a keyboard that works.
//!
//! The firmware folder's `tinyuf2-build.py` makes the bootloader, and `dfu-util` does the writing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use engine::{Level, Tag, write_whole};
use serde_json::{Value, json};
use wire::packet::crc32;

use crate::Parts;
use crate::firmware::version;
use crate::worker::lock;

type Result<T> = std::result::Result<T, String>;

/// The bootloader in every STM32.
const CHIP: &str = "0483:df11";
/// The chip's flash. What else can be written there, its option bytes, could lock it for good.
const FLASH: &str = "alt=0, name=\"@Internal Flash";
const START: u32 = 0x0800_0000;
/// Where the firmware goes, so the bootloader has to end before it.
const FIRMWARE: u32 = 0x0801_0000;
/// How much has to be empty: the bootloader's part, and the start of the firmware's.
const LOOKED_AT: usize = 0x2_0000;
const TOOL: &str = "tools/tinyuf2-build.py";
const INTO: &str = "Plug the new half in. Hold its BOOT button, press and let go of reset, and let go of BOOT.";
/// The chip listens on the cable between the halves as well.
const OTHER_WAY: &str = " If nothing happens, unplug the cable between the halves and do it again.";
const HINT: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_secs(1);
const RETURN: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Preparing,
    /// for the user to start the chip's bootloader
    Waiting,
    Reading,
    /// for the user to say so
    Ready,
    Writing,
    /// for the user to press reset, and for the half to come back
    Reset,
    Done,
    Stopped,
}

/// What there is to it, for the user to see how far it is.
const STEPS: [&str; 5] = ["Get its bootloader", "BOOT and reset", "Look that it's empty", "Write it", "Reset"];

impl Step {
    /// Which of [`STEPS`] it's in. One that was stopped is where it was.
    fn place(self) -> Option<usize> {
        match self {
            Step::Preparing => Some(0),
            Step::Waiting => Some(1),
            Step::Reading => Some(2),
            Step::Ready | Step::Writing => Some(3),
            Step::Reset => Some(4),
            Step::Done => Some(STEPS.len()),
            Step::Stopped => None,
        }
    }
}

/// The run, or how the last one ended.
#[derive(Clone, Debug, Default)]
pub struct Bare {
    now: Option<(Step, String)>,
    /// how many of [`STEPS`] are done
    done: usize,
    /// goes up with each, so that one that was stopped knows
    run: u32,
}

/// What goes on it.
struct Images {
    version: [u8; 3],
    /// from the firmware folder's archive
    bootloader: Vec<u8>,
    firmware: Vec<u8>,
}

/// The user has stopped it, which needs no words.
struct Over;

enum Ends {
    Over,
    Why(String),
}

impl From<Over> for Ends {
    fn from(_: Over) -> Ends {
        Ends::Over
    }
}

impl From<String> for Ends {
    fn from(why: String) -> Ends {
        Ends::Why(why)
    }
}

impl Bare {
    pub fn json(&self) -> Value {
        let one = |(step, words): &(Step, String)| {
            json!({
                "words": words,
                "steps": STEPS,
                "done": self.done,
                "isByHand": matches!(step, Step::Waiting | Step::Ready | Step::Reset),
                "canWrite": *step == Step::Ready,
                "canStop": *step != Step::Writing,
                "isOver": matches!(step, Step::Done | Step::Stopped),
                "isBad": *step == Step::Stopped,
            })
        };
        json!(self.now.as_ref().map(one))
    }

    fn is_running(&self) -> bool {
        self.now.as_ref().is_some_and(|(step, _)| !matches!(step, Step::Done | Step::Stopped))
    }
}

/// `dfu-util`, for one chip.
struct Dfu<'a> {
    program: &'a Path,
    serial: &'a str,
}

/// Runs it to its end. What it says is for the log.
fn finish(command: &mut Command) -> Result<String> {
    let out = command.stdin(Stdio::null()).output().map_err(|why| format!("couldn't start dfu-util: {why}"))?;
    let said = [out.stdout, out.stderr].map(|text| String::from_utf8_lossy(&text).into_owned()).concat();
    if out.status.success() { Ok(said) } else { Err(said) }
}

/// The serials of the chips whose bootloader runs.
fn chips(program: &Path) -> Result<Vec<String>> {
    let said =
        finish(Command::new(program).arg("-l")).map_err(|said| format!("dfu-util can't look: {}", last(&said)))?;
    let serial = |line: &str| Some(line.split_once("serial=\"")?.1.split_once('"')?.0.to_string());
    Ok(said.lines().filter(|line| line.contains(CHIP) && line.contains(FLASH)).filter_map(serial).collect())
}

fn last(said: &str) -> &str {
    said.lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it doesn't say why")
}

impl Dfu<'_> {
    fn run(&self, place: &str, way: &str, file: &Path) -> Result<String> {
        let mut command = Command::new(self.program);
        command.args(["-d", CHIP, "-S", self.serial, "-a", "0", "-s", place, way]).arg(file);
        finish(&mut command)
    }

    fn read(&self, at: u32, size: usize, file: &Path) -> Result<Vec<u8>> {
        // it doesn't write over one that's there
        _ = fs::remove_file(file);
        let read = self.run(&format!("0x{at:08x}:{size}"), "-U", file);
        let bytes = read.and_then(|_| fs::read(file).map_err(|why| why.to_string()));
        _ = fs::remove_file(file);
        match bytes {
            Ok(bytes) if bytes.len() == size => Ok(bytes),
            Ok(_) => Err("couldn't read all of it".into()),
            Err(said) => Err(format!("couldn't read it: {}", last(&said))),
        }
    }

    /// `more` is what to do before.
    fn write(&self, at: u32, more: &str, bytes: &[u8], file: &Path) -> Result<String> {
        fs::write(file, bytes).map_err(|why| format!("couldn't write {}: {why}", file.display()))?;
        let wrote = self.run(&format!("0x{at:08x}{more}"), "-D", file);
        _ = fs::remove_file(file);
        wrote
    }
}

/// The bootloader that the firmware folder's own tool builds, or has built. It's checked as that tool says.
fn bootloader(folder: &Path) -> Result<Vec<u8>> {
    let failed = |why: &str| format!("the bootloader couldn't be built: {why}");
    let run = os::in_shell(&format!("python3 {TOOL} --json"), folder).and_then(|mut command| command.output());
    let out = run.map_err(|why| failed(&why.to_string()))?;
    let said = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(failed(last(&said)));
    }
    let record = said.lines().rev().find(|line| line.starts_with('{'));
    let record: Value = record.and_then(|line| serde_json::from_str(line).ok()).ok_or_else(|| failed(last(&said)))?;
    let name = record["name"].as_str().filter(|name| !name.contains('/')).ok_or_else(|| failed("it has no name"))?;
    let path = Parts::bootloaders(folder)?.join(format!("{name}.bin"));
    let bytes = fs::read(&path).map_err(|why| format!("couldn't read {}: {why}", path.display()))?;
    let checks = record["checks"].as_array().map(Vec::as_slice).unwrap_or_default();
    let is_right = record["image"]["base"] == START
        && record["image"]["crc"] == format!("0x{:08x}", crc32(&bytes))
        && !bytes.is_empty()
        && bytes.len() <= (FIRMWARE - START) as usize
        && !checks.is_empty()
        && checks.iter().all(|check| check[1] != "FAIL");
    if is_right { Ok(bytes) } else { Err("the bootloader isn't what its record says".into()) }
}

impl Parts {
    /// Goes on to a step, unless the user has stopped it.
    fn bare_step(&self, run: u32, step: Step, words: impl Into<String>) -> std::result::Result<(), Over> {
        {
            let mut bare = lock(&self.bare);
            if bare.run != run || !bare.is_running() {
                return Err(Over);
            }
            bare.done = step.place().unwrap_or(bare.done);
            bare.now = Some((step, words.into()));
        }
        self.tell_bare();
        Ok(())
    }

    /// The step it's at, or that it was stopped.
    fn bare_at(&self, run: u32) -> std::result::Result<Step, Over> {
        let bare = lock(&self.bare);
        bare.now.as_ref().filter(|_| bare.run == run && bare.is_running()).map(|(step, _)| *step).ok_or(Over)
    }

    fn tell_bare(&self) {
        let bare = lock(&self.bare).json();
        self.tell("bare", json!({"bare": bare}));
    }

    /// Kept while a half is only partly written, as it doesn't read as empty then.
    fn begun(&self, serial: &str) -> PathBuf {
        let name: String = serial.chars().filter(char::is_ascii_alphanumeric).collect();
        self.data.join("flashes").join(format!("bare-{name}"))
    }

    /// Waits for a half, looks whether it's empty, and asks the user. Nothing is written before [`Parts::write_bare`].
    pub fn begin_bare(self: &Arc<Parts>, firmware: &str) -> Result<()> {
        let folder = self.firmware_folder()?;
        let program = self.dfu_util.clone().filter(|path| path.is_file());
        let program = program.ok_or("dfu-util isn't installed. In a terminal: brew install dfu-util")?;
        let (version, start, firmware) = self.image(firmware)?;
        if start != FIRMWARE {
            return Err("that firmware goes somewhere else".into());
        }
        let run = {
            let mut bare = lock(&self.bare);
            if bare.is_running() {
                return Err("a new half is being done already".into());
            }
            bare.run += 1;
            bare.done = 0;
            bare.now = Some((Step::Preparing, "Getting its bootloader from the firmware folder.".into()));
            bare.run
        };
        self.tell_bare();
        let parts = self.clone();
        thread::spawn(move || {
            let images = bootloader(&folder).map(|bootloader| Images { version, bootloader, firmware });
            let done = images.map_err(Ends::Why).and_then(|images| parts.do_bare(run, &program, &images));
            let (step, words) = match done {
                Ok(words) => (Step::Done, words),
                Err(Ends::Over) => return,
                Err(Ends::Why(why)) => (Step::Stopped, why),
            };
            parts.log.write(Level::Info, &[Tag::Firmware], None, &format!("a new half: {words}"), &[]);
            _ = parts.bare_step(run, step, words);
        });
        Ok(())
    }

    fn do_bare(&self, run: u32, program: &Path, images: &Images) -> std::result::Result<String, Ends> {
        let look = LOOK / self.faster;
        self.bare_step(run, Step::Waiting, INTO)?;
        let since = Instant::now();
        let mut said = INTO.to_string();
        let serial = loop {
            let words = match &chips(program)?[..] {
                [one] => break one.clone(),
                [] if since.elapsed() < HINT / self.faster => INTO.to_string(),
                [] => format!("{INTO}{OTHER_WAY}"),
                _ => "There's more than one chip like it waiting to be written. Leave only the new half plugged in."
                    .into(),
            };
            if words != said {
                self.bare_step(run, Step::Waiting, &words)?;
                said = words;
            }
            sleep(look);
            self.bare_at(run)?;
        };
        let (dfu, begun) = (Dfu { program, serial: &serial }, self.begun(&serial));
        let file = self.data.join("bare.bin");
        self.bare_step(run, Step::Reading, "Looking whether there's nothing on it.")?;
        let is_empty = dfu.read(START, LOOKED_AT, &file)?.iter().all(|byte| *byte == 0xFF);
        if !is_empty && !begun.is_file() {
            return Err("There's something on this half, so it isn't a new one. Nothing was written."
                .to_string()
                .into());
        }

        let version = version(images.version);
        let found = if is_empty { "There's nothing on it" } else { "It was begun before" };
        self.bare_step(run, Step::Ready, format!("{found}. Its bootloader and firmware {version} can go on it now."))?;
        while self.bare_at(run)? == Step::Ready {
            sleep(Duration::from_millis(50));
        }
        self.tell_bare();
        let again = "It's still there to be written, so begin again.";
        write_whole(&begun, b"").map_err(|why| format!("Nothing was written, as nothing can be kept: {why}."))?;
        let parts = [(START, ":mass-erase:force", &images.bootloader), (FIRMWARE, "", &images.firmware)];
        for (at, more, bytes) in parts {
            let wrote = dfu.write(at, more, bytes, &file);
            wrote.map_err(|said| format!("It wasn't written: {}. {again}", last(&said).trim_end_matches('.')))?;
        }
        for (at, _, bytes) in parts {
            if dfu.read(at, bytes.len(), &file).map_err(|why| format!("It was written, but {why}. {again}"))? != *bytes
            {
                return Err(format!("What's on it isn't what was written. {again}").into());
            }
        }
        self.log.write(Level::Info, &[Tag::Firmware], None, "a new half was written, and reads back right", &[]);

        self.bare_step(run, Step::Reset, "It's written. Press reset, and not BOOT.")?;
        let until = Instant::now() + RETURN / self.faster;
        let is_back = || {
            let boards = self.engine.boards();
            let half = boards.iter().find(|board| flash::dfu_serial(&board.serial).as_ref() == Some(&serial));
            half.and_then(|board| board.ident.as_ref()).is_some_and(|ident| ident.version == images.version)
        };
        while !is_back() {
            if Instant::now() > until {
                return Err("It's written, but hasn't started with its firmware. Begin again.".to_string().into());
            }
            sleep(look);
            self.bare_at(run)?;
        }
        _ = fs::remove_file(&begun);
        Ok(format!("It runs {version}. If the other half is new too, unplug this one and do the same with that one."))
    }

    /// The user has said so.
    pub fn write_bare(&self) -> Result<()> {
        let mut bare = lock(&self.bare);
        if !matches!(bare.now, Some((Step::Ready, _))) {
            return Err("there's no half that's ready to be written".into());
        }
        bare.now = Some((Step::Writing, "Writing it, and reading it back. Leave the cable in.".into()));
        Ok(())
    }

    /// Ends it, unless it's writing. If it has ended, the user has seen how.
    pub fn stop_bare(&self) {
        {
            let mut bare = lock(&self.bare);
            if bare.now.as_ref().is_none_or(|(step, _)| *step == Step::Writing) {
                return;
            }
            bare.now = None;
        }
        self.tell_bare();
    }
}
