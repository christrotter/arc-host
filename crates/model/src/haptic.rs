use crate::haptic_table::EFFECTS;

/// One of the haptic chip's effects, by name, or `OFF`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HapticEffect(pub String);

/// When a key plays its effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HapticWhen {
    Press,
    Both,
    Release,
}

/// The kind of motor that a board has for its haptics. One that's driven as the other kind hardly moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotorKind {
    /// shakes a weight back and forth
    Lra,
    /// spins one
    Erm,
}

/// The motors of a board, the same on both halves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HapticMotor {
    pub kind: MotorKind,
    /// `None` if the firmware only has its own values for each kind, as before 6.3
    pub drive: Option<Drive>,
    /// How the chip follows an LRA's own swing, a number for each of [`TIMING`]. `None` if the firmware only has its own,
    /// as before 6.17. An ERM has [`OWN_TIMING`], as it's driven without listening to it
    pub timing: Option<Timing>,
}

pub type Timing = [i32; 4];

/// What a motor needs from the chip that drives it: a number for each of its kind's [`Knob`]s, in their order. What's
/// past them is 0.
pub type Drive = [i32; 5];

/// One of a motor's values. A choice has a number for each of its options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Knob {
    pub name: &'static str,
    pub least: i32,
    /// for volts it's the most that a motor on the list can take, so that no value here can harm one of those
    pub most: i32,
    pub step: i32,
}

/// A motor whose values are known. The first of each kind is what the firmware has built in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownMotor {
    pub name: &'static str,
    pub kind: MotorKind,
    pub drive: Drive,
}

const fn knob(name: &'static str, least: i32, most: i32, step: i32) -> Knob {
    Knob { name, least, most, step }
}

/// Millivolts, Hz, then the chip's own numbers.
const LRA: [Knob; 5] = [
    knob("rated", 500, 1_800, 50),
    knob("peak", 500, 1_850, 50),
    knob("resonance", 140, 300, 1),
    knob("brake", 0, 7, 1),
    knob("gain", 0, 3, 1),
];

/// Each is the chip's own number. The drive time is 1 more than that, and 0 goes by the resonance.
pub const TIMING: [Knob; 4] = [
    knob("driveTime", 0, 32, 1),
    knob("sampleTime", 0, 3, 1),
    knob("blankingTime", 0, 3, 1),
    knob("dissipationTime", 0, 3, 1),
];

/// What the firmware has built in.
pub const OWN_TIMING: Timing = [0, 3, 1, 1];

/// Millivolts, the library by the chip's number, and ms more or less than that has.
const ERM: [Knob; 4] = [
    knob("volts", 1_000, 3_000, 50),
    knob("spinUp", 2, 5, 1),
    knob("overdrive", -100, 100, 5),
    knob("braking", -100, 100, 5),
];

/// One that takes more volts than these also needs a higher `most` above.
pub const MOTORS: [KnownMotor; 2] = [
    // 1.8 Vrms rated, 1.85 Vrms at most, 235 Hz
    KnownMotor { name: "vg0832012", kind: MotorKind::Lra, drive: [1_800, 1_850, 235, 3, 1] },
    // type 1020 to 1034: 3 V rated
    KnownMotor { name: "coin10mm", kind: MotorKind::Erm, drive: [3_000, 3, 0, 0, 0] },
];

/// One key's haptic. What it leaves out comes from its layer's, then the layer below's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyHaptic {
    pub effect: Option<HapticEffect>,
    pub when: Option<HapticWhen>,
}

/// A layer's haptics, for whatever has none of its own. What it leaves out comes from the layer below, then from the
/// keyboard's own settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayerHaptic {
    /// the rings
    pub ring: Option<HapticEffect>,
    /// the upper top encoders
    pub upper: Option<HapticEffect>,
    /// the lower top encoders
    pub lower: Option<HapticEffect>,
    pub keys: Option<HapticEffect>,
    pub when: Option<HapticWhen>,
}

impl HapticWhen {
    pub const ALL: [(&'static str, HapticWhen); 3] =
        [("press", HapticWhen::Press), ("both", HapticWhen::Both), ("release", HapticWhen::Release)];
}

impl MotorKind {
    pub const ALL: [(&'static str, MotorKind); 2] = [("lra", MotorKind::Lra), ("erm", MotorKind::Erm)];

    pub fn knobs(self) -> &'static [Knob] {
        match self {
            MotorKind::Lra => &LRA,
            MotorKind::Erm => &ERM,
        }
    }

    pub fn built_in(self) -> Drive {
        MOTORS.iter().find(|motor| motor.kind == self).expect("there's one of each").drive
    }
}

impl HapticMotor {
    /// One whose firmware has the values built in.
    pub const fn only(kind: MotorKind) -> HapticMotor {
        HapticMotor { kind, drive: None, timing: None }
    }

    /// The motor on the list with these values.
    pub fn known(&self) -> Option<&'static KnownMotor> {
        let has_own = self.timing.is_none_or(|timing| timing == OWN_TIMING);
        MOTORS.iter().find(|motor| has_own && motor.kind == self.kind && Some(motor.drive) == self.drive)
    }

    /// The same for firmware that can be set to a timing, or can't. One that it can't have stays, to be refused.
    pub fn for_firmware(self, has_timing: bool) -> HapticMotor {
        let timing = self.timing.unwrap_or(OWN_TIMING);
        HapticMotor { timing: (has_timing || timing != OWN_TIMING).then_some(timing), ..self }
    }

    /// More volts than a motor can take would harm it, so the keyboard never gets those.
    pub fn check(self) -> Result<HapticMotor, String> {
        let Some(drive) = self.drive else { return Ok(self) };
        let timing = TIMING.iter().zip(self.timing.unwrap_or(OWN_TIMING));
        for (Knob { name, least, most, step }, value) in self.kind.knobs().iter().zip(drive).chain(timing) {
            if !(*least..=*most).contains(&value) {
                return Err(format!("{name} can't be {value}, only {least} to {most}"));
            }
            if (value - least) % step != 0 {
                return Err(format!("{name} can't be {value}, as it's in steps of {step}"));
            }
        }
        let [rated, peak, ..] = drive;
        if self.kind == MotorKind::Lra && peak < rated {
            return Err(format!("the peak voltage, {peak} mV, can't be under the rated {rated} mV"));
        }
        Ok(self)
    }
}

impl HapticEffect {
    pub const OFF: &'static str = "OFF";
    /// How many there are, `OFF` among them.
    pub const COUNT: usize = EFFECTS.len();

    /// Every effect's name, `OFF` first, each at its number.
    pub fn names() -> impl Iterator<Item = &'static str> {
        std::iter::once(Self::OFF).chain(EFFECTS.into_iter().skip(1))
    }

    /// By its number to the haptic chip.
    pub fn from_number(number: u8) -> Option<HapticEffect> {
        Self::names().nth(number.into()).map(|name| HapticEffect(name.into()))
    }

    /// Its number to the haptic chip; 0 is off.
    pub fn number(&self) -> Result<u8, String> {
        Self::names()
            .position(|n| n == self.0)
            .map(|i| i as u8)
            .ok_or_else(|| format!("{} isn't OFF or one of the haptic effects", self.0))
    }
}

impl LayerHaptic {
    /// The rings', upper encoders', lower encoders' and keys' effects, then when, as the keyboard numbers them.
    pub fn numbers(&self) -> Result<[Option<u8>; 5], String> {
        let LayerHaptic { ring, upper, lower, keys, when } = self;
        let effect = |e: &Option<HapticEffect>| e.as_ref().map(HapticEffect::number).transpose();
        Ok([effect(ring)?, effect(upper)?, effect(lower)?, effect(keys)?, when.map(|w| w as u8)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_motor_never_gets_more_than_it_can_take() {
        for known in MOTORS {
            let motor = HapticMotor { kind: known.kind, drive: Some(known.drive), timing: None };
            assert_eq!((motor.check(), motor.known()), (Ok(motor), Some(&known)));
            for (i, knob) in known.kind.knobs().iter().enumerate() {
                for wrong in [knob.least - knob.step, knob.most + knob.step] {
                    let mut drive = known.drive;
                    drive[i] = wrong;
                    assert!(HapticMotor { drive: Some(drive), ..motor }.check().is_err(), "{} {wrong}", knob.name);
                }
            }
        }
        let lra = |drive| HapticMotor { kind: MotorKind::Lra, drive: Some(drive), timing: None };
        let built_in = lra(MotorKind::Lra.built_in());
        assert!(HapticMotor { timing: Some(OWN_TIMING), ..built_in }.known().is_some());
        let slower = HapticMotor { timing: Some([17, 3, 1, 1]), ..built_in };
        assert_eq!((slower.check(), slower.known()), (Ok(slower), None));
        assert!(HapticMotor { timing: Some([33, 3, 1, 1]), ..built_in }.check().unwrap_err().contains("driveTime"));
        assert_eq!(built_in.for_firmware(true).for_firmware(false), built_in);
        assert_eq!(slower.for_firmware(false), slower, "so that it's said that it can't be");
        assert!(lra([1_500, 1_400, 235, 3, 1]).check().unwrap_err().contains("can't be under"));
        assert!(lra([1_501, 1_800, 235, 3, 1]).check().unwrap_err().contains("steps of 50"));
        assert_eq!(lra([1_500, 1_600, 235, 3, 1]).known(), None);
    }

    #[test]
    fn effects_by_name() {
        let number = |name: &str| HapticEffect(name.into()).number();
        assert_eq!(number("OFF"), Ok(0));
        assert_eq!(number("STRONG_CLICK_100"), Ok(1));
        assert_eq!(HapticEffect::from_number(1), Some(HapticEffect("STRONG_CLICK_100".into())));
        assert_eq!(HapticEffect::from_number(EFFECTS.len() as u8), None);
        assert_eq!(HapticEffect::names().count(), EFFECTS.len());
        // it has one name, OFF
        assert!(number("CLEAR_SEQUENCE").is_err());
        assert!(number("strong_click_100").is_err());
    }
}
