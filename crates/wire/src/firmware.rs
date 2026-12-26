//! `_FIRMWARE` (`0x11`): what a board's two halves are and which firmware they have, the memory with a keyboard's own
//! settings, and a restart, after which it uses them. In the firmware's `firmware.c` and `multiple-boards.md`.
//!
//! The one that starts a board's bootloader is only for a flash that the user has asked for in the app, and nothing else
//! may send it. The one that wipes a board (`0x0A`) is left out on purpose.

use crate::packet::{Kind, Packet, answers, packet, text, u16_at, u32_at};

const BUILD: u8 = 0x01;
const FIELD: u8 = 0x02;
const READ: u8 = 0x03;
const WRITE: u8 = 0x04;
const RESTART: u8 = 0x05;
const BOOTLOADER: u8 = 0x06;
const FLASH_OTHER: u8 = 0x08;
const STRIPES: u8 = 0x09;
const CHIPS: u8 = 0x0B;
const CHIP: usize = 12;

/// The halves of a keyboard, or the two pedals of a set, by the serials that they have on USB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Halves {
    /// the one with the cable
    pub this: String,
    /// `None` until they've met
    pub other: Option<String>,
    pub this_is_left: bool,
}

pub fn ask_halves(id: u16) -> Packet {
    packet(Kind::Firmware, CHIPS, id, &[])
}

/// `None` if it isn't an answer to this request, or the board doesn't know its own chip.
pub fn read_halves(reply: &Packet, id: u16) -> Option<Halves> {
    // as QMK makes a serial from a chip's id: 16 bytes, of which the last four are never used
    let serial = |at: usize| -> Option<String> {
        let chip = &reply[at..at + CHIP];
        chip.iter()
            .any(|byte| *byte != 0)
            .then(|| chip.iter().chain(&[0; 4]).map(|byte| format!("{byte:02X}")).collect())
    };
    let flags = reply[6];
    let other = || serial(7 + CHIP).filter(|_| flags & 1 != 0);
    let halves = || Some(Halves { this: serial(7)?, other: other(), this_is_left: flags & 2 != 0 });
    answers(reply, Kind::Firmware, CHIPS, id).then(halves)?
}

impl Halves {
    /// What the board is known by, whichever half has the cable: its left half's serial.
    pub fn board(&self) -> Option<&str> {
        if self.this_is_left { Some(&self.this) } else { self.other.as_deref() }
    }
}

/// The firmware that one of a board's halves has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub version: [u8; 3],
    pub is_left: bool,
    /// zlib's crc-32 of all of it. `None` while the board is still at it, or if it can't
    pub crc: Option<u32>,
    /// in bytes; 0 if the board doesn't say
    pub size: u32,
    /// what decides whether two halves can talk to each other
    pub link: u32,
    /// the start of the git hash of the QMK that it was built from
    pub qmk: String,
}

/// Asks for the half with the cable, or for the other one.
pub fn ask_build(is_other: bool, id: u16) -> Packet {
    packet(Kind::Firmware, BUILD, id, &[u8::from(is_other)])
}

/// `None` if the board doesn't know, as with an other half that hasn't said anything lately.
pub fn read_build(reply: &Packet) -> Option<Build> {
    let flags = reply[7];
    (flags & 1 != 0).then(|| Build {
        version: [reply[8], reply[9], reply[10]],
        is_left: flags & 8 != 0,
        crc: (flags & 2 != 0).then(|| u32_at(reply, 15)),
        size: u32_at(reply, 11),
        link: u32_at(reply, 19),
        qmk: text(&reply[23..29]),
    })
}

/// Where something is in the memory with a keyboard's settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub at: u16,
    pub size: u8,
    /// 0 is QMK's own, 1 the keyboard's and 2 the user's
    pub block: u8,
    /// another number once it means something else, and 0 for bytes that nobody uses
    pub format: u32,
}

pub fn ask_field(index: u8, id: u16) -> Packet {
    packet(Kind::Firmware, FIELD, id, &[index])
}

/// How many there are, and this one.
pub fn read_field(reply: &Packet) -> (u8, Field) {
    let (at, size, block, format) = (u16_at(reply, 8), reply[10], reply[11], u32_at(reply, 12));
    (reply[7], Field { name: text(&reply[16..]), at, size, block, format })
}

/// The most bytes in a request to read this memory, and in one to write it.
pub const MOST_READ: usize = 22;
pub const MOST_WRITTEN: usize = 16;

pub fn ask_memory(at: u16, size: u8, id: u16) -> Packet {
    let [high, low] = at.to_be_bytes();
    packet(Kind::Firmware, READ, id, &[high, low, size])
}

/// `None` if there's no such place.
pub fn read_memory(reply: &Packet) -> Option<Vec<u8>> {
    let bytes = reply[10..].get(..reply[8].into())?;
    (reply[9] == 0).then(|| bytes.into())
}

/// The keyboard goes by it once it starts again.
pub fn write_memory(at: u16, bytes: &[u8], id: u16) -> Packet {
    let [high, low] = at.to_be_bytes();
    packet(Kind::Firmware, WRITE, id, &[&[high, low, bytes.len() as u8], b"SETW".as_slice(), bytes].concat())
}

pub fn is_written(reply: &Packet) -> bool {
    reply[9] == 0
}

/// Lets the keyboard start again, a moment after its answer. It's off USB for a second or two then.
pub fn restart(id: u16) -> Packet {
    packet(Kind::Firmware, RESTART, id, b"RBOT")
}

pub fn restarts(reply: &Packet) -> bool {
    reply[6] == 0
}

/// Starts the bootloader of the half with the cable, a moment after its answer, which is as for [`restart`]. The half does
/// nothing else then, until it gets firmware or its power's been off.
pub fn start_bootloader(id: u16) -> Packet {
    packet(Kind::Firmware, BOOTLOADER, id, b"FLSH")
}

/// Stripes on the keyboard's displays while it's being flashed. There's no answer, and they go by themselves 10 s after the
/// last time that they're asked for.
pub fn stripes(are_on: bool) -> Packet {
    packet(Kind::Firmware, STRIPES, 0, &[u8::from(are_on)])
}

/// Whether the keyboard is writing its other half's firmware, if this packet is about that. It's started by hand, takes
/// about a minute, and the keyboard takes no packets until it's done.
pub fn is_flashing_other(packet: &Packet) -> Option<bool> {
    (packet[2..4] == [Kind::Firmware as u8, FLASH_OTHER]).then(|| packet[6] == 0xFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(flags: u8, this: &[u8], other: &[u8]) -> Packet {
        let mut reply = packet(Kind::Firmware, CHIPS, 7, &[flags]);
        reply[7..7 + this.len()].copy_from_slice(this);
        reply[19..19 + other.len()].copy_from_slice(other);
        reply
    }

    #[test]
    fn a_board_is_its_left_half() {
        let (left, right) = ([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0xFC], [0xAA; 12]);
        let name = "0102030405060708090A0BFC00000000";
        let from_left = read_halves(&reply(3, &left, &right), 7).unwrap();
        let from_right = read_halves(&reply(1, &right, &left), 7).unwrap();
        assert_eq!((from_left.board(), from_right.board()), (Some(name), Some(name)));
        assert_eq!(from_right.this, format!("{}00000000", "AA".repeat(12)));

        assert_eq!(read_halves(&reply(0, &right, &[]), 7).unwrap().board(), None, "the right half alone doesn't know");
        assert_eq!(read_halves(&reply(2, &left, &[]), 7).unwrap().board(), Some(name));
        assert_eq!(read_halves(&reply(3, &left, &right), 8), None, "another request's");
        assert_eq!(read_halves(&reply(3, &[0; 12], &right), 7), None);
    }
}
