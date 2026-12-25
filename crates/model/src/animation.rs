use crate::{Colour, Hs};

/// A led animation effect, with the firmware's number for it (its `led_anims.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effect {
    Breathe = 1,
    Pulse,
    Blink,
    Construction,
    Rainbow,
}

impl Effect {
    pub const ALL: [(&'static str, Effect); 5] = [
        ("breathe", Effect::Breathe),
        ("pulse", Effect::Pulse),
        ("blink", Effect::Blink),
        ("construction", Effect::Construction),
        ("rainbow", Effect::Rainbow),
    ];

    /// The period (ms), depth (%) and colour it has when nothing says otherwise.
    fn defaults(self) -> (u16, u8, Option<Hs>) {
        match self {
            Effect::Breathe => (3000, 60, None),
            Effect::Pulse => (1500, 60, None),
            Effect::Blink => (1000, 60, None),
            Effect::Construction => (1500, 100, Some(Hs(43, 255))), // yellow
            Effect::Rainbow => (4000, 100, None),
        }
    }
}

/// What can be changed about an effect.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tuning {
    /// 200-20,000 ms
    pub period: Option<u32>,
    /// 0-100 %
    pub depth: Option<u32>,
    pub colour: Option<Colour>,
    pub colour2: Option<Colour>,
    /// each led a little after the one before
    pub stagger: Option<bool>,
}

/// An animation under a name of its own, for any layer to use.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub effect: Effect,
    pub tuning: Tuning,
}

/// A part's animation: a preset by name, tuned or not.
#[derive(Clone, Debug, PartialEq)]
pub struct PartAnimation {
    pub preset: String,
    pub tuning: Tuning,
}

/// A layer's own animation.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerAnimation {
    pub preset: String,
    pub tuning: Tuning,
    /// what it runs on; the leds and the fin when it doesn't say
    pub targets: Option<Vec<Target>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// the leds that show a lower layer's colour through this one
    Leds = 1,
    /// the layer's fin
    Fin = 2,
    /// WLED's layer segment
    Wled = 4,
}

impl Target {
    pub const ALL: [(&'static str, Target); 3] = [("leds", Target::Leds), ("fin", Target::Fin), ("wled", Target::Wled)];
}

/// How an encoder's leds show a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Turn {
    Sides = 1,
    Meter,
}

impl Turn {
    pub const ALL: [(&'static str, Turn); 2] = [("sides", Turn::Sides), ("meter", Turn::Meter)];
}

/// An animation with every name looked up and every default filled in, as the keyboard takes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Animation {
    pub effect: Effect,
    pub period: u16,
    pub depth: u8,
    pub colour: Option<Hs>,
    pub colour2: Option<Hs>,
    pub stagger: bool,
}

impl Animation {
    /// A preset with a part's or a layer's own tuning over it.
    pub fn new(
        preset: &Preset,
        tuning: &Tuning,
        colour: impl Fn(&Colour) -> Result<Hs, String>,
    ) -> Result<Animation, String> {
        let (period, depth, default_colour) = preset.effect.defaults();
        let period = match tuning.period.or(preset.tuning.period) {
            None => period,
            Some(ms @ 200..=20_000) => ms as u16,
            Some(ms) => return Err(format!("its period is 200-20,000 ms, not {ms}")),
        };
        let depth = match tuning.depth.or(preset.tuning.depth) {
            None => depth,
            Some(percent @ 0..=100) => percent as u8,
            Some(percent) => return Err(format!("its depth is 0-100 %, not {percent}")),
        };
        let look_up =
            |c: &Option<Colour>, default: &Option<Colour>| c.as_ref().or(default.as_ref()).map(&colour).transpose();
        Ok(Animation {
            effect: preset.effect,
            period,
            depth,
            colour: look_up(&tuning.colour, &preset.tuning.colour)?.or(default_colour),
            colour2: look_up(&tuning.colour2, &preset.tuning.colour2)?,
            stagger: tuning.stagger.or(preset.tuning.stagger).unwrap_or(false),
        })
    }

    /// Its flags as the firmware has them (`LED_ANIM_*`).
    pub fn flags(&self) -> u8 {
        u8::from(self.stagger) | u8::from(self.colour.is_some()) << 1 | u8::from(self.colour2.is_some()) << 2
    }
}

/// A layer's own animation's targets as the firmware's bits.
pub fn target_bits(targets: &Option<Vec<Target>>) -> Result<u8, String> {
    let Some(list) = targets else { return Ok(Target::Leds as u8 | Target::Fin as u8) };
    let bits = list.iter().fold(0, |bits, t| bits | *t as u8);
    match bits.count_ones() as usize {
        0 => Err("it runs on nothing".into()),
        n if n < list.len() => Err("a target is listed twice".into()),
        _ => Ok(bits),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colour(c: &Colour) -> Result<Hs, String> {
        match c {
            Colour::Hs(hs) => Ok(*hs),
            Colour::Named(n) => crate::qmk_colour(n).ok_or(format!("no colour {n}")),
        }
    }
    fn preset(effect: Effect, tuning: Tuning) -> Preset {
        Preset { effect, tuning }
    }

    #[test]
    fn a_parts_tuning_goes_over_the_presets_and_the_effects_defaults_under_both() {
        let slow = preset(Effect::Breathe, Tuning { period: Some(6000), stagger: Some(true), ..Default::default() });
        let tuned = Tuning {
            depth: Some(20),
            stagger: Some(false),
            colour2: Some(Colour::Named("red".into())),
            ..Default::default()
        };
        assert_eq!(
            Animation::new(&slow, &tuned, colour),
            Ok(Animation {
                effect: Effect::Breathe,
                period: 6000,
                depth: 20,
                colour: None,
                colour2: Some(Hs(0, 255)),
                stagger: false
            })
        );
        let works =
            Animation::new(&preset(Effect::Construction, Tuning::default()), &Tuning::default(), colour).unwrap();
        assert_eq!((works.colour, works.flags()), (Some(Hs(43, 255)), 2));
    }

    #[test]
    fn bad_tuning_says_why() {
        let p = preset(Effect::Pulse, Tuning::default());
        let why = |t: Tuning| Animation::new(&p, &t, colour).unwrap_err();
        assert_eq!(why(Tuning { period: Some(100), ..Default::default() }), "its period is 200-20,000 ms, not 100");
        assert_eq!(why(Tuning { colour: Some(Colour::Named("MUD".into())), ..Default::default() }), "no colour MUD");
        assert_eq!(target_bits(&None), Ok(3));
        assert_eq!(target_bits(&Some(vec![Target::Wled, Target::Leds])), Ok(5));
        assert!(target_bits(&Some(vec![])).is_err());
        assert!(target_bits(&Some(vec![Target::Fin, Target::Fin])).is_err());
    }
}
