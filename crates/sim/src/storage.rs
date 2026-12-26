//! The files on a pretend keyboard, as its `storage_files.c` keeps them.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use wire::packet::{Packet, crc32, text, u32_at};

const VERSIONS: usize = 5;
const MAX_NAME: usize = 21;
const PER_PACKET: usize = 22;
/// An open write is dropped after this long without a packet.
const FORGOTTEN: Duration = Duration::from_secs(10);

// what's asked
const LIST: u8 = 2;
const META: u8 = 3;
const BEGIN: u8 = 4;
const DATA: u8 = 5;
const COMMIT: u8 = 6;
const ABORT: u8 = 7;
const READ: u8 = 8;
const DELETE: u8 = 9;
// and how it went
const NOT_FOUND: u8 = 1;
const BAD_REQUEST: u8 = 3;
pub const NO_STORAGE: u8 = 5;
const BAD_CRC: u8 = 6;
const BAD_SIZE: u8 = 7;
const OUT_OF_ORDER: u8 = 8;
const NO_SPACE: u8 = 9;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct File {
    pub bytes: Vec<u8>,
    pub crc: u32,
    mtime: u32,
    generation: u32,
    writer: Vec<u8>,
}

/// What's on the chip, which a power cut leaves as it is.
#[derive(Clone, Debug, Default)]
pub struct Storage {
    /// by name, the newest first
    files: BTreeMap<String, Vec<File>>,
    generation: u32,
    /// the most bytes that it takes in all
    pub room: Option<usize>,
}

/// A file that's coming in.
struct Open {
    name: String,
    size: usize,
    bytes: Vec<u8>,
    last: Instant,
}

/// What's going on with the files, which a power cut ends.
#[derive(Default)]
pub struct Desk {
    open: Option<Open>,
}

fn number(bytes: &[u8]) -> usize {
    bytes.iter().fold(0, |all, byte| all << 8 | *byte as usize)
}

fn name_of(request: &Packet) -> Result<String, u8> {
    let name = text(&request[10..]);
    let is_ours = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let fits = (1..=MAX_NAME).contains(&name.len()) && name.chars().all(is_ours) && !name.starts_with('.');
    if fits { Ok(name) } else { Err(BAD_REQUEST) }
}

impl Storage {
    pub fn get(&self, name: &str) -> Option<&File> {
        self.files.get(name)?.first()
    }

    /// All that it has of a file, the newest first.
    pub fn versions(&self, name: &str) -> impl Iterator<Item = &File> {
        self.files.get(name).into_iter().flatten()
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.get(name).map(|file| str::from_utf8(&file.bytes).expect("it's text"))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub fn put(&mut self, name: &str, bytes: Vec<u8>, mtime: u32, writer: &[u8]) {
        self.generation += 1;
        let crc = crc32(&bytes);
        let versions = self.files.entry(name.into()).or_default();
        versions.insert(0, File { bytes, crc, mtime, generation: self.generation, writer: writer.into() });
        versions.truncate(VERSIONS + 1);
    }

    pub fn delete(&mut self, name: &str) -> bool {
        self.files.remove(name).is_some()
    }

    fn used(&self) -> usize {
        self.files.values().flatten().map(|file| file.bytes.len()).sum()
    }

    pub fn used_kb(&self) -> u16 {
        self.used().div_ceil(1024) as u16
    }
}

impl Desk {
    /// Does what a request asks. Fills the reply in from its sixth byte on, or gives why not, and which file changed.
    pub fn answer(
        &mut self,
        storage: &mut Storage,
        request: &Packet,
        reply: &mut Packet,
        now: Instant,
    ) -> Result<Option<String>, u8> {
        self.open.take_if(|open| now - open.last > FORGOTTEN);
        let mut put = |at: usize, bytes: &[u8]| reply[at..at + bytes.len()].copy_from_slice(bytes);
        let version = |storage: &Storage| -> Result<File, u8> {
            let versions = storage.files.get(&name_of(request)?).ok_or(NOT_FOUND)?;
            match request[9] as usize {
                at if at > VERSIONS => Err(BAD_REQUEST),
                at => versions.get(at).cloned().ok_or(NOT_FOUND),
            }
        };
        match request[3] {
            LIST => {
                put(6, &[request[6], storage.files.len() as u8]);
                if let Some(name) = storage.names().nth(request[6] as usize) {
                    put(10, name.as_bytes());
                }
            }
            META => {
                let file = version(storage)?;
                let numbers = [file.bytes.len() as u32, file.crc, file.mtime, file.generation];
                put(6, &numbers.map(u32::to_be_bytes).concat());
                put(22, &file.writer);
            }
            BEGIN => {
                let (name, size) = (name_of(request)?, u32_at(request, 6) as usize);
                self.open = Some(Open { name, size, bytes: Vec::new(), last: now });
            }
            DATA => {
                let open = self.open.as_mut().ok_or(OUT_OF_ORDER)?;
                let (offset, count) = (number(&request[6..9]), request[9] as usize);
                open.last = now;
                let mut status = Ok(());
                if !(1..=PER_PACKET).contains(&count) {
                    status = Err(BAD_REQUEST);
                } else if offset == open.bytes.len() {
                    if offset + count > open.size {
                        status = Err(BAD_SIZE);
                    } else if storage.room.is_some_and(|room| storage.used() + offset + count > room) {
                        self.open = None;
                        return Err(NO_SPACE);
                    } else {
                        open.bytes.extend(&request[10..10 + count]);
                    }
                } else if offset + count != open.bytes.len() {
                    status = Err(OUT_OF_ORDER);
                }
                put(6, &(open.bytes.len() as u32).to_be_bytes()[1..]);
                status?;
            }
            COMMIT => {
                let open = self.open.as_ref().ok_or(OUT_OF_ORDER)?;
                let (size, crc) = (u32_at(request, 6) as usize, u32_at(request, 10));
                if size != open.size || open.bytes.len() != open.size {
                    put(6, &(open.bytes.len() as u32).to_be_bytes()[1..]);
                    if open.bytes.len() < open.size {
                        return Err(OUT_OF_ORDER);
                    }
                    self.open = None;
                    return Err(BAD_SIZE);
                }
                let Open { name, bytes, .. } = self.open.take().expect("it's there");
                if crc != crc32(&bytes) {
                    return Err(BAD_CRC);
                }
                storage.put(&name, bytes, u32_at(request, 14), &request[18..26]);
                put(6, &storage.generation.to_be_bytes());
                return Ok(Some(name));
            }
            ABORT => self.open = None,
            READ => {
                let (file, offset) = (version(storage)?, number(&request[6..9]));
                let piece = file.bytes.get(offset..).unwrap_or_default();
                let piece = &piece[..piece.len().min(PER_PACKET)];
                put(6, &request[6..9]);
                put(9, &[piece.len() as u8]);
                put(10, piece);
            }
            DELETE => {
                let name = name_of(request)?;
                return if storage.delete(&name) { Ok(Some(name)) } else { Err(NOT_FOUND) };
            }
            _ => return Err(BAD_REQUEST),
        }
        Ok(None)
    }
}
