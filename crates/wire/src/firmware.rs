//! `_FIRMWARE` (`0x11`): what a board's two halves are. In the firmware's `firmware.c` and `multiple-boards.md`.
//!
//! The requests that restart a board, wipe it or start its bootloader are left out on purpose.

use crate::packet::{Kind, Packet, answers, packet};

const FLASH_OTHER: u8 = 0x08;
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
