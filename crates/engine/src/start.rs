//! What every board is asked first: who it is, and what its own keycodes are.

use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, Instant};

use wire::firmware::{Field, Halves, ask_build, ask_halves, read_build, read_halves};
use wire::ident::{self, Ident};
use wire::packet::{Packet, read_keycode};

use crate::Timing;
use crate::desk::{Level, Shared, Stage, Tag};
use crate::files;
use crate::line::Line;
use crate::usb::Gone;

/// Why a board's thread can't go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    Gone,
    /// it's tried again from the start in a while
    Failed(String),
}

impl From<Gone> for Trouble {
    fn from(_: Gone) -> Trouble {
        Trouble::Gone
    }
}

impl From<files::Error> for Trouble {
    fn from(error: files::Error) -> Trouble {
        match error {
            files::Error::Gone => Trouble::Gone,
            other => Trouble::Failed(other.to_string()),
        }
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Trouble::Gone => write!(f, "{}", files::Error::Gone),
            Trouble::Failed(why) => f.write_str(why),
        }
    }
}

/// Starts a board's work again after it failed, twice as long later each time.
pub struct Again {
    wait: Duration,
    said: Option<String>,
    since: Instant,
}

impl Again {
    pub fn new(timing: &Timing) -> Again {
        Again { wait: timing.retry, said: None, since: Instant::now() }
    }

    /// Says so, but not the same again and again.
    pub fn failed(&mut self, shared: &Shared, key: u64, why: &str) {
        if self.since.elapsed() > 2 * shared.timing.retry_at_most {
            // it had worked for a while
            self.wait = shared.timing.retry;
        }
        shared.set_stage(key, Stage::Trouble(why.into()));
        if self.said.as_deref() != Some(why) {
            let id = shared.desk().seat(key).and_then(|seat| seat.id().map(String::from));
            shared.log(id.as_deref(), Level::Warning, &[Tag::Boards], why);
            self.said = Some(why.into());
        }
    }

    pub fn wait(&mut self, shared: &Shared, key: u64, line: &Line) -> Result<(), Gone> {
        shared.pause(key, line, self.wait)?;
        self.wait = (self.wait * 2).min(shared.timing.retry_at_most);
        self.since = Instant::now();
        Ok(())
    }
}

pub fn too_old(ident: &Ident) -> Trouble {
    let [major, minor, _] = ident.product.oldest();
    Trouble::Failed(format!("the firmware is older than {major}.{minor}, so this app can't use it"))
}

/// Says what was being done, for a failure.
pub fn while_it<T>(what: &str, result: Result<T, impl Into<Trouble>>) -> Result<T, Trouble> {
    result.map_err(|why| match why.into() {
        Trouble::Gone => Trouble::Gone,
        Trouble::Failed(why) => Trouble::Failed(format!("couldn't {what}: {why}")),
    })
}

impl Shared {
    /// Lets a board's thread wait. Fails if the board goes away meanwhile, or the engine stops.
    pub fn pause(&self, key: u64, line: &Line, wait: Duration) -> Result<(), Gone> {
        let until = Instant::now() + wait;
        let mut desk = self.desk();
        loop {
            line.works();
            if desk.is_closing || desk.seat(key).is_none() {
                return Err(Gone);
            }
            let now = Instant::now();
            if now >= until {
                return Ok(());
            }
            desk = self.wait(desk, until.min(now + self.timing.stuck / 2));
        }
    }

    /// Asks a board who it is until it says so, which can take a while after it's plugged in.
    pub fn greet(&self, key: u64, line: &Line) -> Result<Ident, Gone> {
        for tries in 0.. {
            let id = line.number();
            let reply = line.request(&[ident::ask(id)], self.timing.answer)?;
            if let Some(ident) = reply.and_then(|reply| Ident::read(&reply, id)) {
                self.change(|desk| {
                    if let Some(seat) = desk.seat(key) {
                        seat.ident = Some(ident.clone());
                        seat.stage = Stage::Loading;
                    }
                });
                return Ok(ident);
            }
            if tries == 3 {
                let text = "it doesn't say who it is";
                self.set_stage(key, Stage::Trouble(text.into()));
                self.log(None, Level::Warning, &[Tag::Boards], format!("a board is plugged in, but {text}"));
            }
            self.pause(key, line, if tries < 3 { Duration::ZERO } else { self.timing.check })?;
        }
        unreachable!("it asks for ever")
    }

    pub fn set_stage(&self, key: u64, stage: Stage) {
        self.change(|desk| {
            if let Some(seat) = desk.seat(key) {
                seat.stage = stage;
            }
        });
    }
}

/// Sends a request and gives its reply.
pub fn need(line: &Line, wait: Duration, request: Packet) -> Result<Packet, Trouble> {
    line.request(&[request], wait)?.ok_or_else(|| files::Error::NoAnswer.into())
}

/// The keyboard's halves. One that doesn't know its own chip is known by its USB serial.
pub fn halves(line: &Line, wait: Duration, serial: &str, is_left: bool) -> Result<Halves, Trouble> {
    let id = line.number();
    let reply = need(line, wait, ask_halves(id))?;
    let unknown = || Halves { this: serial.into(), other: None, this_is_left: is_left };
    Ok(read_halves(&reply, id).unwrap_or_else(unknown))
}

/// Which firmware a board's halves have. The other one says so in its own time, and can be flashed by itself.
/// `fields` are where the one that's asked has its settings, for when nobody can ask that firmware any more: once it's only
/// on the other half.
pub fn ask_builds(shared: &Shared, key: u64, line: &Line, fields: &[Field]) -> Result<(), Trouble> {
    let ask = |is_other| need(line, shared.timing.answer, ask_build(is_other, line.number()));
    let builds = [read_build(&ask(false)?), read_build(&ask(true)?)];
    let is_new = shared.desk().seat(key).is_some_and(|seat| seat.builds != builds);
    if is_new {
        shared.change(|desk| {
            if let Some(crc) = builds[0].as_ref().and_then(|build| build.crc).filter(|_| !fields.is_empty()) {
                desk.settings_lists.entry(crc).or_insert_with(|| fields.into());
            }
            if let Some(seat) = desk.seat(key) {
                seat.builds = builds;
            }
        });
    }
    Ok(())
}

/// A board's own keycodes, by the request for one of them.
pub fn own_keycodes(line: &Line, wait: Duration, ask: fn(u8, u16) -> Packet) -> Result<BTreeMap<String, u16>, Trouble> {
    let mut all = BTreeMap::new();
    for index in 0..=u8::MAX {
        let (count, name, number) = read_keycode(&need(line, wait, ask(index, line.number()))?);
        if index >= count {
            break;
        }
        all.insert(name, number);
    }
    Ok(all)
}
