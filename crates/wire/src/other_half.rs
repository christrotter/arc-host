//! The keyboard writes its other half's firmware itself, through the cable between them (`_FIRMWARE` `0x08`; the
//! firmware's `rom_link.c`). From 6.9.0 the half with the USB cable sends the firmware that it runs itself, in about 10
//! seconds. Before that the image was put on it first, as a file that stays on it, and it takes more than a minute. The
//! keyboard does nothing else meanwhile.

use std::fmt::{self, Display};

use crate::packet::{Kind, Packet, crc32, packet, u16_at, u32_at};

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

/// From this version of [`crate::ident::Feature::FlashOther`] on, it can send what it runs itself.
pub const SENDS_ITSELF: u8 = 2;

/// The same, with the firmware that the half with the cable runs, which has to have this checksum. `slowly` leaves out the
/// loader that it puts in the other half's memory, for one that didn't start.
pub fn flash_other_itself(id: u16, crc: u32, slowly: bool) -> Packet {
    packet(Kind::Firmware, FLASH_OTHER, id, &[&b"FLOT"[..], &[1, u8::from(slowly)], &crc.to_be_bytes()].concat())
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
        /// the keyboard's own numbers for it, for the log: the status and the step
        code: (u8, u8),
    },
    /// something for the log, to find out later why it was slow or failed
    Note(Note),
}

/// What the keyboard says about a flash besides how far it is. Its firmware's `build-and-flash.md`, "The fast loader",
/// has what to make of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// how it got through to the other half's bootloader
    Reached {
        /// the other half said that it goes there
        is_taken: bool,
        /// what answered: 0x79 is yes, 0x1F is no, and 0 nothing
        reply: u8,
        waited_ms: u16,
        ms: u16,
        /// bytes that came meanwhile. A few are normal
        heard: u16,
    },
    /// a request was sent again
    Again {
        command: u8,
        status: u8,
        argument: u32,
        waited_ms: u16,
        at_ms: u32,
    },
    Rate {
        baud: u32,
        fell_back: bool,
        at_ms: u32,
    },
    Erased {
        sector: u32,
        ms: u16,
        at_ms: u32,
    },
    /// the other half was told to start and didn't answer, though it may have done it
    NoStart {
        at_ms: u32,
    },
    Outcome {
        method: Method,
        result: u8,
        phase: u8,
        status: u8,
        value: u32,
        on_own_clock: bool,
        has_crashed: bool,
        fell_back: bool,
        baud: u32,
        again: u16,
        silent: u8,
        damaged_bytes: u16,
        damaged_requests: u8,
    },
    /// all in ms but the last
    Times {
        reach: u16,
        load: u16,
        hello: u16,
        erase: u16,
        write: u16,
        check: u16,
        slowest: u16,
        bytes: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// the chip's own bootloader does it alone
    Slow,
    /// it put the fast loader in the other half's memory
    Fast,
    /// that was there already, from a try that failed
    FastAgain,
}

impl Note {
    /// It isn't as it should be, even if the flash worked.
    pub fn is_odd(&self) -> bool {
        match self {
            Note::Reached { reply, .. } => *reply == 0,
            Note::Erased { ms, .. } => *ms > 2000,
            Note::Rate { fell_back, .. } => *fell_back,
            Note::Again { .. } | Note::NoStart { .. } => true,
            Note::Outcome { result, on_own_clock, has_crashed, fell_back, .. } => {
                *result != 0 || *on_own_clock || *has_crashed || *fell_back
            }
            Note::Times { .. } => false,
        }
    }

    fn read(packet: &Packet) -> Option<Note> {
        let at_ms = u32_at(packet, 17);
        let (argument, ms) = (u32_at(packet, 11), u16_at(packet, 15));
        Some(match (packet[7], packet[8]) {
            (10, taken) => Note::Reached {
                is_taken: taken == 1,
                reply: packet[9],
                waited_ms: u16_at(packet, 10),
                ms: u16_at(packet, 12),
                heard: u16_at(packet, 14),
            },
            (11, 0) => Note::Again { command: packet[9], status: packet[10], argument, waited_ms: ms, at_ms },
            (11, 1) => Note::Rate { baud: argument, fell_back: packet[10] != 0, at_ms },
            (11, 2) => Note::Erased { sector: argument, ms, at_ms },
            (11, 3) => Note::NoStart { at_ms },
            (12, method) => {
                let method = match method {
                    0 => Method::Slow,
                    1 => Method::Fast,
                    _ => Method::FastAgain,
                };
                let flags = packet[16];
                Note::Outcome {
                    method,
                    result: packet[9],
                    phase: packet[10],
                    status: packet[11],
                    value: u32_at(packet, 12),
                    // it only says which clock it has once it answers, and the slow way has no loader to say it
                    on_own_clock: method != Method::Slow && packet[9] != 1 && flags & 1 == 0,
                    has_crashed: flags & 4 != 0,
                    fell_back: flags & 0x10 != 0,
                    baud: u32::from(u16_at(packet, 17)) * 100,
                    again: u16_at(packet, 19),
                    silent: packet[21],
                    damaged_bytes: u16_at(packet, 22),
                    damaged_requests: packet[24],
                }
            }
            (13, _) => Note::Times {
                reach: u16_at(packet, 8),
                load: u16_at(packet, 10),
                hello: u16_at(packet, 12),
                erase: u16_at(packet, 14),
                write: u16_at(packet, 16),
                check: u16_at(packet, 18),
                slowest: u16_at(packet, 20),
                bytes: u32_at(packet, 22),
            },
            _ => return None,
        })
    }
}

/// The loader's requests and answers by their names in the firmware's `rom_loader/protocol.h`.
fn command_name(command: u8) -> &'static str {
    ["start", "hello", "baud", "erase", "write", "crc", "reset", "test"].get(command as usize).unwrap_or(&"?")
}

fn status_name(status: u8) -> &'static str {
    match status {
        0 => "ok",
        1 => "came damaged",
        2 => "bad request",
        3 => "flash locked",
        4 => "erase failed",
        5 => "not empty",
        6 => "write failed",
        7 => "reads back differently",
        0xFE => "a damaged answer",
        0xFF => "no answer",
        _ => "?",
    }
}

impl Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Note::Reached { is_taken, reply, waited_ms, ms, heard } => write!(
                f,
                "bootloader: {}, first asked after {waited_ms} ms, {} after {ms} ms, {heard} bytes heard",
                if *is_taken { "request taken" } else { "request not answered" },
                match reply {
                    0x79 => "answered".into(),
                    0 => "no answer".into(),
                    other => format!("answered 0x{other:02X}"),
                }
            ),
            Note::Again { command, status, argument, waited_ms, at_ms } => write!(
                f,
                "at {at_ms} ms: {} 0x{argument:X} again, {} after {waited_ms} ms",
                command_name(*command),
                status_name(*status)
            ),
            Note::Rate { baud, fell_back, at_ms } => {
                let how = if *fell_back { "fell back to" } else { "goes at" };
                write!(f, "at {at_ms} ms: {how} {baud} baud")
            }
            Note::Erased { sector, ms, at_ms } => write!(f, "at {at_ms} ms: sector {sector} erased in {ms} ms"),
            Note::NoStart { at_ms } => write!(f, "at {at_ms} ms: no answer when it was told to start"),
            Note::Outcome {
                method,
                result,
                phase,
                status,
                value,
                on_own_clock,
                has_crashed,
                fell_back,
                baud,
                again,
                silent,
                damaged_bytes,
                damaged_requests,
            } => {
                let method = match method {
                    Method::Slow => "slow",
                    Method::Fast => "fast",
                    Method::FastAgain => "fast, loader still there",
                };
                write!(
                    f,
                    "method: {method}, result {result} in phase {phase}, last bad answer: {} (0x{value:X}), {baud} baud, \
                     {again} sent again ({silent} with no answer), {damaged_bytes} damaged bytes, {damaged_requests} \
                     damaged requests",
                    if *status == 0 { "none" } else { status_name(*status) }
                )?;
                for (is_so, what) in
                    [(on_own_clock, "on its own clock"), (has_crashed, "it crashed"), (fell_back, "it fell back")]
                {
                    if *is_so {
                        write!(f, ", {what}")?;
                    }
                }
                Ok(())
            }
            Note::Times { reach, load, hello, erase, write, check, slowest, bytes } => write!(
                f,
                "times in ms: bootloader {reach}, loader {load}, hello {hello}, erase {erase}, write {write} ({bytes} \
                 bytes, slowest block {slowest}), check {check}"
            ),
        }
    }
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
    /// the fast loader was put there and never answered
    NoLoader,
    /// it doesn't answer any more
    LoaderLost,
    /// it's another version's
    OtherLoader,
    /// all of it is written, but it has another checksum
    WrongImage,
    Unknown(u8),
}

/// `None` for a packet that isn't about this, or that this version doesn't know.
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
        _ => return Note::read(reply).map(News::Note),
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
                19 => Failure::NoLoader,
                20 => Failure::LoaderLost,
                21 => Failure::OtherLoader,
                22 => Failure::WrongImage,
                other => Failure::Unknown(other),
            },
            left: match step {
                Step::Checking => Left::AsItWas,
                Step::Reaching => Left::Waiting,
                Step::Erasing | Step::Writing | Step::Starting => Left::Without,
            },
            code: (status, at),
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
        assert_eq!(read_news(&reply(0xFF, 14), 7), None, "newer firmware's");
        assert_eq!(read_news(&reply(0, 9), 8), None, "another one's");
    }

    #[test]
    fn whether_the_cable_may_come_out_after_a_failure() {
        let left = |status, step| match read_news(&reply(status, step), 7) {
            Some(News::Failed { why, left, .. }) => (why, left),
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
        assert_eq!(left(19, 4), (Failure::NoLoader, Left::Waiting));
        assert_eq!(left(20, 6), (Failure::LoaderLost, Left::Without));
    }

    #[test]
    fn it_sends_what_it_runs() {
        let sent = flash_other_itself(7, 0x0102_0304, true);
        assert_eq!(sent[2..16], [0x11, 8, 0, 7, b'F', b'L', b'O', b'T', 1, 1, 1, 2, 3, 4]);
        assert_eq!(flash_other(7)[10..], [0; 22], "older requests have none of it");
    }

    /// As `rom_link.c` puts them.
    #[test]
    fn what_goes_in_the_log() {
        let note = |step: u8, rest: &[u8]| {
            let mut packet = packet(Kind::Firmware, FLASH_OTHER, 7, &[0xFF, step]);
            packet[8..8 + rest.len()].copy_from_slice(rest);
            let Some(News::Note(note)) = read_news(&packet, 7) else { panic!("{packet:?}") };
            (note.to_string(), note.is_odd())
        };
        assert_eq!(
            note(10, &[0, 0x79, 0, 20, 2, 72, 0, 3]),
            (
                "bootloader: request not answered, first asked after 20 ms, answered after 584 ms, 3 bytes heard"
                    .into(),
                false
            )
        );
        assert_eq!(
            note(11, &[0, 4, 1, 8, 1, 4, 0, 0, 19, 0, 0, 16, 0]),
            ("at 4096 ms: write 0x8010400 again, came damaged after 19 ms".into(), true)
        );
        assert_eq!(note(11, &[1, 2, 0, 0, 0x0F, 0x42, 0x40]), ("at 0 ms: goes at 1000000 baud".into(), false));
        assert_eq!(note(11, &[2, 3, 0, 0, 0, 0, 5, 3, 232]), ("at 0 ms: sector 5 erased in 1000 ms".into(), false));
        let outcome = [1, 0, 7, 0, 0, 0, 0, 0, 0x23, 0x27, 0x10, 0, 2, 1, 0, 5, 3];
        assert_eq!(
            note(12, &outcome),
            (
                "method: fast, result 0 in phase 7, last bad answer: none (0x0), 1000000 baud, 2 sent again (1 with no \
                 answer), 5 damaged bytes, 3 damaged requests"
                    .into(),
                false
            )
        );
        let (words, is_odd) = note(12, &[1, 3, 3, 0xFF, 0, 0, 0, 0, 0x34, 4, 128]);
        assert!(is_odd && words.ends_with("on its own clock, it crashed, it fell back"), "{words}");
        assert_eq!(
            note(13, &[2, 188, 1, 144, 0, 110, 10, 0, 16, 104, 0, 90, 0, 17, 0, 4, 9, 0]),
            (
                "times in ms: bootloader 700, loader 400, hello 110, erase 2560, write 4200 (264448 bytes, slowest \
                 block 17), check 90"
                    .into(),
                false
            )
        );
    }
}
