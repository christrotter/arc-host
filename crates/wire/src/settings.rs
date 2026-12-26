//! A keyboard's own settings as the bytes that its memory has for them (the firmware's `settings_schema.c`, `keymap.h` and
//! `arcboard_mk22.c`). Each is 1 more than its value, and a CPI is in steps of the sensor's 100. So 0 is what's built in,
//! and that's what a memory has where nothing was ever written.

use std::collections::BTreeMap;

use model::{HapticEffect, HapticMotor, HapticWhen, HoldMode, KeyboardField, KeyboardSettings, LayerHaptic};

/// The settings' bytes by the firmware's names for them.
pub type Memory = BTreeMap<&'static str, Vec<u8>>;

const HOLD_MODE: &str = "hold_mode";
const TERM: &str = "tapping_term";
const ONE_SHOT: &str = "oneshot_timeout";
const RIGHT_CPI: &str = "cpi_right";
const LEFT_CPI: &str = "cpi_left";
const DRAG_CPI: &str = "cpi_dragscroll";
const EFFECTS: &str = "haptic_effect";
const WHEN: &str = "haptic_when";
const MOTOR: &str = "haptic_motor";

/// The ones that count here, and how many bytes each has.
pub const FIELDS: [(&str, u8); 9] = [
    (HOLD_MODE, 1),
    (TERM, 2),
    (ONE_SHOT, 2),
    (RIGHT_CPI, 1),
    (LEFT_CPI, 1),
    (DRAG_CPI, 1),
    (EFFECTS, 4),
    (WHEN, 1),
    (MOTOR, 1),
];

/// Those that earlier firmware doesn't have: the motors came with 5.50.
pub const NEWER: [&str; 1] = [MOTOR];

const CPI_STEP: u32 = 100;

/// What the keyboard makes of its memory.
pub fn read_settings(memory: &Memory) -> KeyboardSettings {
    let bytes = |name: &str, size: usize| memory.get(name).filter(|bytes| bytes.len() == size);
    let byte = |name: &str| bytes(name, 1).map(|bytes| bytes[0]).filter(|byte| *byte != 0);
    let ms = |name: &str, field: KeyboardField| {
        let number =
            bytes(name, 2).map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]])).filter(|number| *number != 0)?;
        let range = field.range().expect("it's a number");
        Some((u32::from(number) - 1).clamp(range.least, range.most))
    };
    let cpi = |name: &str, field: KeyboardField| {
        let cpi = u32::from(byte(name)?) * CPI_STEP;
        field.range().expect("it's a number").check(cpi).ok()
    };
    let effect = |device: usize| HapticEffect::from_number(bytes(EFFECTS, 4)?[device].checked_sub(1)?);
    let haptic = LayerHaptic {
        ring: effect(0),
        upper: effect(1),
        lower: effect(2),
        keys: effect(3),
        when: byte(WHEN)
            .and_then(|when| HapticWhen::ALL.into_iter().find(|(_, one)| *one as u8 + 1 == when))
            .map(|(_, when)| when),
    };
    KeyboardSettings {
        hold_mode: match byte(HOLD_MODE) {
            Some(1) => Some(HoldMode::Vial),
            Some(2) => Some(HoldMode::Permissive),
            _ => None,
        },
        term: ms(TERM, KeyboardField::Term),
        one_shot: ms(ONE_SHOT, KeyboardField::OneShot),
        right_cpi: cpi(RIGHT_CPI, KeyboardField::RightCpi),
        left_cpi: cpi(LEFT_CPI, KeyboardField::LeftCpi),
        drag_cpi: cpi(DRAG_CPI, KeyboardField::DragCpi),
        haptic: (haptic != LayerHaptic::default()).then_some(haptic),
        // unlike the others it says what's built in, so that without one it's clear that the firmware has no such setting
        haptic_motor: bytes(MOTOR, 1).map(|bytes| if bytes[0] == 2 { HapticMotor::Erm } else { HapticMotor::Lra }),
        // that's in a file
        wled: None,
    }
}

/// The memory that a keyboard should have for these. There's none for its motors if they don't say.
pub fn memory(settings: &KeyboardSettings) -> Memory {
    let KeyboardSettings { hold_mode, term, one_shot, right_cpi, left_cpi, drag_cpi, haptic, haptic_motor, wled: _ } =
        settings;
    let ms = |ms: &Option<u32>| ms.map_or(0, |ms| ms as u16 + 1).to_le_bytes().to_vec();
    let cpi = |cpi: &Option<u32>| vec![cpi.map_or(0, |cpi| (cpi / CPI_STEP) as u8)];
    let LayerHaptic { ring, upper, lower, keys, when } = haptic.clone().unwrap_or_default();
    let effect = |effect: Option<HapticEffect>| effect.and_then(|effect| effect.number().ok()).map_or(0, |n| n + 1);
    let mut memory = Memory::from([
        (HOLD_MODE, vec![hold_mode.map_or(0, |mode| mode as u8)]),
        (TERM, ms(term)),
        (ONE_SHOT, ms(one_shot)),
        (RIGHT_CPI, cpi(right_cpi)),
        (LEFT_CPI, cpi(left_cpi)),
        (DRAG_CPI, cpi(drag_cpi)),
        (EFFECTS, [ring, upper, lower, keys].map(effect).into()),
        (WHEN, vec![when.map_or(0, |when| when as u8 + 1)]),
    ]);
    memory.extend(haptic_motor.map(|motor| (MOTOR, vec![motor as u8 + 1])));
    memory
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_keyboard_has_them() {
        let nothing = memory(&KeyboardSettings::default());
        assert!(nothing.values().flatten().all(|byte| *byte == 0));
        assert_eq!(
            nothing.iter().map(|(name, bytes)| (*name, bytes.len() as u8)).collect::<BTreeMap<_, _>>(),
            FIELDS.into_iter().filter(|(name, _)| !NEWER.contains(name)).collect()
        );
        assert_eq!(read_settings(&nothing), KeyboardSettings::default());

        let effect = |name: &str| Some(HapticEffect(name.into()));
        let settings = KeyboardSettings {
            hold_mode: Some(HoldMode::Permissive),
            term: Some(180),
            one_shot: Some(1500),
            right_cpi: Some(1600),
            left_cpi: Some(100),
            drag_cpi: Some(12_000),
            haptic: Some(LayerHaptic {
                ring: effect("STRONG_CLICK_100"),
                upper: None,
                lower: effect(HapticEffect::OFF),
                keys: effect("SHARP_CLICK_100"),
                when: Some(HapticWhen::Release),
            }),
            haptic_motor: Some(HapticMotor::Erm),
            wled: None,
        };
        let bytes = memory(&settings);
        assert_eq!(bytes["hold_mode"], [2]);
        assert_eq!(bytes["tapping_term"], [181, 0]);
        assert_eq!(bytes["oneshot_timeout"], 1501u16.to_le_bytes());
        assert_eq!((&bytes["cpi_right"], &bytes["cpi_dragscroll"]), (&vec![16], &vec![120]));
        assert_eq!(bytes["haptic_effect"], [2, 0, 1, 5], "and 4 is what's built in, by the firmware's config.h");
        assert_eq!(bytes["haptic_when"], [3]);
        assert_eq!(bytes["haptic_motor"], [2]);
        assert_eq!(read_settings(&bytes), settings);
        assert_eq!(read_settings(&memory(&KeyboardSettings::built_in())), KeyboardSettings::built_in());
    }

    #[test]
    fn what_the_keyboard_cant_use_is_whats_built_in() {
        let read = |name: &'static str, bytes: &[u8]| read_settings(&Memory::from([(name, bytes.to_vec())]));
        assert_eq!(read(HOLD_MODE, &[9]), KeyboardSettings::default());
        assert_eq!(read(RIGHT_CPI, &[121]), KeyboardSettings::default());
        assert_eq!(read(EFFECTS, &[0, 255, 0, 0]), KeyboardSettings::default());
        assert_eq!(read(TERM, &[1]), KeyboardSettings::default(), "firmware with other bytes for it");
        assert_eq!(read(TERM, &[2, 0]).term, Some(50), "it keeps to the range");
        for byte in [0, 1, 3] {
            assert_eq!(read(MOTOR, &[byte]).haptic_motor, Some(HapticMotor::Lra), "{byte}");
        }
        assert_eq!(read(ONE_SHOT, &[255, 255]).one_shot, Some(10_000));
    }
}
