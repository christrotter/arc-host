//! `_FILES` (`0x0C`): the files on the keyboard. One request goes at a time, and each has a reply. One that's sent again
//! with the same id isn't done twice, so when a reply doesn't come it's always safe to ask again. In the firmware's
//! `keyboard-files.md`.

use crate::packet::{Kind, Packet, packet, text, u16_at, u32_at};

/// The most characters in a file's name.
pub const MAX_NAME: usize = 21;
const MAX_WRITER: usize = 8;
/// The most of a file's bytes in one packet.
pub const PER_PACKET: usize = 22;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request<'a> {
    Info,
    /// a file's name, by its place among them
    List(u8),
    /// `version` 0 is the file as it is, and 1-5 the ones before it
    Meta {
        name: &'a str,
        version: u8,
    },
    /// starts a file. The one that's there stays until the commit
    Begin {
        name: &'a str,
        size: u32,
    },
    /// at most [`PER_PACKET`]
    Data {
        offset: u32,
        bytes: &'a [u8],
    },
    /// `mtime` is in seconds since 1970, and `writer` the computer's name, of which there's room for the first 8 bytes
    Commit {
        size: u32,
        crc: u32,
        mtime: u32,
        writer: &'a str,
    },
    Abort,
    Read {
        name: &'a str,
        version: u8,
        offset: u32,
    },
    Delete {
        name: &'a str,
    },
    /// how many bytes a sync will move, for the progress bar on the keyboard's fins
    SyncBegin {
        push: u32,
        pull: u32,
    },
    SyncEnd {
        is_ok: bool,
    },
}

impl Request<'_> {
    fn number(&self) -> u8 {
        match self {
            Request::Info => 1,
            Request::List(_) => 2,
            Request::Meta { .. } => 3,
            Request::Begin { .. } => 4,
            Request::Data { .. } => 5,
            Request::Commit { .. } => 6,
            Request::Abort => 7,
            Request::Read { .. } => 8,
            Request::Delete { .. } => 9,
            Request::SyncBegin { .. } => 11,
            Request::SyncEnd { .. } => 12,
        }
    }

    /// `id` is another one for each request, but the same when it's sent again.
    pub fn packet(&self, id: u8) -> Packet {
        let mut p = packet(Kind::Files, self.number(), u16::from_be_bytes([id, 0]), &[]);
        let mut put = |at: usize, bytes: &[u8]| p[at..at + bytes.len()].copy_from_slice(bytes);
        match self {
            Request::Info | Request::Abort => {}
            Request::List(index) => put(6, &[*index]),
            Request::Meta { name, version } => {
                put(9, &[*version]);
                put(10, name.as_bytes());
            }
            Request::Begin { name, size } => {
                put(6, &size.to_be_bytes());
                put(10, name.as_bytes());
            }
            Request::Data { offset, bytes } => {
                put(6, &offset.to_be_bytes()[1..]);
                put(9, &[bytes.len() as u8]);
                put(10, bytes);
            }
            Request::Commit { size, crc, mtime, writer } => {
                put(6, &[*size, *crc, *mtime].map(u32::to_be_bytes).concat());
                put(18, &writer.as_bytes()[..writer.len().min(MAX_WRITER)]);
            }
            Request::Read { name, version, offset } => {
                put(6, &offset.to_be_bytes()[1..]);
                put(9, &[*version]);
                put(10, name.as_bytes());
            }
            Request::Delete { name } => put(10, name.as_bytes()),
            Request::SyncBegin { push, pull } => put(6, &[*push, *pull].map(u32::to_be_bytes).concat()),
            Request::SyncEnd { is_ok } => put(6, &[u8::from(!is_ok)]),
        }
        p
    }

    /// Whether a packet from the keyboard answers this.
    pub fn is_answered(&self, id: u8, reply: &Packet) -> bool {
        reply[2..5] == [Kind::Files as u8, self.number(), id]
    }
}

/// Why the keyboard didn't do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NotFound,
    /// it's still doing the one before: ask again
    Busy,
    BadRequest,
    IoError,
    NoStorage,
    /// what came isn't what the commit says
    Checksum,
    Size,
    /// it waits for another place in the file, which [`next_offset`] gives
    OutOfOrder,
    NoSpace,
    Unknown(u8),
}

pub fn refused(reply: &Packet) -> Result<(), Refused> {
    use Refused::*;
    let all = [NotFound, Busy, BadRequest, IoError, NoStorage, Checksum, Size, OutOfOrder, NoSpace];
    match reply[5] {
        0 => Ok(()),
        status => Err(all.get(status as usize - 1).copied().unwrap_or(Unknown(status))),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    /// whether it can be used now. If not it's still starting, unless it has failed
    pub is_ready: bool,
    pub has_failed: bool,
    pub used_kb: u16,
    pub total_kb: u16,
}

pub fn read_info(reply: &Packet) -> Info {
    let (is_ready, has_failed) = (matches!(reply[7], 3 | 4), matches!(reply[7], 0 | 5));
    Info { is_ready, has_failed, used_kb: u16_at(reply, 12), total_kb: u16_at(reply, 14) }
}

/// How many files there are, and this one's name.
pub fn read_list(reply: &Packet) -> (u8, String) {
    (reply[7], text(&reply[10..]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meta {
    pub size: u32,
    pub crc: u32,
    pub mtime: u32,
    /// counts every file's commits together
    pub generation: u32,
    pub writer: String,
}

pub fn read_meta(reply: &Packet) -> Meta {
    let [size, crc, mtime, generation] = [6, 10, 14, 18].map(|at| u32_at(reply, at));
    Meta { size, crc, mtime, generation, writer: text(&reply[22..30]) }
}

/// Where the keyboard wants the next piece from, in the reply to one.
pub fn next_offset(reply: &Packet) -> u32 {
    u32_at(reply, 5) & 0x00FF_FFFF
}

/// The file's new generation, in the reply to a commit.
pub fn new_generation(reply: &Packet) -> u32 {
    u32_at(reply, 6)
}

/// A piece of a file, in the reply to a read. It's empty at the end.
pub fn read_bytes(reply: &Packet) -> &[u8] {
    &reply[10..10 + (reply[9] as usize).min(PER_PACKET)]
}
