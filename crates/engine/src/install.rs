//! Puts a build on a board that the user has picked, one half after the other. A keyboard's first half gets it from its
//! bootloader's drive, and the other one through the cable between them, or the same way once the USB cable has been
//! moved. The pedals are always done with the cable.
//!
//! It asks the board how it is right before each part, whatever the app knew. It can stop anywhere, as a cable can come
//! out, and be started again: a half that has the build already is left as it is. What a half was set to is on this
//! computer's disk before its firmware goes, and stays there until the half has it again.

use std::fmt::{self, Display};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant, SystemTime};

use flash::{ByCable, Now, PedalsBuild, Plan, Record, Remark, bootloader_serials, check};
use wire::firmware::{Build, Field, restarts, start_bootloader};
use wire::ident::{Feature, Product};

use crate::desk::{Desk, Event, Level, Seat, Shared, Stage, Tag};
use crate::drives::{Drive, Found};
use crate::keyboard::{Job, Keeper};
use crate::other_half::{NotWritten, OtherHalf};
use crate::start::{Trouble, need};
use crate::store::FlashNote;

/// The first pedals that say what their firmware's crc is.
const PEDALS_SAY_CRC: [u8; 3] = [1, 8, 0];
/// How often a file is put on a drive that takes none of it.
const TRIES: u32 = 3;
/// A half that has the build gets back what it was set to only for so long: later on, the user has changed it since.
const STILL_ITS_SETTINGS: Duration = Duration::from_secs(3600);

/// What goes on a board.
#[derive(Clone, Debug)]
pub enum Firmware {
    Keyboard { file: Vec<u8>, record: Option<Record> },
    Pedals(PedalsBuild),
}

#[derive(Clone, Debug)]
pub struct Order {
    /// the board's id
    pub board: String,
    pub firmware: Firmware,
    /// what the user has been told about it. If there's something else now, it isn't begun
    pub accepted: Vec<Remark>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// it asks the board how it is, and keeps what it's set to
    Checking,
    /// the bootloader has been asked for
    Starting,
    /// it didn't come by itself, so the user has to start it
    ByHand,
    /// the bootloader's drive is there, but the OS doesn't let this program use it
    Denied,
    Copying,
    /// the half starts with it
    Returning,
    /// it gets back what it was set to
    Settings,
    /// the keyboard writes its other half's. [`Event::WritingOther`] has how far that is
    OtherHalf,
    /// the user has to plug the USB cable into the other half
    MoveCable,
}

/// How an install is going.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installing {
    /// the board's id when it began
    pub board: String,
    pub product: Product,
    /// the half that it's about, or that the cable has to go to
    pub is_left: Option<bool>,
    pub step: Step,
    /// the half that it began with
    first: Option<bool>,
    /// the user wants it to stop
    is_cancelled: bool,
}

/// Why a board doesn't have the build, or not all of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// nothing has changed
    NotBegun(String),
    /// something speaks against it that the user hasn't seen
    Checks(Vec<Remark>),
    /// by the user. One half may have it by then
    Cancelled { has_half: bool },
    /// the service stopped in the middle of it
    ServiceEnded,
    /// its bootloader's drive never came
    NoDrive,
    /// the drive takes nothing, so the half has what it had, but waits in its bootloader
    NotCopied(String),
    /// it was copied, and the half is in its bootloader again
    InBootloader,
    /// it was copied, and the half came back with something else
    NotTaken,
    /// it was copied, and the half didn't come back, or not whole
    NotBack(Option<String>),
    /// it has the build, but not these settings that it had
    Settings(Vec<String>),
    /// one half has it
    OtherHalf(NotWritten),
    /// one half has it, and hasn't heard from the other one, so nobody knows which that is
    WhichOther,
    /// one half has it, and the cable wasn't moved
    NotMoved,
}

impl Installing {
    pub fn can_cancel(&self) -> bool {
        matches!(self.step, Step::Starting | Step::ByHand | Step::Denied | Step::MoveCable)
    }

    /// Its steps, for the user to see how far it is. The pedals' two come after each other, and a keyboard does its other
    /// half itself, if it can.
    pub fn way(&self) -> Vec<String> {
        let is_keyboard = self.product == Product::Keyboard;
        let (what, first) = (if is_keyboard { "half" } else { "foot" }, self.first.unwrap_or(true));
        let on = |title: &str, is_left: bool| format!("{title}, {} {what}", if is_left { "left" } else { "right" });
        let mut all = vec!["Back up settings".to_string(), on("Bootloader", first), on("Flash", first)];
        all.extend((!is_keyboard).then(|| on("Bootloader", !first)));
        all.extend([on("Flash", !first), "Verify".into()]);
        // they have no settings of their own
        all.drain(..usize::from(!is_keyboard));
        all
    }

    /// How many of them are done.
    pub fn at(&self) -> usize {
        let is_second = self.is_left.is_some() && self.is_left != self.first;
        match (self.product, self.step) {
            (Product::Keyboard, _) if is_second => 3,
            (Product::Keyboard, Step::Checking) => 0,
            (Product::Keyboard, Step::Starting | Step::ByHand | Step::Denied) => 1,
            (Product::Keyboard, _) => 2,
            (Product::Pedals, Step::Checking | Step::Starting | Step::ByHand | Step::Denied) => {
                2 * usize::from(is_second)
            }
            (Product::Pedals, _) => 1 + 2 * usize::from(is_second),
        }
    }

    fn half(&self) -> String {
        let what = if self.product == Product::Keyboard { "half" } else { "pedal" };
        match self.is_left {
            Some(true) => format!("the left {what}"),
            Some(false) => format!("the right {what}"),
            None => format!("this {what}"),
        }
    }
}

/// What's going on, or what the user has to do.
impl Display for Installing {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (half, is_keyboard) = (self.half(), self.product == Product::Keyboard);
        match self.step {
            Step::Checking => write!(f, "Checking {half}, and keeping what it's set to."),
            Step::Starting => write!(f, "Starting the bootloader of {half}."),
            Step::ByHand if is_keyboard => {
                write!(f, "Double-press RESET on {half}, or hold its first thumb key while you plug it in.")
            }
            Step::ByHand => write!(f, "Double-press BOOT on {half}, or hold its left pedal while you plug it in."),
            Step::Denied => write!(f, "Allow Arc Host to use removable volumes."),
            Step::Copying => write!(f, "Copying the firmware to {half}. Leave the cable in."),
            Step::Returning => write!(f, "Waiting for {half} to start with it. Leave the cable in."),
            Step::Settings => write!(f, "Checking that {half} is set as it was. Leave the cable in."),
            Step::OtherHalf => write!(f, "The keyboard writes the firmware of {half}. Leave the cable in."),
            Step::MoveCable => write!(f, "Plug the USB cable into {half}."),
        }
    }
}

/// What became of it, and what the user can do.
impl Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        const BY_HAND: &str = "Unplug it and plug it in again to go on with what it had, or try again.";
        const AGAIN: &str = "Try again. Its bootloader is still there, whatever happened.";
        match self {
            Stopped::NotBegun(why) => write!(f, "Nothing was written: {why}."),
            Stopped::Checks(remarks) => {
                write!(f, "Nothing was written to this half, as something else came up:")?;
                remarks.iter().try_for_each(|remark| write!(f, " {remark}"))
            }
            Stopped::Cancelled { has_half: false } => write!(f, "Stopped. Nothing was written. {BY_HAND}"),
            Stopped::Cancelled { has_half: true } => {
                write!(f, "Stopped. One half has the new firmware, and the other one still needs it.")
            }
            Stopped::ServiceEnded => write!(f, "The service stopped in the middle of it. {AGAIN}"),
            Stopped::NoDrive => write!(f, "Nothing was written: the bootloader's drive never came. {BY_HAND}"),
            Stopped::NotCopied(why) => write!(f, "Nothing was written: the drive doesn't take it ({why}). {BY_HAND}"),
            Stopped::InBootloader => write!(f, "The firmware was copied, but the half can't start with it. {AGAIN}"),
            Stopped::NotTaken => write!(f, "The firmware was copied, but the half still has another one. Try again."),
            Stopped::NotBack(None) => {
                write!(f, "The firmware was copied, but the half hasn't come back. {AGAIN}")
            }
            Stopped::NotBack(Some(why)) => {
                write!(f, "The firmware was copied and the half is back, but {why}.")
            }
            Stopped::Settings(names) => write!(
                f,
                "The half has the new firmware, but isn't set as it was: {}. Try again, which doesn't write the \
                 firmware again.",
                names.join(", ")
            ),
            Stopped::OtherHalf(why) => write!(f, "This half has the new firmware. {why}"),
            Stopped::WhichOther => write!(
                f,
                "This half has the new firmware, but hasn't heard from the other one. Plug the USB cable into the other \
                 half and start again there."
            ),
            Stopped::NotMoved => write!(
                f,
                "One half has the new firmware, and the other one still needs it: plug the USB cable into that one and \
                 start again."
            ),
        }
    }
}

/// A half as it is on the desk.
struct Half {
    key: u64,
    serial: String,
    other: Option<String>,
    is_left: bool,
    builds: [Option<Build>; 2],
}

/// A half's own settings.
struct Memory {
    fields: Vec<Field>,
    bytes: Vec<u8>,
}

/// The firmware of both halves, and where that has their settings.
pub struct Has {
    pub builds: [Option<Build>; 2],
    pub settings: [Vec<Field>; 2],
}

struct Run<'a> {
    shared: &'a Shared,
    order: &'a Order,
    /// the halves that have it
    done: Vec<String>,
}

impl Shared {
    /// What a flash of the half with this serial has to go by: which firmware both halves have, and where that has
    /// their settings.
    pub fn builds_and_settings(&self, key: u64) -> Option<Has> {
        let mut desk = self.desk();
        let builds = desk.seat(key)?.builds.clone();
        let lists = [0, 1].map(|half: usize| {
            let crc = builds[half].as_ref().and_then(|build| build.crc);
            crc.and_then(|crc| desk.settings_lists.get(&crc)).cloned().unwrap_or_default()
        });
        Some(Has { builds, settings: lists })
    }

    /// What speaks against a build for a board.
    pub fn look_over(&self, board: &str, firmware: &Firmware) -> Result<Vec<Remark>, String> {
        let seat = {
            let desk = self.desk();
            let seat = desk.seats.iter().find(|seat| seat.id() == Some(board));
            seat.map(|seat| (seat.key, seat.found.product, seat.ident.clone(), seat.stage.clone()))
        };
        let Some((key, product, ident, stage)) = seat else {
            // it can still be in its bootloader from the last time
            let note = self.unfinished(board, firmware).ok_or("it isn't plugged in")?;
            let is_there = self.drives.drives().drives.iter().any(|drive| is_its_own(drive, &note.serial));
            return if is_there { Ok(vec![]) } else { Err("it isn't plugged in".into()) };
        };
        match (stage, product, firmware) {
            (Stage::Ready, Product::Keyboard, Firmware::Keyboard { file, record }) => {
                self.wait_for_builds(key)?;
                let Has { builds, settings: [settings, other] } =
                    self.builds_and_settings(key).ok_or("it isn't plugged in")?;
                let now = Now { builds: &builds, settings: &settings, other_settings: &other };
                Ok(check(file, record.as_ref(), &now).remarks)
            }
            (Stage::Ready, Product::Pedals, Firmware::Pedals(build)) => {
                let builds = self.desk().seat(key).map(|seat| seat.builds.clone()).ok_or("they aren't plugged in")?;
                let mut remarks: Vec<_> = build.problem().map(Remark::NotForIt).into_iter().collect();
                let has = |one: &Option<Build>| one.as_ref().is_some_and(|one| has_pedals_build(build, one));
                if builds.iter().all(has) {
                    remarks.push(Remark::IsOnIt);
                }
                if builds.iter().flatten().any(|one| one.version > build.version) {
                    remarks.push(Remark::IsOlder);
                }
                if ident.is_none_or(|ident| ident.feature(Feature::FirmwareBoot) == 0) {
                    remarks.push(Remark::ByHand);
                }
                Ok(remarks)
            }
            (Stage::Ready, ..) => Err("that firmware is for another board".into()),
            (Stage::Trouble(why), ..) => Err(why),
            _ => Err("it isn't ready yet".into()),
        }
    }

    /// It takes a keyboard a while to say which firmware it has after it's been plugged in.
    fn wait_for_builds(&self, key: u64) -> Result<(), String> {
        let until = Instant::now() + 2 * self.timing.check;
        let mut desk = self.desk();
        loop {
            let seat = desk.seat(key).ok_or("it was unplugged")?;
            if seat.builds[0].as_ref().is_some_and(|build| build.crc.is_some()) {
                return Ok(());
            }
            if desk.is_closing || Instant::now() >= until {
                return Err("it doesn't say which firmware it has".into());
            }
            desk = self.wait(desk, until);
        }
    }

    /// The half of a keyboard that an earlier try has left without its firmware, or in its bootloader.
    fn unfinished(&self, board: &str, firmware: &Firmware) -> Option<FlashNote> {
        let Firmware::Keyboard { record: Some(record), .. } = firmware else { return None };
        self.store.flash_notes().into_iter().find(|note| note.board == board && note.crc == record.crc)
    }

    /// Puts a build on a board, and waits until all of it has it.
    pub fn install(&self, order: &Order) -> Result<(), Stopped> {
        let product = match order.firmware {
            Firmware::Keyboard { .. } => Product::Keyboard,
            Firmware::Pedals(_) => Product::Pedals,
        };
        let first = Installing {
            board: order.board.clone(),
            product,
            is_left: None,
            step: Step::Checking,
            first: None,
            is_cancelled: false,
        };
        let is_free = self.change(|desk| {
            let is_free = desk.installing.is_none() && !desk.is_closing;
            if is_free {
                desk.installing = Some(first);
            }
            is_free
        });
        if !is_free {
            return Err(Stopped::NotBegun("another board is getting its firmware".into()));
        }
        let began = Instant::now();
        let mut run = Run { shared: self, order, done: vec![] };
        let result = match &order.firmware {
            Firmware::Keyboard { file, record: Some(record) } => run.keyboard(file, record),
            Firmware::Keyboard { record: None, .. } => Err(Stopped::Checks(vec![Remark::NoRecord])),
            Firmware::Pedals(build) => run.pedals(build),
        };
        self.change(|desk| {
            desk.installing = None;
            desk.awaited = None;
            desk.restarting.retain(|(status, _)| status.stage != Stage::Flashing);
        });
        match &result {
            Ok(()) => {
                let text = format!("it has the new firmware, after {:.1} s", began.elapsed().as_secs_f32());
                self.log(Some(&order.board), Level::Info, &[Tag::Firmware], &text);
            }
            Err(why) => {
                let level = match why {
                    Stopped::Cancelled { .. } => Level::Info,
                    Stopped::Checks(_) | Stopped::ServiceEnded => Level::Warning,
                    _ => Level::Error,
                };
                self.log(Some(&order.board), level, &[Tag::Firmware], format!("installing firmware ended: {why}"));
            }
        }
        result
    }

    pub fn cancel_install(&self) {
        self.change(|desk| {
            if let Some(installing) = &mut desk.installing {
                installing.is_cancelled = installing.can_cancel();
            }
        });
    }
}

/// Whether it's the drive of the half with this serial, by what the bootloader says.
fn is_its_own(drive: &Drive, serial: &str) -> bool {
    let has = drive.serial.as_ref().is_some_and(|has| bootloader_serials(serial).contains(has));
    has && drive.product == Product::Keyboard
}

fn has_pedals_build(build: &PedalsBuild, one: &Build) -> bool {
    match one.crc {
        Some(crc) => build.is_on(one.is_left, one.size, crc),
        None => one.version == build.version,
    }
}

impl Run<'_> {
    fn log(&self, text: &str) {
        self.shared.log(Some(&self.order.board), Level::Info, &[Tag::Firmware], text);
    }

    fn step(&self, step: Step, is_left: Option<bool>) {
        let now = self.shared.change(|desk| {
            let installing = desk.installing.as_mut().filter(|now| (now.step, now.is_left) != (step, is_left))?;
            (installing.step, installing.is_left) = (step, is_left);
            installing.first = installing.first.or(is_left);
            Some(installing.clone())
        });
        if let Some(now) = now {
            self.log(&now.to_string());
            self.shared.host.hear(Event::Installing(now));
        }
    }

    fn cancelled(&self) -> Stopped {
        Stopped::Cancelled { has_half: !self.done.is_empty() }
    }

    /// Waits until there's something on the desk. `None` if there never is.
    fn wait<T>(&self, wait: Duration, mut look: impl FnMut(&Desk) -> Option<T>) -> Result<Option<T>, Stopped> {
        let until = Instant::now() + wait;
        let mut desk = self.shared.desk();
        loop {
            if desk.is_closing {
                return Err(Stopped::ServiceEnded);
            }
            if desk.installing.as_ref().is_none_or(|installing| installing.is_cancelled) {
                return Err(self.cancelled());
            }
            if let Some(found) = look(&desk) {
                return Ok(Some(found));
            }
            if Instant::now() >= until {
                return Ok(None);
            }
            desk = self.shared.wait(desk, until);
        }
    }

    /// The half with this serial as it is, once it's working and has said which firmware it has. `not` is one that it was
    /// before it started again.
    fn half(&self, serial: &str, not: Option<u64>, wait: Duration) -> Result<Option<Half>, Stopped> {
        self.wait(wait, |desk| {
            let seat = desk.seats.iter().find(|seat| seat.found.serial == serial && Some(seat.key) != not)?;
            let build = seat.builds[0].as_ref().filter(|_| seat.takes_install())?;
            let says_crc = seat.is_keyboard() || build.version >= PEDALS_SAY_CRC;
            (build.crc.is_some() || !says_crc).then(|| Half {
                key: seat.key,
                serial: serial.into(),
                other: seat.halves.as_ref().and_then(|halves| halves.other.clone()),
                is_left: build.is_left,
                builds: seat.builds.clone(),
            })
        })
    }

    /// What's in the way for the user to know: it's there, but doesn't work.
    fn trouble(&self, serial: &str) -> Option<String> {
        let desk = self.shared.desk();
        let seat = desk.seats.iter().find(|seat| seat.found.serial == serial)?;
        if let Stage::Trouble(why) = &seat.stage { Some(why.clone()) } else { None }
    }

    /// Has the thread for a keyboard's files do something, in its turn.
    fn have<T: Send + 'static>(
        &self,
        serial: &str,
        work: impl FnOnce(&mut Keeper) -> Result<T, Trouble> + Send + 'static,
    ) -> Result<T, String> {
        let (reply, replies) = channel();
        let work = move |keeper: &mut Keeper| {
            let result = work(keeper);
            let failed = result.as_ref().err().cloned();
            _ = reply.send(result.map_err(|why| why.to_string()));
            // a failure is the user's to know, and no reason for the thread to start again
            if failed == Some(Trouble::Gone) { Err(Trouble::Gone) } else { Ok(()) }
        };
        self.shared.give(|seat| seat.is_keyboard() && seat.found.serial == serial, Job::Do(Box::new(work)))?;
        replies.recv().unwrap_or_else(|_| Err("it was unplugged".into()))
    }

    fn memory(&self, serial: &str) -> Result<Memory, String> {
        self.have(serial, |keeper| {
            let (fields, bytes) = keeper.all_memory()?;
            Ok(Memory { fields, bytes })
        })
    }

    fn keyboard(&mut self, file: &[u8], record: &Record) -> Result<(), Stopped> {
        let timing = &self.shared.timing;
        let there = {
            let desk = self.shared.desk();
            desk.keyboard(&self.order.board).map(|seat| (seat.found.serial.clone(), seat.builds[1].clone()))
        };
        let (mut serial, other_had) = match there {
            Some(there) => there,
            None => match self.shared.unfinished(&self.order.board, &self.order.firmware) {
                Some(note) => (note.serial, None),
                None => return Err(Stopped::NotBegun("it isn't plugged in".into())),
            },
        };
        loop {
            self.this_half(&serial, file, record)?;
            self.done.push(serial.clone());
            // it takes a moment until they've met. With another link they may never do, but it also counts as another one
            // after changes that they can still talk with
            let is_same_link = other_had.as_ref().is_none_or(|other| other.link == record.link);
            // one that a try has left without firmware never does
            let is_there = |seat: &&Seat| seat.found.serial == serial;
            let is_without = self.shared.desk().seats.iter().find(is_there).is_some_and(|seat| {
                seat.unfinished.as_ref().is_some_and(|(crc, _)| *crc == record.crc) && seat.builds[1].is_none()
            });
            let until_met = match (is_without, is_same_link) {
                (true, _) => Duration::ZERO,
                (false, true) => timing.flash_back,
                (false, false) => timing.flash_meet,
            };
            let has_met = self.wait(until_met, |desk| {
                let seat = desk.seats.iter().find(is_there)?;
                let knows_other = seat.halves.as_ref().is_some_and(|halves| halves.other.is_some());
                seat.builds[1].as_ref()?.crc.filter(|_| knows_other || !seat.is_for_install)
            })?;
            let half = self.half(&serial, None, timing.flash_return)?;
            let Half { other, is_left, .. } = half.ok_or(Stopped::NotBack(None))?;
            if has_met == Some(record.crc) || other.as_ref().is_some_and(|other| self.done.contains(other)) {
                return self.is_ready(&serial);
            }
            self.step(Step::OtherHalf, Some(!is_left));
            match self.shared.write_other(|seat| seat.found.serial == serial, file.into(), record.clone()) {
                Ok(()) => return self.is_ready(&serial),
                Err(NotWritten::Checks(remarks)) if !remarks.iter().any(Remark::stops) => {
                    let why = remarks.iter().find_map(|remark| match remark {
                        Remark::ByCable(why) => Some(*why),
                        _ => None,
                    });
                    self.log(&format!("the USB cable has to be moved: {}", why.unwrap_or(ByCable::OtherIsSilent)));
                }
                Err(why) => return Err(Stopped::OtherHalf(why)),
            }
            let other = other.ok_or(Stopped::WhichOther)?;
            self.shared.change(|desk| desk.awaited = None);
            self.step(Step::MoveCable, Some(!is_left));
            let moved = self.wait(timing.flash_by_hand, |desk| {
                desk.seats.iter().any(|seat| seat.found.serial == other).then_some(())
            })?;
            moved.ok_or(Stopped::NotMoved)?;
            self.step(Step::Checking, Some(!is_left));
            serial = other;
        }
    }

    /// Both halves have it. It's done once the keyboard's files are read too, which it hadn't begun with. That's no part
    /// of the firmware, so nothing about it is a failure here.
    fn is_ready(&self, serial: &str) -> Result<(), Stopped> {
        self.log("both halves have it");
        self.shared.change(|desk| desk.awaited = None);
        let is_done = |seat: &&Seat| {
            seat.found.serial == serial
                && !seat.is_for_install
                && matches!(seat.stage, Stage::Ready | Stage::Trouble(_))
        };
        self.wait(self.shared.timing.flash_back, |desk| desk.seats.iter().find(is_done).map(|_| ()))?;
        Ok(())
    }

    /// Puts it on the half with this serial, which has the cable, if it isn't there yet.
    fn this_half(&self, serial: &str, file: &[u8], record: &Record) -> Result<(), Stopped> {
        let (timing, store) = (&self.shared.timing, &self.shared.store);
        let failed =
            |why: String| if self.done.is_empty() { Stopped::NotBegun(why) } else { Stopped::NotBack(Some(why)) };
        let earlier = store.flash_notes().into_iter().find(|note| note.serial == serial && note.crc == record.crc);
        let is_waiting = |note: &FlashNote| {
            let is_here = self.shared.desk().seats.iter().any(|seat| seat.found.serial == note.serial);
            !is_here && self.shared.drives.drives().drives.iter().any(|drive| is_its_own(drive, &note.serial))
        };
        let note = if let Some(note) = earlier.as_ref().filter(|note| is_waiting(note)) {
            // an earlier try got this far, and its settings are from before that
            let drive = self.drive(serial, None, note.is_left, &[])?;
            self.put(serial, None, drive, note.is_left, file)?;
            self.comes_back(serial, None, note.is_left, |build| build.crc == Some(record.crc))?;
            note.clone()
        } else {
            let half = self.half(serial, None, timing.flash_return)?;
            let half = half.ok_or_else(|| failed(self.trouble(serial).unwrap_or("it doesn't answer".into())))?;
            self.step(Step::Checking, Some(half.is_left));
            if half.builds[0].as_ref().and_then(|build| build.crc) == Some(record.crc) {
                let is_recent = |note: &FlashNote| {
                    SystemTime::now().duration_since(note.time).is_ok_and(|age| age < STILL_ITS_SETTINGS)
                };
                match earlier.filter(is_recent) {
                    Some(note) => note,
                    None => return Ok(()),
                }
            } else {
                self.write(&half, file, record)?
            }
        };
        self.settings(&note, record)?;
        self.shared.keep(store.forget_flash(serial));
        Ok(())
    }

    /// The checks, its settings, and then the firmware.
    fn write(&self, half: &Half, file: &[u8], record: &Record) -> Result<FlashNote, Stopped> {
        let serial = &half.serial;
        let memory = self.memory(serial).map_err(Stopped::NotBegun)?;
        let Has { builds, settings: [_, other] } =
            self.shared.builds_and_settings(half.key).ok_or(Stopped::NotBegun("it was unplugged".into()))?;
        let checked =
            check(file, Some(record), &Now { builds: &builds, settings: &memory.fields, other_settings: &other });
        let is_news = |remark: &Remark| {
            !matches!(remark, Remark::ByCable(_)) && (remark.stops() || !self.order.accepted.contains(remark))
        };
        let news: Vec<_> = checked.remarks.into_iter().filter(is_news).collect();
        if !news.is_empty() {
            return Err(Stopped::Checks(news));
        }
        let note = FlashNote {
            time: SystemTime::now(),
            board: self.order.board.clone(),
            serial: serial.clone(),
            is_left: half.is_left,
            crc: record.crc,
            fields: memory.fields,
            memory: memory.bytes,
        };
        let kept = self.shared.store.keep_flash(&note);
        kept.map_err(|why| Stopped::NotBegun(format!("its settings can't be kept on this computer ({why})")))?;

        let port = self.shared.drives.port_of(serial);
        let before = self.shared.drives.drives().drives;
        self.step(Step::Starting, Some(half.is_left));
        if let Err(why) = self.have(serial, |keeper| keeper.start_bootloader()) {
            self.log(&format!("the bootloader doesn't start by itself: {why}"));
            self.step(Step::ByHand, Some(half.is_left));
        }
        let drive = self.drive(serial, port, half.is_left, &before)?;
        self.put(serial, port, drive, half.is_left, file)?;
        self.comes_back(serial, Some(half.key), half.is_left, |build| build.crc == Some(record.crc))?;
        Ok(note)
    }

    /// This board's drive among those that are there. `before` are those that were there before it can have been.
    fn pick(&self, found: &Found, serial: &str, port: Option<u32>, before: &[Drive]) -> Option<Drive> {
        let (is_gone, others) = {
            let desk = self.shared.desk();
            let is_it = |seat: &&Seat| seat.found.serial == serial;
            let others = desk.seats.iter().filter(|seat| !seat.is_keyboard() && !is_it(seat)).count();
            (!desk.seats.iter().any(|seat| is_it(&seat)), others)
        };
        let is_new = |drive: &&Drive| !before.contains(drive);
        let on_port = |drive: &&Drive| port.is_some() && drive.port == port;
        if self.product() == Product::Keyboard {
            let its_own = found.drives.iter().find(|drive| is_its_own(drive, serial));
            let mut unnamed = found.drives.iter().filter(|drive| {
                is_gone
                    && drive.product == Product::Keyboard
                    && drive.serial.is_none()
                    && is_new(drive)
                    && on_port(drive)
            });
            return its_own.or_else(|| unnamed.next()).cloned();
        }
        // every RP2040's bootloader says the same of itself
        let all: Vec<_> =
            found.drives.iter().filter(|drive| drive.product == Product::Pedals && is_new(drive)).collect();
        match all[..] {
            _ if !is_gone => None,
            // it can be on another port after it was plugged in by hand
            [only] if others == 0 => Some(only.clone()),
            _ => all.into_iter().find(on_port).cloned(),
        }
    }

    fn product(&self) -> Product {
        if matches!(self.order.firmware, Firmware::Pedals(_)) { Product::Pedals } else { Product::Keyboard }
    }

    /// Waits for the board's drive.
    fn drive(&self, serial: &str, port: Option<u32>, is_left: bool, before: &[Drive]) -> Result<Drive, Stopped> {
        let timing = &self.shared.timing;
        let since = Instant::now();
        while since.elapsed() < timing.flash_by_hand {
            let found = self.shared.drives.drives();
            if let Some(drive) = self.pick(&found, serial, port, before) {
                // it may have been cancelled just now
                self.wait(Duration::ZERO, |_| Some(()))?;
                return Ok(drive);
            }
            if found.is_denied {
                self.step(Step::Denied, Some(is_left));
            } else if since.elapsed() > timing.flash_drive {
                self.step(Step::ByHand, Some(is_left));
            }
            self.wait(timing.look / 2, |_| None::<()>)?;
        }
        Err(Stopped::NoDrive)
    }

    /// Copies it. Whether it's there is only known once the board is back: the drive goes as soon as the bootloader has
    /// the last of it, which can look like a failure.
    fn put(
        &self,
        serial: &str,
        port: Option<u32>,
        mut drive: Drive,
        is_left: bool,
        file: &[u8],
    ) -> Result<(), Stopped> {
        self.step(Step::Copying, Some(is_left));
        for tries in 1.. {
            let (done, why) = match self.shared.drives.put(&drive, file) {
                Ok(()) => return Ok(()),
                Err(failed) => failed,
            };
            self.log(&format!("the copy ended after {done} of {} bytes: {why}", file.len()));
            if done > 0 {
                return Ok(());
            }
            self.wait(self.shared.timing.look, |_| None::<()>)?;
            match self.pick(&self.shared.drives.drives(), serial, port, &[]) {
                Some(again) if tries < TRIES => drive = again,
                _ => return Err(Stopped::NotCopied(why)),
            }
        }
        unreachable!("it gives up")
    }

    fn comes_back(
        &self,
        serial: &str,
        not: Option<u64>,
        is_left: bool,
        has_it: impl Fn(&Build) -> bool,
    ) -> Result<Half, Stopped> {
        let timing = &self.shared.timing;
        self.shared.change(|desk| desk.awaited = Some(serial.into()));
        self.step(Step::Returning, Some(is_left));
        if let Some(half) = self.half(serial, not, timing.flash_return)? {
            let has_it = half.builds[0].as_ref().is_some_and(has_it);
            return if has_it { Ok(half) } else { Err(Stopped::NotTaken) };
        }
        let drives = self.shared.drives.drives().drives;
        let is_there = self.product() == Product::Keyboard && drives.iter().any(|drive| is_its_own(drive, serial));
        Err(if is_there { Stopped::InBootloader } else { Stopped::NotBack(self.trouble(serial)) })
    }

    /// Sees to it that a half is set as it was, though its new firmware may have reset that.
    fn settings(&self, note: &FlashNote, record: &Record) -> Result<(), Stopped> {
        let serial = &note.serial;
        let failed = |why: String| Stopped::NotBack(Some(why));
        self.step(Step::Settings, Some(note.is_left));
        let plan = Plan::new(&note.fields, &record.settings);
        let wrong = plan.wrong(&note.memory, &self.memory(serial).map_err(failed)?.bytes);
        if wrong.is_empty() {
            return Ok(());
        }
        self.log(&format!("these settings are written back: {}", wrong.join(", ")));
        let writes = plan.expected(&note.memory).filter(|(field, _)| wrong.contains(&field.name));
        let writes: Vec<_> = writes.map(|(field, bytes)| (field.at, bytes.to_vec())).collect();
        let key = self.half(serial, None, Duration::ZERO)?.map(|half| half.key);
        self.have(serial, move |keeper| keeper.write_memory(&writes)).map_err(failed)?;
        // it goes by them once it has started again
        self.half(serial, key, self.shared.timing.flash_return)?.ok_or(Stopped::NotBack(None))?;
        let wrong = plan.wrong(&note.memory, &self.memory(serial).map_err(failed)?.bytes);
        if wrong.is_empty() { Ok(()) } else { Err(Stopped::Settings(wrong)) }
    }

    fn pedals(&mut self, build: &PedalsBuild) -> Result<(), Stopped> {
        let timing = &self.shared.timing;
        let mut serial = self.order.board.clone();
        let remarks = self.shared.look_over(&serial, &self.order.firmware).map_err(Stopped::NotBegun)?;
        let is_news = |remark: &Remark| remark.stops() || !self.order.accepted.contains(remark);
        let news: Vec<_> = remarks.into_iter().filter(is_news).collect();
        if !news.is_empty() {
            return Err(Stopped::Checks(news));
        }
        let were_there: Vec<_> = self.shared.desk().seats.iter().map(|seat| seat.found.serial.clone()).collect();
        loop {
            let half = self.half(&serial, None, timing.flash_return)?;
            let mut half = half.ok_or_else(|| match self.done.is_empty() {
                true => Stopped::NotBegun("they don't answer".into()),
                false => Stopped::NotMoved,
            })?;
            let has_it = |one: &Option<Build>| one.as_ref().is_some_and(|one| has_pedals_build(build, one));
            if !has_it(&half.builds[0]) {
                half = self.pedal(&half, build)?;
            }
            self.done.push(serial.clone());
            let is_done = |other: &String| self.done.contains(other);
            if has_it(&half.builds[1]) || half.other.as_ref().is_some_and(is_done) || self.done.len() == 2 {
                return Ok(());
            }
            self.step(Step::MoveCable, Some(!half.is_left));
            let is_other = |seat: &Seat| {
                let (it, is_left) = (&seat.found.serial, seat.builds[0].as_ref().map(|build| build.is_left));
                // two that haven't met this firmware yet don't know each other
                let is_theirs = half.other.as_ref() == Some(it) || half.other.is_none() && !were_there.contains(it);
                !seat.is_keyboard() && is_theirs && is_left == Some(!half.is_left)
            };
            let other = self.wait(timing.flash_by_hand, |desk| {
                desk.seats.iter().find(|seat| is_other(seat)).map(|seat| seat.found.serial.clone())
            })?;
            serial = other.ok_or(Stopped::NotMoved)?;
        }
    }

    fn pedal(&self, half: &Half, build: &PedalsBuild) -> Result<Half, Stopped> {
        let (serial, is_left) = (&half.serial, half.is_left);
        let port = self.shared.drives.port_of(serial);
        let before = self.shared.drives.drives().drives;
        self.step(Step::Starting, Some(is_left));
        if let Err(why) = self.shared.start_pedals_bootloader(half.key) {
            self.log(&format!("the bootloader doesn't start by itself: {why}"));
            self.step(Step::ByHand, Some(is_left));
        }
        let drive = self.drive(serial, port, is_left, &before)?;
        self.put(serial, port, drive, is_left, build.file(is_left))?;
        self.comes_back(serial, Some(half.key), is_left, |one| has_pedals_build(build, one) && one.is_left == is_left)
    }
}

impl Shared {
    fn start_pedals_bootloader(&self, key: u64) -> Result<(), String> {
        let (line, can) = {
            let mut desk = self.desk();
            let seat = desk.seat(key).ok_or("it was unplugged")?;
            let can = seat.ident.as_ref().is_some_and(|ident| ident.feature(Feature::FirmwareBoot) > 0);
            (seat.line.clone(), can)
        };
        if !can {
            return Err("their firmware is too old for that".into());
        }
        self.change(|desk| desk.restarts(key, Instant::now() + self.timing.flash_by_hand, Stage::Flashing));
        let refused = match need(&line, self.timing.answer, start_bootloader(line.number())) {
            Ok(reply) if restarts(&reply) => return Ok(()),
            Err(Trouble::Gone) => return Ok(()),
            Ok(_) => "they refuse".into(),
            Err(why) => why.to_string(),
        };
        self.set_stage(key, Stage::Ready);
        Err(refused)
    }

    /// Has a keyboard write its other half's firmware, and waits until that's back with it.
    pub fn write_other(&self, is_it: impl Fn(&Seat) -> bool, file: Vec<u8>, record: Record) -> Result<(), NotWritten> {
        let (reply, replies) = channel();
        self.give(is_it, Job::WriteOther(OtherHalf { file, record, reply })).map_err(NotWritten::NotBegun)?;
        replies.recv().unwrap_or_else(|_| Err(NotWritten::NotBegun("it was unplugged".into())))
    }

    /// Gives a job to the thread for a keyboard's files, if it can take one now.
    pub fn give(&self, is_it: impl Fn(&Seat) -> bool, job: Job) -> Result<(), String> {
        const NOT_THERE: &str = "it isn't plugged in";
        let desk = self.desk();
        if desk.is_closing {
            return Err("the service is stopping".into());
        }
        let seat = desk.keyboards().find(|seat| is_it(seat)).ok_or(NOT_THERE)?;
        match &seat.stage {
            Stage::Ready => {}
            Stage::Loading if seat.takes_install() && !matches!(job, Job::Save(_)) => {}
            Stage::Starting | Stage::Loading | Stage::Restarting => return Err("it's still starting".into()),
            Stage::WritingOther => return Err("it's writing its other half's firmware".into()),
            Stage::Flashing => return Err("it's getting its firmware".into()),
            Stage::Trouble(why) => return Err(why.clone()),
        }
        seat.jobs.as_ref().and_then(|jobs| jobs.send(job).ok()).ok_or_else(|| NOT_THERE.into())
    }
}
