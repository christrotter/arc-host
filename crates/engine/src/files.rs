//! The files on a keyboard. One request goes at a time, and it's safe to send one again: the keyboard doesn't do it
//! twice.

use std::cell::Cell;
use std::fmt;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wire::packet::{Packet, crc32};
use wire::storage::{Info, Meta, PER_PACKET, Refused, Request, next_offset, read_bytes, read_info, read_meta, refused};

use crate::Timing;
use crate::line::{Line, seed};
use crate::usb::Gone;

/// How often a file is moved again from its start, if something came between.
const TRIES: u32 = 3;
const WHILE_BUSY: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Gone,
    NoAnswer,
    Refused(Refused),
    /// what came isn't what the keyboard says it has
    Damaged,
}

impl From<Gone> for Error {
    fn from(_: Gone) -> Error {
        Error::Gone
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Error::Gone => "it was unplugged",
            Error::NoAnswer => "it didn't answer",
            Error::Damaged => "the file came over damaged",
            Error::Refused(Refused::NotFound) => "it has no such file",
            Error::Refused(Refused::NoSpace) => "it has no room left",
            Error::Refused(Refused::NoStorage) => "its storage isn't there",
            Error::Refused(Refused::IoError) => "its storage has a fault",
            Error::Refused(why) => return write!(f, "it refused: {why:?}"),
        })
    }
}

type Result<T> = std::result::Result<T, Error>;

pub struct Files<'a> {
    line: &'a Line,
    timing: &'a Timing,
    /// for the files that this writes
    writer: String,
    number: Cell<u8>,
    /// when the next request can go
    next: Cell<Instant>,
}

/// `None` for a file that isn't there.
fn if_there<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(it) => Ok(Some(it)),
        Err(Error::Refused(Refused::NotFound)) => Ok(None),
        Err(why) => Err(why),
    }
}

impl<'a> Files<'a> {
    pub fn new(line: &'a Line, timing: &'a Timing, writer: String) -> Files<'a> {
        Files { line, timing, writer, number: Cell::new(seed() as u8), next: Cell::new(Instant::now()) }
    }

    /// Sends a request, again if there's no answer, and gives the reply whatever it says.
    fn send(&self, request: &Request) -> Result<Packet> {
        self.number.set(self.number.get().wrapping_add(1));
        let packet = request.packet(self.number.get());
        let until = Instant::now() + self.timing.file_answer;
        while Instant::now() < until {
            self.line.works();
            // even a sleep of nothing gives other programs a turn, and on a busy Windows that's 16 ms
            if let Some(early) = self.next.get().checked_duration_since(Instant::now()).filter(|early| !early.is_zero())
            {
                sleep(early);
            }
            self.next.set(Instant::now() + self.timing.file_pace);
            let is_answer = move |reply: &Packet| (reply[2..5] == packet[2..5]).then_some(*reply);
            match self.line.ask(&[packet], self.timing.answer, is_answer)? {
                Some(reply) if refused(&reply) == Err(Refused::Busy) => sleep(WHILE_BUSY),
                Some(reply) => return Ok(reply),
                None => {}
            }
        }
        Err(Error::NoAnswer)
    }

    fn ask(&self, request: &Request) -> Result<Packet> {
        let reply = self.send(request)?;
        refused(&reply).map(|()| reply).map_err(Error::Refused)
    }

    pub fn info(&self) -> Result<Info> {
        self.ask(&Request::Info).map(|reply| read_info(&reply))
    }

    /// `version` 0 is the file as it is, and 1-5 the ones before it.
    pub fn meta(&self, name: &str, version: u8) -> Result<Option<Meta>> {
        if_there(self.ask(&Request::Meta { name, version }).map(|reply| read_meta(&reply)))
    }

    /// A file whose size and crc are known. `moved` hears about each piece.
    pub fn read(&self, name: &str, version: u8, meta: &Meta, moved: &dyn Fn(usize)) -> Result<Vec<u8>> {
        for _ in 0..TRIES {
            let mut bytes = Vec::with_capacity(meta.size as usize);
            loop {
                let reply = self.ask(&Request::Read { name, version, offset: bytes.len() as u32 })?;
                let piece = read_bytes(&reply);
                if piece.is_empty() || bytes.len() > meta.size as usize {
                    break;
                }
                bytes.extend(piece);
                moved(piece.len());
            }
            if bytes.len() == meta.size as usize && crc32(&bytes) == meta.crc {
                return Ok(bytes);
            }
        }
        Err(Error::Damaged)
    }

    /// Replaces a file, all of it at once: until the end the keyboard has the old one.
    pub fn write(&self, name: &str, bytes: &[u8], moved: &dyn Fn(usize)) -> Result<()> {
        let (size, crc) = (bytes.len() as u32, crc32(bytes));
        let mtime = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as u32);
        let mut result = Err(Error::Damaged);
        for _ in 0..TRIES {
            self.ask(&Request::Begin { name, size })?;
            result = self.send_pieces(bytes, moved);
            if result.is_ok() {
                let commit = Request::Commit { size, crc, mtime, writer: &self.writer };
                result = match self.ask(&commit) {
                    Ok(_) => return Ok(()),
                    // it can be done even so
                    Err(why) if why != Error::Gone && self.has(name, size, crc)? => return Ok(()),
                    Err(why) => Err(why),
                };
            }
            // another program's file came between, or a piece got lost: from the start
            let is_mixed_up = |why| matches!(why, Refused::OutOfOrder | Refused::Size | Refused::Checksum);
            if !matches!(result, Err(Error::Refused(why)) if is_mixed_up(why)) {
                break;
            }
        }
        result
    }

    fn send_pieces(&self, bytes: &[u8], moved: &dyn Fn(usize)) -> Result<()> {
        for (piece, at) in bytes.chunks(PER_PACKET).zip((0..).step_by(PER_PACKET)) {
            let reply = self.ask(&Request::Data { offset: at, bytes: piece })?;
            if next_offset(&reply) != at + piece.len() as u32 {
                return Err(Error::Refused(Refused::OutOfOrder));
            }
            moved(piece.len());
        }
        Ok(())
    }

    fn has(&self, name: &str, size: u32, crc: u32) -> Result<bool> {
        Ok(self.meta(name, 0)?.is_some_and(|meta| (meta.size, meta.crc) == (size, crc)))
    }

    /// Whether there was one.
    pub fn delete(&self, name: &str) -> Result<bool> {
        if_there(self.ask(&Request::Delete { name })).map(|reply| reply.is_some())
    }

    /// The bar on the keyboard's fins, for this many bytes to it and from it.
    pub fn show_bar(&self, push: usize, pull: usize) -> Result<()> {
        self.ask(&Request::SyncBegin { push: push as u32, pull: pull as u32 }).map(|_| ())
    }

    pub fn end_bar(&self, is_ok: bool) -> Result<()> {
        self.ask(&Request::SyncEnd { is_ok }).map(|_| ())
    }
}
