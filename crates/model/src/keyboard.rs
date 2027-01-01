use crate::{HapticEffect, HapticMotor, HapticWhen, HoldMode, LayerHaptic, MotorKind, OWN_TIMING};

fields! {
    /// What a keyboard is set to beside its layers: what counts where no layer and no keycode says otherwise. What's left
    /// out is as the firmware has it ([`KeyboardSettings::built_in`]).
    struct KeyboardSettings;
    enum KeyboardField;
    enum KeyboardValue;

    /// how a key that's one thing tapped and another held decides which it was
    hold_mode: HoldMode = HoldMode, "holdMode";
    /// how long such a key has to be down to count as held
    term: u32 = Term, "term";
    /// how long a one-shot key waits for the next one
    one_shot: u32 = OneShot, "oneShot";
    /// the right trackball's speed
    right_cpi: u32 = RightCpi, "rightCpi";
    left_cpi: u32 = LeftCpi, "leftCpi";
    /// the right trackball's while it scrolls
    drag_cpi: u32 = DragCpi, "dragCpi";
    /// whose moves it's to have recorded. `None` if its firmware can't send them, as before 6.6
    record_motion: Recorded = RecordMotion, "recordMotion";
    haptic: LayerHaptic = Haptic, "haptic";
    /// which motors the board has. `None` if its firmware has no setting for them, as before 5.50
    haptic_motor: HapticMotor = HapticMotor, "hapticMotor";
    /// where WLED is on the network
    wled: String = Wled, "wled";
}

/// Which trackballs are recorded. The keyboard itself only knows whether any is, and then it says how both move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Recorded {
    pub right: bool,
    pub left: bool,
}

impl Recorded {
    pub const BOTH: Recorded = Recorded { right: true, left: true };
    pub const NONE: Recorded = Recorded { right: false, left: false };

    pub fn is_on(self) -> bool {
        self.right || self.left
    }
}

/// The least and the most that a number can be, and its steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub least: u32,
    pub most: u32,
    pub step: u32,
}

impl Range {
    pub fn check(&self, number: u32) -> Result<u32, String> {
        let Range { least, most, step } = *self;
        match number {
            _ if !(least..=most).contains(&number) => Err(format!("{number} isn't {least} to {most}")),
            _ if !number.is_multiple_of(step) => Err(format!("{number} isn't in steps of {step}")),
            _ => Ok(number),
        }
    }
}

impl KeyboardField {
    /// For the ones that are a number.
    pub fn range(self) -> Option<Range> {
        let (least, most, step) = match self {
            KeyboardField::Term => (50, 1_000, 1),
            KeyboardField::OneShot => (250, 10_000, 1),
            KeyboardField::RightCpi | KeyboardField::LeftCpi | KeyboardField::DragCpi => (100, 12_000, 100),
            KeyboardField::HoldMode
            | KeyboardField::RecordMotion
            | KeyboardField::Haptic
            | KeyboardField::HapticMotor
            | KeyboardField::Wled => {
                return None;
            }
        };
        Some(Range { least, most, step })
    }

    /// Whether a reset, a backup and a template leave it as it is. One says what the board is made of, and with another
    /// board's it wouldn't work. The other is about a recording of months, which would have a gap that nobody notices.
    pub fn stays(self) -> bool {
        matches!(self, KeyboardField::HapticMotor | KeyboardField::RecordMotion)
    }

    /// Whether the keyboard only reads it when it starts.
    pub fn needs_restart(self) -> bool {
        self != KeyboardField::Wled
    }
}

impl KeyboardSettings {
    /// What the firmware has where nothing's set: its keymap's `config.h`, as of 5.48. The keyboard doesn't say.
    pub fn built_in() -> KeyboardSettings {
        let click = || Some(HapticEffect("SHARP_CLICK_100".into()));
        KeyboardSettings {
            hold_mode: Some(HoldMode::Vial),
            term: Some(225),
            one_shot: Some(2_000),
            right_cpi: Some(500),
            left_cpi: Some(100),
            drag_cpi: Some(100),
            record_motion: Some(Recorded::NONE),
            haptic: Some(LayerHaptic {
                ring: click(),
                upper: click(),
                lower: click(),
                keys: click(),
                when: Some(HapticWhen::Press),
            }),
            haptic_motor: Some(HapticMotor {
                kind: MotorKind::Lra,
                drive: Some(MotorKind::Lra.built_in()),
                timing: Some(OWN_TIMING),
            }),
            wled: None,
        }
    }

    /// Whether going from one to the other takes a restart.
    pub fn needs_restart(&self, to: &KeyboardSettings) -> bool {
        KeyboardField::ALL.iter().any(|field| match field {
            // which one it is doesn't matter to it
            KeyboardField::RecordMotion => {
                self.record_motion.map(Recorded::is_on) != to.record_motion.map(Recorded::is_on)
            }
            field => field.needs_restart() && self.get(*field) != to.get(*field),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whats_built_in_is_in_range() {
        let built_in = KeyboardSettings::built_in();
        for field in KeyboardField::ALL {
            let number = match built_in.get(*field) {
                Some(
                    KeyboardValue::Term(n)
                    | KeyboardValue::OneShot(n)
                    | KeyboardValue::RightCpi(n)
                    | KeyboardValue::LeftCpi(n)
                    | KeyboardValue::DragCpi(n),
                ) => Some(n),
                _ => None,
            };
            assert_eq!(number.map(|n| field.range().unwrap().check(n)), number.map(Ok), "{field:?}");
            assert_eq!(number.is_some(), field.range().is_some(), "{field:?}");
        }
        let cpi = KeyboardField::RightCpi.range().unwrap();
        assert_eq!(cpi.check(550).unwrap_err(), "550 isn't in steps of 100");
        assert_eq!(cpi.check(0).unwrap_err(), "0 isn't 100 to 12000");
    }
}
