//! What a keyboard prints: text for whoever looks for a fault, on a USB channel of its own that only goes to the computer.
//! QMK calls it the console. The firmware prints a whole line at a time, but it comes in reports that are filled up with
//! zeros, and a line can be in several.

/// The most of a line that's kept.
const LONGEST: usize = 1000;

/// What a printed line is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Printed {
    /// a half's self-test, as in the firmware's `selftest.c`
    SelfTest {
        has_failed: bool,
    },
    /// what one of a half's chips says about itself, from firmware 6.2
    Chip {
        chip: Chip,
        has_failed: bool,
    },
    /// the test of every key, encoder and ball, as in its `input_test.c`
    InputTest(InputTest),
    /// its main loop stopped, or had before its last reset, and where: `stuck.c`, from firmware 6.13
    Stuck,
    /// it didn't know what to do with a packet
    Refused,
    /// which layers are on now
    Layers,
    /// what it says to WLED about the layer that's on, each time that changes
    WledLayer,
    /// how often it scanned its keys in the last second. It says so every second
    Scans,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    /// the one that drives the haptic motor
    Haptic,
    /// a trackball's sensor
    Ball,
    /// where the files are
    Flash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputTest {
    /// it has begun, or ended, or a half is done
    Step,
    /// one more of them works
    One,
    /// two keys, or a place without one, may be shorted, or a half's switch is on the wrong side
    Fault,
}

/// Puts the lines together again.
#[derive(Default)]
pub struct Lines(Vec<u8>);

impl Lines {
    /// The lines that end in this report.
    pub fn add(&mut self, report: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for byte in report {
            match byte {
                0 => {}
                b'\n' => out.extend(self.rest()),
                // the rest of a line that's too long is left out, so it's never taken for a line of its own
                _ if self.0.len() >= LONGEST => {}
                byte => self.0.push(*byte),
            }
        }
        out
    }

    /// The line that has begun, when nothing more comes: not all of them have an end.
    pub fn rest(&mut self) -> Option<String> {
        let line = std::mem::take(&mut self.0);
        let line = String::from_utf8_lossy(&line).trim().to_string();
        (!line.is_empty()).then_some(line)
    }
}

impl Printed {
    /// `None` for a line that says what the user types, which goes nowhere. QMK prints those only while somebody looks for a
    /// fault in it.
    pub fn read(line: &str) -> Option<Printed> {
        if says_keys(line) {
            return None;
        }
        Some(match line.split_once(": ") {
            Some(("selftest", rest)) => Printed::SelfTest { has_failed: rest.ends_with(" FAILED") },
            Some(("chip", rest)) => {
                let of_half = rest.split_once(": ").and_then(|(which, _)| which.split_once(' '));
                let chip = match of_half.map(|(_, chip)| chip) {
                    Some("haptic") => Chip::Haptic,
                    Some("ball") => Chip::Ball,
                    Some("flash") => Chip::Flash,
                    _ => return Some(Printed::Other),
                };
                Printed::Chip { chip, has_failed: rest.ends_with(": FAULT") }
            }
            Some(("inputtest", rest)) => {
                Printed::InputTest(if rest.contains("which isn't a key") || rest.contains("shorted?") {
                    InputTest::Fault
                } else if is_count(rest) {
                    InputTest::One
                } else {
                    InputTest::Step
                })
            }
            Some(("stuck", _)) => Printed::Stuck,
            // the packet's first bytes are on a line after it
            Some(("Raw-hid", rest)) if rest.starts_with("received unexpected") || rest.starts_with("0x") => {
                Printed::Refused
            }
            Some(("Raw-hid", rest)) if rest.starts_with("Send WLED layer") => Printed::WledLayer,
            Some(("Layer changed to", _)) => Printed::Layers,
            Some(("matrix scan frequency", _)) => Printed::Scans,
            _ => Printed::Other,
        })
    }
}

/// `R R2C3, 14/90`
fn is_count(text: &str) -> bool {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    text.rsplit_once(", ")
        .and_then(|(_, count)| count.split_once('/'))
        .is_some_and(|(done, of)| is_number(done) && is_number(of))
}

/// Whether it's one of the lines in which QMK says the keys that go to the computer (`host.c`, `report.c`), or where they are
/// on the board (`action.c`, `action_tapping.c`). Such a line can come right after one without an end.
fn says_keys(line: &str) -> bool {
    const NAMES: [&str; 5] = ["keyboard_report:", "nkro_report:", "add_key_bit:", "del_key_bit:", "ACTION:"];
    // a key that goes down or up, as `0102d(5123)`
    let is_event =
        |at: &[u8]| at[..4].iter().all(u8::is_ascii_hexdigit) && matches!(at[4], b'd' | b'u') && at[5] == b'(';
    NAMES.iter().any(|name| line.contains(name)) || line.as_bytes().windows(6).any(is_event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_put_together() {
        let mut lines = Lines::default();
        let mut report = [0; 32];
        report[..9].copy_from_slice(b"selftest:");
        assert_eq!(lines.add(&report), Vec::<String>::new());
        assert_eq!(lines.add(b" left \n\n one\r\ntwo\0\0"), ["selftest: left", "one"]);
        assert_eq!(lines.rest().as_deref(), Some("two"));
        assert_eq!(lines.rest(), None);
        assert_eq!(lines.add(&[b'x'; 3000]), Vec::<String>::new());
        assert_eq!(lines.add(b"yz\nnext\n"), ["x".repeat(LONGEST), "next".into()]);
        assert_eq!(lines.add(b"\xFF!\n"), ["\u{FFFD}!"]);
    }

    /// As the firmware's code has them.
    #[test]
    fn what_a_line_is_about() {
        let test = |has_failed| Some(Printed::SelfTest { has_failed });
        let chip = |chip, has_failed| Some(Printed::Chip { chip, has_failed });
        let input = |what| Some(Printed::InputTest(what));
        for (line, is) in [
            ("selftest: right (usb), run 0: BALL ok, HAPTIC ok, LINK ok, KEYS ok, FLASH ok: all ok", test(false)),
            ("selftest: left, run 2: BALL ok, HAPTIC FAIL no answer, LINK ok, KEYS --, FLASH ok: 1 FAILED", test(true)),
            (
                "chip: left haptic: status 0xE0, id 7 (7 is right), over-current no, too hot no, last calibration ok; calibrated to 0x0C 0x6C, supply 0 mV, resonance 0 us",
                chip(Chip::Haptic, false),
            ),
            ("chip: right haptic: no answer, i2c timed out: FAULT", chip(Chip::Haptic, true)),
            (
                "chip: right ball: id 0x42, inverse 0xBD, revision 0x01, its firmware 0x04, qmk's init 0",
                chip(Chip::Ball, false),
            ),
            (
                "chip: left flash: id 0xEF4018, boot test 2 (2 is right), a sector erased in 45 ms",
                chip(Chip::Flash, false),
            ),
            ("chip: left radio: id 1", Some(Printed::Other)),
            (
                "inputtest: started from DIAG: keys, encoders and balls go nowhere; hold any key 3 s to quit",
                input(InputTest::Step),
            ),
            ("inputtest: left R2C3, 14/90", input(InputTest::One)),
            ("inputtest: left half all ok", input(InputTest::Step)),
            ("inputtest: ended at 14/90; untested: left R1C1, left R1C2 +74 more", input(InputTest::Step)),
            ("inputtest: left R1C1 and left R1C2 went down together twice: shorted?", input(InputTest::Fault)),
            ("inputtest: right R5C1 went down, which isn't a key: a short?", input(InputTest::Fault)),
            (
                "inputtest: left R7C3 went down, which isn't a key: it's a paddle of the other half's, so is this half's left/right switch on the wrong side?",
                input(InputTest::Fault),
            ),
            (
                "stuck: left half, 812345 ms after its start, the main loop stopped, running, v6.13.0, at 0x08012345",
                Some(Printed::Stuck),
            ),
            ("Raw-hid: received unexpected type: 44", Some(Printed::Refused)),
            ("Raw-hid: 0xba 0xce 0x44 0x00 0x00", Some(Printed::Refused)),
            ("Raw-hid: we sent this, dropping rebroadcast packet.", Some(Printed::Other)),
            ("Raw-hid: Send WLED layer data: 240 34 5 1 rgb 126 0 255", Some(Printed::WledLayer)),
            ("Layer changed to: 4", Some(Printed::Layers)),
            ("matrix scan frequency: 3150", Some(Printed::Scans)),
            ("process_record_kb: DRAGSCROLL_MODE_TOGGLE", Some(Printed::Other)),
            ("haptic: right, status 0xE0", Some(Printed::Other)),
        ] {
            assert_eq!(Printed::read(line), is, "{line}");
        }
    }

    #[test]
    fn what_is_typed_goes_nowhere() {
        for line in [
            "keyboard_report: 02 | 04 00 00 00 00 00",
            "nkro_report: 00 | 10 00 00",
            "process_record_kb: DRAGSCROLL_MODE_TOGGLEkeyboard_report: 00 | 04",
            "add_key_bit: can't add: 04",
            "EVENT: 0102d(5123)",
            "processed: waiting_buffer[0] =0304u(77):1",
            "ACTION: ACT_LMODS[0:04] layer_state: 00000001(0)",
            "TAPPING_KEY=0A02d(51):0",
        ] {
            assert_eq!(Printed::read(line), None, "{line}");
        }
    }
}
