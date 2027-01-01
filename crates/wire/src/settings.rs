//! A keyboard's own settings as the bytes that its memory has for them (the firmware's `settings_schema.c`, `keymap.h` and
//! `arcboard_mk22.c`). Each is 1 more than its value, and a CPI is in steps of the sensor's 100. So 0 is what's built in,
//! and that's what a memory has where nothing was ever written.

use std::collections::BTreeMap;

use model::{
    Drive, HapticEffect, HapticMotor, HapticWhen, HoldMode, KeyboardField, KeyboardSettings, LayerHaptic, MotorKind,
    OWN_TIMING, Recorded, TIMING, Timing,
};

/// The settings' bytes by the firmware's names for them.
pub type Memory = BTreeMap<&'static str, Vec<u8>>;

const HOLD_MODE: &str = "hold_mode";
const TERM: &str = "tapping_term";
const ONE_SHOT: &str = "oneshot_timeout";
const RIGHT_CPI: &str = "cpi_right";
const LEFT_CPI: &str = "cpi_left";
const DRAG_CPI: &str = "cpi_dragscroll";
const MOTION: &str = "motion_record";
const EFFECTS: &str = "haptic_effect";
const WHEN: &str = "haptic_when";
const MOTOR: &str = "haptic_motor";
const DRIVE: &str = "haptic_drive";
const MOTOR_TIMING: &str = "haptic_timing";

/// The ones that count here, and how many bytes each has.
pub const FIELDS: [(&str, u8); 12] = [
    (HOLD_MODE, 1),
    (TERM, 2),
    (ONE_SHOT, 2),
    (RIGHT_CPI, 1),
    (LEFT_CPI, 1),
    (DRAG_CPI, 1),
    (MOTION, 1),
    (EFFECTS, 4),
    (WHEN, 1),
    (MOTOR, 1),
    (DRIVE, 4),
    (MOTOR_TIMING, 4),
];

/// Those that earlier firmware doesn't have: the kind of motor came with 5.50, its values with 6.3, an LRA's timing with
/// 6.17, and recording how the trackballs move with 6.6.
pub const NEWER: [&str; 4] = [MOTOR, DRIVE, MOTOR_TIMING, MOTION];

/// A motor's volts are in steps of this many mV.
const VOLT_STEP: i32 = 50;
/// An ERM's times, in ms.
const TIME_STEP: i32 = 5;
/// The byte for a resonance is what it's more than this, in Hz.
const LEAST_HZ: i32 = 99;

/// A motor's values as the keyboard has them (the firmware's `haptics.md`, "the motors' values").
fn drive_bytes(kind: MotorKind, drive: Drive) -> [u8; 4] {
    let volts = |mv: i32| (mv / VOLT_STEP + 1) as u8;
    match (kind, drive) {
        (MotorKind::Lra, [rated, peak, resonance, brake, gain]) => {
            [volts(rated), volts(peak), (resonance - LEAST_HZ) as u8, (brake << 2 | gain) as u8 + 1]
        }
        (MotorKind::Erm, [mv, library, overdrive, braking, _]) => {
            [volts(mv), library as u8, (overdrive / TIME_STEP) as i8 as u8, (braking / TIME_STEP) as i8 as u8]
        }
    }
}

/// A byte that's 0 is what the firmware has built in. So is one that the app would never write, though the keyboard may
/// go by it.
fn read_drive(kind: MotorKind, bytes: &[u8]) -> Drive {
    let volts = |byte: u8| Some((i32::from(byte) - 1) * VOLT_STEP);
    let time = |byte: u8| Some(i32::from(byte as i8) * TIME_STEP);
    // the brake factor's 3 bits and the loop gain's 2
    let feedback = i32::from(bytes[3]) - 1;
    let feedback = (0..32).contains(&feedback).then_some(feedback);
    let read = match kind {
        MotorKind::Lra => [
            volts(bytes[0]),
            volts(bytes[1]),
            Some(i32::from(bytes[2]) + LEAST_HZ),
            feedback.map(|both| both >> 2),
            feedback.map(|both| both & 3),
        ],
        MotorKind::Erm => [volts(bytes[0]), Some(bytes[1].into()), time(bytes[2]), time(bytes[3]), None],
    };
    let mut drive = kind.built_in();
    for (i, knob) in kind.knobs().iter().enumerate() {
        if let Some(value) = read[i].filter(|value| (knob.least..=knob.most).contains(value)) {
            drive[i] = value;
        }
    }
    drive
}

/// The drive time's number is the byte, and the others are 1 less.
fn timing_bytes(kind: MotorKind, [drive, sample, blanking, dissipation]: Timing) -> [u8; 4] {
    match kind {
        MotorKind::Lra => [drive as u8, sample as u8 + 1, blanking as u8 + 1, dissipation as u8 + 1],
        MotorKind::Erm => [0; 4],
    }
}

fn read_timing(kind: MotorKind, bytes: &[u8]) -> Timing {
    let byte = |i: usize| i32::from(bytes[i]);
    let read = [byte(0), byte(1) - 1, byte(2) - 1, byte(3) - 1];
    std::array::from_fn(|i| match TIMING[i].least..=TIMING[i].most {
        range if kind == MotorKind::Lra && range.contains(&read[i]) => read[i],
        _ => OWN_TIMING[i],
    })
}

/// The same as it's sent for a try. Firmware before 6.17 doesn't look at the last four.
pub(crate) fn motor_bytes(motor: &HapticMotor) -> [u8; 9] {
    let [a, b, c, d] = drive_bytes(motor.kind, motor.drive.unwrap_or(motor.kind.built_in()));
    let [e, f, g, h] = timing_bytes(motor.kind, motor.timing.unwrap_or(OWN_TIMING));
    [motor.kind as u8 + 1, a, b, c, d, e, f, g, h]
}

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
        // this one says what's built in too, for the same reason as the motors below
        // which of them is in a file
        record_motion: bytes(MOTION, 1).map(|bytes| if bytes[0] == 2 { Recorded::BOTH } else { Recorded::NONE }),
        haptic: (haptic != LayerHaptic::default()).then_some(haptic),
        // unlike the others it says what's built in, so that without one it's clear that the firmware has no such setting
        haptic_motor: bytes(MOTOR, 1).map(|motor| {
            let kind = if motor[0] == 2 { MotorKind::Erm } else { MotorKind::Lra };
            HapticMotor {
                kind,
                drive: bytes(DRIVE, 4).map(|bytes| read_drive(kind, bytes)),
                timing: bytes(MOTOR_TIMING, 4).map(|bytes| read_timing(kind, bytes)),
            }
        }),
        // that's in a file
        wled: None,
    }
}

/// The memory that a keyboard should have for these. There's none for its motors and for recording if they don't say.
pub fn memory(settings: &KeyboardSettings) -> Memory {
    let KeyboardSettings {
        hold_mode,
        term,
        one_shot,
        right_cpi,
        left_cpi,
        drag_cpi,
        record_motion,
        haptic,
        haptic_motor,
        wled: _,
    } = settings;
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
    memory.extend(record_motion.map(|balls| (MOTION, vec![u8::from(balls.is_on()) + 1])));
    if let Some(HapticMotor { kind, drive, timing }) = *haptic_motor {
        memory.insert(MOTOR, vec![kind as u8 + 1]);
        memory.extend(drive.map(|drive| (DRIVE, drive_bytes(kind, drive).into())));
        memory.extend(timing.map(|timing| (MOTOR_TIMING, timing_bytes(kind, timing).into())));
    }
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
            record_motion: Some(Recorded::BOTH),
            haptic: Some(LayerHaptic {
                ring: effect("STRONG_CLICK_100"),
                upper: None,
                lower: effect(HapticEffect::OFF),
                keys: effect("SHARP_CLICK_100"),
                when: Some(HapticWhen::Release),
            }),
            haptic_motor: Some(HapticMotor {
                kind: MotorKind::Erm,
                drive: Some([2_500, 5, -15, 20, 0]),
                timing: Some(OWN_TIMING),
            }),
            wled: None,
        };
        let bytes = memory(&settings);
        assert_eq!(bytes["hold_mode"], [2]);
        assert_eq!(bytes["tapping_term"], [181, 0]);
        assert_eq!(bytes["oneshot_timeout"], 1501u16.to_le_bytes());
        assert_eq!((&bytes["cpi_right"], &bytes["cpi_dragscroll"]), (&vec![16], &vec![120]));
        assert_eq!(bytes["motion_record"], [2]);
        assert_eq!(bytes["haptic_effect"], [2, 0, 1, 5], "and 4 is what's built in, by the firmware's config.h");
        assert_eq!(bytes["haptic_when"], [3]);
        assert_eq!((&bytes["haptic_motor"], &bytes["haptic_drive"]), (&vec![2], &vec![51, 5, 253, 4]));
        let lra = HapticMotor { kind: MotorKind::Lra, drive: Some([1_800, 1_850, 235, 3, 1]), timing: None };
        assert_eq!(motor_bytes(&lra), [1, 37, 38, 136, 14, 0, 4, 2, 2]);
        let timed = HapticMotor { timing: Some([17, 0, 3, 2]), ..lra };
        assert_eq!(motor_bytes(&timed)[5..], [17, 1, 4, 3]);
        let timed = KeyboardSettings { haptic_motor: Some(timed), ..Default::default() };
        assert_eq!(read_settings(&memory(&timed)), timed);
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
            assert_eq!(read(MOTOR, &[byte]).haptic_motor, Some(HapticMotor::only(MotorKind::Lra)), "{byte}");
        }
        for byte in [0, 1, 3] {
            assert_eq!(read(MOTION, &[byte]).record_motion, Some(Recorded::NONE), "{byte}");
        }
        let drive = |kind: u8, bytes: [u8; 4]| {
            let memory = Memory::from([(MOTOR, vec![kind]), (DRIVE, bytes.into())]);
            read_settings(&memory).haptic_motor.unwrap().drive.unwrap()
        };
        let timing = |kind: u8, bytes: [u8; 4]| {
            let memory = Memory::from([(MOTOR, vec![kind]), (MOTOR_TIMING, bytes.into())]);
            read_settings(&memory).haptic_motor.unwrap().timing.unwrap()
        };
        for (kind, bytes) in [(1, [0; 4]), (1, [33, 5, 5, 5]), (2, [9, 1, 1, 1])] {
            assert_eq!(timing(kind, bytes), OWN_TIMING);
        }
        for (kind, of, wrong) in [(1, MotorKind::Lra, [255; 4]), (2, MotorKind::Erm, [255, 255, 128, 128])] {
            assert_eq!(drive(kind, [0; 4]), of.built_in());
            assert_eq!(drive(kind, wrong), of.built_in(), "nothing that could harm it");
        }
        assert_eq!(drive(1, [21, 0, 0, 32]), [1_000, 1_850, 235, 7, 3]);
        assert_eq!(read(ONE_SHOT, &[255, 255]).one_shot, Some(10_000));
    }
}
