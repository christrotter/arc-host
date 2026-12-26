//! Writes the firmware of a keyboard's other half through the cable between them. The keyboard does the work
//! (`wire::other_half`); this gives it the image, follows it, and looks whether the half came back with it.
//!
//! It's only for a build that the half with the USB cable has already, and only if nothing is in its way: the checks are
//! made here, right before, whatever the app thought.

use std::fmt::{self, Display};
use std::sync::mpsc::Sender;
use std::time::Instant;

use flash::{Now, Record, Remark, check};
use wire::other_half::{Failure, IMAGE_FILE, Left, News, Step, flash_other, image_file, read_news};
use wire::packet::crc32;

use crate::desk::{Event, Level, Stage, Tag};
use crate::install::Has;
use crate::keyboard::Keeper;
use crate::start::{Trouble, while_it};

/// A build for the other half, and who wants to hear how it went.
pub struct OtherHalf {
    pub file: Vec<u8>,
    pub record: Record,
    pub reply: Sender<Result<(), NotWritten>>,
}

/// Why the other half doesn't have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotWritten {
    /// it wasn't begun, and nothing has changed
    NotBegun(String),
    /// the checks are against it
    Checks(Vec<Remark>),
    /// the keyboard was at it
    Failed { why: String, left: Left },
    /// all of it is written, but the half hasn't come back with it
    NotBack,
}

fn words(why: Failure) -> String {
    match why {
        Failure::Busy => "it's at it already".into(),
        Failure::Image => "the firmware didn't get to the keyboard whole".into(),
        Failure::NoAnswer => "the other half's bootloader doesn't answer".into(),
        Failure::OtherChip => "the other half isn't one that can be written like this".into(),
        Failure::Erase => "the other half couldn't be erased".into(),
        Failure::Write => "writing to the other half failed".into(),
        Failure::ReadBack => "the other half has something else than what was written to it".into(),
        Failure::Start => "the other half couldn't be started".into(),
        Failure::Unknown(number) => format!("the keyboard says {number}, which this version doesn't know"),
    }
}

/// It comes after what the half with the cable has.
impl Display for NotWritten {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotWritten::NotBegun(why) => write!(f, "Nothing was written to the other half: {why}. Try again."),
            NotWritten::Checks(remarks) => {
                write!(f, "Nothing was written to the other half:")?;
                remarks.iter().try_for_each(|remark| write!(f, " {remark}"))
            }
            NotWritten::Failed { why, left: Left::AsItWas } => {
                write!(f, "The other half still has the firmware that it had: {why}. Try again.")
            }
            NotWritten::Failed { why, left: Left::Waiting } => write!(
                f,
                "The other half still has the firmware that it had, but waits in its bootloader: {why}. Unplug the USB \
                 cable, plug it in again, and try again."
            ),
            NotWritten::Failed { why, left: Left::Without } => {
                write!(f, "The other half has no firmware that works now: {why}. Leave the USB cable in and try again.")
            }
            NotWritten::NotBack => write!(
                f,
                "All of the other half's firmware is written, but it hasn't come back. Unplug the USB cable and plug it \
                 in again."
            ),
        }
    }
}

impl Keeper<'_> {
    pub fn write_other(&mut self, OtherHalf { file, record, reply }: OtherHalf) -> Result<(), Trouble> {
        let result = self.try_to_write_other(&file, &record);
        let was_at_it = matches!(&result, Ok(Err(NotWritten::Failed { .. } | NotWritten::NotBack)) | Ok(Ok(())));
        if was_at_it {
            // unless it's gone by now
            self.shared.set_stage(self.key, Stage::Ready);
        }
        let (answer, result) = match result {
            Ok(answer) => (answer, Ok(())),
            Err(why) => (Err(NotWritten::NotBegun(why.to_string())), Err(why)),
        };
        match &answer {
            Ok(()) => self.log(Level::Info, &[Tag::Firmware], "the other half has the new firmware"),
            Err(why) => {
                self.log(Level::Error, &[Tag::Firmware], &format!("the other half's firmware wasn't written: {why:?}"))
            }
        }
        _ = reply.send(answer);
        result
    }

    /// A [`Trouble`] is only for what fails before the other half is touched.
    fn try_to_write_other(&mut self, file: &[u8], record: &Record) -> Result<Result<(), NotWritten>, Trouble> {
        self.ask_builds()?;
        let Has { mut builds, settings: [settings, mut other_settings] } =
            self.shared.builds_and_settings(self.key).ok_or(Trouble::Gone)?;
        if let Some((_, before)) = self.unfinished.as_ref().filter(|(crc, _)| builds[1].is_none() && *crc == record.crc)
        {
            let lists = &self.shared.desk().settings_lists;
            other_settings = before.crc.and_then(|crc| lists.get(&crc)).cloned().unwrap_or_default();
            builds[1] = Some(before.clone());
        }
        if builds[0].as_ref().and_then(|build| build.crc) != Some(record.crc) {
            return Ok(Err(NotWritten::NotBegun("the half with the cable has to have it first".into())));
        }
        let now = Now { builds: &builds, settings: &settings, other_settings: &other_settings };
        let checked = check(file, Some(record), &now);
        let build = match &checked.build {
            Some(build) if checked.is_by_link() => build,
            _ => return Ok(Err(NotWritten::Checks(checked.remarks))),
        };

        let image = image_file(build);
        let has = self.files.meta(IMAGE_FILE, 0)?.map(|meta| (meta.size as usize, meta.crc));
        // it's still there if this is another try
        if has != Some((image.len(), crc32(&image))) {
            let moved = std::cell::Cell::new(0);
            let written = self.files.write(IMAGE_FILE, &image, &|bytes| {
                moved.set((moved.get() + bytes).min(image.len()));
                self.tell(None, moved.get(), image.len());
            });
            while_it("put the firmware on the keyboard", written)?;
        }
        self.unfinished = builds[1].clone().map(|other| (record.crc, other));
        let result = self.follow(record.crc);
        if result.is_ok() {
            self.unfinished = None;
        }
        // it's kept for another try as long as the other half hasn't got it
        if result.is_ok()
            && let Err(why) = self.files.delete(IMAGE_FILE)
        {
            self.log(Level::Info, &[Tag::Firmware], &format!("the firmware's file is still on the keyboard: {why}"));
        }
        Ok(result)
    }

    /// Has the keyboard do it, and waits until the other half is back.
    fn follow(&mut self, crc: u32) -> Result<(), NotWritten> {
        let id = self.line.number();
        self.shared.set_stage(self.key, Stage::WritingOther);
        self.log(Level::Info, &[Tag::Firmware], "the keyboard writes the other half's firmware");
        let mut last = Step::Checking;
        let stopped = |step: Step, why: &str| {
            let left = match step {
                Step::Checking => Left::AsItWas,
                Step::Reaching => Left::Waiting,
                _ => Left::Without,
            };
            NotWritten::Failed { why: why.into(), left }
        };
        let is_last = |news: &News| !matches!(news, News::Under { .. });
        let read = move |packet: &_| read_news(packet, id);
        let ended = self.line.follow(&flash_other(id), self.shared.timing.flash_news, read, is_last, |news| {
            if let News::Under { step, done, of } = news {
                last = *step;
                self.tell(Some(*step), *done as usize, *of as usize);
            }
        });
        match ended {
            Ok(Some(News::Failed { why, left })) => return Err(NotWritten::Failed { why: words(why), left }),
            Ok(Some(_)) => {}
            Ok(None) => return Err(stopped(last, "the keyboard doesn't say any more how far it is")),
            Err(_) => return Err(stopped(last, "the cable was pulled out")),
        }
        let until = Instant::now() + self.shared.timing.flash_back;
        while Instant::now() < until {
            if self.ask_builds().is_err() {
                break;
            }
            let has = self.shared.desk().seat(self.key).and_then(|seat| seat.builds[1].as_ref()?.crc);
            if has == Some(crc) {
                return Ok(());
            }
            if self.shared.pause(self.key, self.line, self.shared.timing.flash_back / 60).is_err() {
                break;
            }
        }
        Err(NotWritten::NotBack)
    }

    /// `step` is `None` while the image goes to the keyboard.
    fn tell(&self, step: Option<Step>, done: usize, of: usize) {
        if let Some(board) = self.id() {
            self.shared.host.hear(Event::WritingOther { board, step, done, of });
        }
    }
}
