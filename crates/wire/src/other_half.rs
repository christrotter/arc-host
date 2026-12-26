//! The keyboard writes its other half's firmware itself, through the cable between them (`_FIRMWARE` `0x08`; the
//! firmware's `rom_link.c`). The image is put on the half with the USB cable first, as a file that stays on it. It takes
//! about a minute, in which the keyboard does nothing else.

use crate::packet::{Kind, Packet, crc32, packet, u32_at};

const FLASH_OTHER: u8 = 0x08;
/// The file with the image. Those that start with `fw-` aren't copied to the other half.
pub const IMAGE_FILE: &str = "fw-other.bin";
/// Where a build starts, after the half's bootloader.
const START: u32 = 0x0801_0000;
const IN_PROGRESS: u8 = 0xFF;

/// The file for a build, without what fills up the last block of its `.uf2`.
pub fn image_file(build: &[u8]) -> Vec<u8> {
    let numbers = [START, build.len() as u32, crc32(build)].map(u32::to_be_bytes);
    [b"ARFW", numbers.as_flattened(), build].concat()
}

/// Sent once: a second one finds the first at work.
pub fn flash_other(id: u16) -> Packet {
    packet(Kind::Firmware, FLASH_OTHER, id, b"FLOT")
}

/// What it's doing, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// it looks whether the image is whole
    Checking,
    /// it starts the other half's bootloader, and waits for it
    Reaching,
    Erasing,
    Writing,
    /// the other half starts with it
    Starting,
}

/// How a flash that failed left the other half.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// with the firmware that it had. It can be tried again
    AsItWas,
    /// with the firmware that it had, but in its bootloader. That doesn't answer again until the power's been off, so
    /// the cable has to come out and go in again first
    Waiting,
    /// with no firmware, or half of it. It has to be tried again with the cable left in
    Without,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// how many bytes of how many are checked or written
    Under {
        step: Step,
        done: u32,
        of: u32,
    },
    Done,
    Failed {
        why: Failure,
        left: Left,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// it's at it already
    Busy,
    /// the image isn't there, or isn't whole
    Image,
    /// the other half's bootloader doesn't answer
    NoAnswer,
    /// the other half has another chip, or a bootloader that can't do it
    OtherChip,
    Erase,
    Write,
    /// what it wrote reads back differently
    ReadBack,
    Start,
    Unknown(u8),
}

/// `None` for a packet that isn't about this, or only says what the other half sent while it was waited for.
pub fn read_news(reply: &Packet, id: u16) -> Option<News> {
    if !crate::packet::answers(reply, Kind::Firmware, FLASH_OTHER, id) {
        return None;
    }
    let (status, at) = (reply[6], reply[7]);
    let step = match at {
        0..=2 => Step::Checking,
        3 | 4 => Step::Reaching,
        5 => Step::Erasing,
        6 | 7 => Step::Writing,
        8 | 9 => Step::Starting,
        _ => return None,
    };
    Some(match status {
        0 => News::Done,
        IN_PROGRESS => News::Under { step, done: u32_at(reply, 8), of: u32_at(reply, 12) },
        _ => News::Failed {
            why: match status {
                12 => Failure::Busy,
                13..=15 => Failure::Image,
                4..=7 => Failure::NoAnswer,
                16 => Failure::OtherChip,
                17 => Failure::Erase,
                8 | 9 | 18 => Failure::Write,
                10 => Failure::ReadBack,
                11 => Failure::Start,
                other => Failure::Unknown(other),
            },
            left: match step {
                Step::Checking => Left::AsItWas,
                Step::Reaching => Left::Waiting,
                Step::Erasing | Step::Writing | Step::Starting => Left::Without,
            },
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(status: u8, step: u8) -> Packet {
        let mut reply = packet(Kind::Firmware, FLASH_OTHER, 7, &[status, step]);
        reply[8..12].copy_from_slice(&512u32.to_be_bytes());
        reply[12..16].copy_from_slice(&2048u32.to_be_bytes());
        reply
    }

    #[test]
    fn the_file_starts_with_what_the_keyboard_checks() {
        let file = image_file(b"123456789");
        assert_eq!(file[..4], *b"ARFW");
        assert_eq!(file[4..16], [8, 1, 0, 0, 0, 0, 0, 9, 0xCB, 0xF4, 0x39, 0x26]);
        assert_eq!(file[16..], *b"123456789");
        assert!(IMAGE_FILE.len() <= crate::storage::MAX_NAME);
        assert_eq!(flash_other(7)[2..10], [0x11, 8, 0, 7, b'F', b'L', b'O', b'T']);
    }

    #[test]
    fn how_far_it_is() {
        let under = |step| Some(News::Under { step, done: 512, of: 2048 });
        assert_eq!(read_news(&reply(0xFF, 1), 7), under(Step::Checking));
        assert_eq!(read_news(&reply(0xFF, 3), 7), under(Step::Reaching));
        assert_eq!(read_news(&reply(0xFF, 6), 7), under(Step::Writing));
        assert_eq!(read_news(&reply(0, 9), 7), Some(News::Done));
        assert_eq!(read_news(&reply(0xFF, 10), 7), None, "what the other half sent");
        assert_eq!(read_news(&reply(0, 9), 8), None, "another one's");
    }

    #[test]
    fn whether_the_cable_may_come_out_after_a_failure() {
        let left = |status, step| match read_news(&reply(status, step), 7) {
            Some(News::Failed { why, left }) => (why, left),
            other => panic!("{other:?}"),
        };
        assert_eq!(left(15, 2), (Failure::Image, Left::AsItWas));
        assert_eq!(left(5, 3), (Failure::NoAnswer, Left::Waiting));
        assert_eq!(left(16, 4), (Failure::OtherChip, Left::Waiting));
        assert_eq!(left(17, 5), (Failure::Erase, Left::Without));
        assert_eq!(left(10, 6), (Failure::ReadBack, Left::Without));
        assert_eq!(left(8, 7), (Failure::Write, Left::Without));
        assert_eq!(left(11, 8), (Failure::Start, Left::Without));
        assert_eq!(left(99, 6), (Failure::Unknown(99), Left::Without));
    }
}
