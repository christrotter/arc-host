use crate::{Colour, Hs};

/// A led animation effect, with the firmware's number for it (its `led_anims.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effect {
    Breathe = 1,
    Pulse,
    Blink,
    Construction,
    Rainbow,
    /// a VU meter of the computer's volume, on an encoder that changes it, in three colours from quiet to loud
    Volume,
}

/// An animation that every keyboard has, without a preset in its setup: the computer's volume.
pub const VOLUME: &str = "volume";

impl Effect {
    pub const ALL: [(&'static str, Effect); 6] = [
        ("breathe", Effect::Breathe),
        ("pulse", Effect::Pulse),
        ("blink", Effect::Blink),
        ("construction", Effect::Construction),
        ("rainbow", Effect::Rainbow),
        ("volume", Effect::Volume),
    ];

    /// The period (ms), depth (%) and colour it has when nothing says otherwise.
    fn defaults(self) -> (u16, u8, Option<Hs>) {
        match self {
            Effect::Breathe => (3000, 60, None),
            Effect::Pulse => (1500, 60, None),
            Effect::Blink => (1000, 60, None),
            Effect::Construction => (1500, 100, Some(Hs(43, 255))), // yellow
            Effect::Rainbow => (4000, 100, None),
            Effect::Volume => (0, 0, Some(Hs(85, 255))), // green; what isn't a colour is in `volume`
        }
    }
}

/// The volume's, when nothing says otherwise: its middle and loudest colours, its brightness, and how much of that the
/// leds after the volume have.
const YELLOW: Hs = Hs(43, 255);
const RED: Hs = Hs(0, 255);
const BRIGHTNESS: u32 = 60;
const DIM: u32 = 70;
const WHITE: Hs = Hs(1, 0);
/// From here on the firmware's number for the leds after the volume is one colour's brightness.
const ONE_COLOUR: u8 = 101;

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
    /// the volume's loudest colour
    pub colour3: Option<Colour>,
    /// the volume's, 1-100 %
    pub brightness: Option<u32>,
    /// the volume's leds that it doesn't reach, 0-100 % of the brightness
    pub dim: Option<u32>,
    /// what those leds show
    pub rest: Option<Rest>,
    /// with [`Rest::Colour`]: which, or off, and its brightness, 0-100 %
    pub rest_colour: Option<RestColour>,
    pub rest_brightness: Option<u32>,
}

/// What the leds that the volume doesn't reach show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rest {
    /// their own colours, dimmed
    Dim,
    /// all the same one
    Colour,
}

impl Rest {
    pub const ALL: [(&'static str, Rest); 2] = [("dim", Rest::Dim), ("colour", Rest::Colour)];
}

/// The one colour of the leds after the volume.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RestColour {
    /// whatever the brightness
    Off,
    Colour(Colour),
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
    /// the volume's, which has no cycle
    pub volume: Option<Volume>,
}

/// What only the volume has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    pub colour3: Hs,
    /// in %
    pub brightness: u8,
    pub after: After,
}

/// The leds that the volume doesn't reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// in % of the brightness
    Dim(u8),
    /// with its own brightness in %
    Colour(Hs, u8),
}

impl Animation {
    /// A preset with a part's or a layer's own tuning over it.
    pub fn new(
        preset: &Preset,
        tuning: &Tuning,
        colour: impl Fn(&Colour) -> Result<Hs, String>,
    ) -> Result<Animation, String> {
        let (period, depth, default_colour) = preset.effect.defaults();
        let is_volume = preset.effect == Effect::Volume;
        let period = match tuning.period.or(preset.tuning.period) {
            _ if is_volume => period,
            None => period,
            Some(ms @ 200..=20_000) => ms as u16,
            Some(ms) => return Err(format!("its period is 200-20,000 ms, not {ms}")),
        };
        let depth = match tuning.depth.or(preset.tuning.depth) {
            _ if is_volume => depth,
            None => depth,
            Some(percent @ 0..=100) => percent as u8,
            Some(percent) => return Err(format!("its depth is 0-100 %, not {percent}")),
        };
        let look_up =
            |c: &Option<Colour>, default: &Option<Colour>| c.as_ref().or(default.as_ref()).map(&colour).transpose();
        let volume = || {
            let brightness = match tuning.brightness.or(preset.tuning.brightness).unwrap_or(BRIGHTNESS) {
                percent @ 1..=100 => percent as u8,
                percent => return Err(format!("its brightness is 1-100 %, not {percent}")),
            };
            let dim = match tuning.dim.or(preset.tuning.dim).unwrap_or(DIM) {
                percent @ 0..=100 => percent as u8,
                percent => return Err(format!("it's dimmed to 0-100 %, not {percent}")),
            };
            let one = match tuning.rest_brightness.or(preset.tuning.rest_brightness).unwrap_or(BRIGHTNESS) {
                percent @ 0..=100 => percent as u8,
                percent => return Err(format!("the brightness after the volume is 0-100 %, not {percent}")),
            };
            // the keyboard takes no 0 for the two of them, and every hue without saturation is the same white
            let not_0 = |hs| if hs == Hs(0, 0) { WHITE } else { hs };
            let (rest_colour, one) = match tuning.rest_colour.as_ref().or(preset.tuning.rest_colour.as_ref()) {
                None => (WHITE, one),
                Some(RestColour::Off) => (WHITE, 0),
                Some(RestColour::Colour(own)) => (colour(own)?, one),
            };
            let after = match tuning.rest.or(preset.tuning.rest).unwrap_or(Rest::Dim) {
                Rest::Dim => After::Dim(dim),
                Rest::Colour => After::Colour(not_0(rest_colour), one),
            };
            let colour3 = look_up(&tuning.colour3, &preset.tuning.colour3)?.unwrap_or(RED);
            Ok(Volume { colour3: not_0(colour3), brightness, after })
        };
        Ok(Animation {
            effect: preset.effect,
            period,
            depth,
            colour: look_up(&tuning.colour, &preset.tuning.colour)?.or(default_colour),
            colour2: look_up(&tuning.colour2, &preset.tuning.colour2)?.or(is_volume.then_some(YELLOW)),
            stagger: !is_volume && tuning.stagger.or(preset.tuning.stagger).unwrap_or(false),
            volume: is_volume.then(volume).transpose()?,
        })
    }

    /// Its period, depth and flags as the firmware has them (`led_anim_t`), which for the volume are its third colour,
    /// its brightness and what's after the volume.
    pub fn numbers(&self) -> (u16, u8, u8) {
        match self.volume {
            Some(Volume { colour3: Hs(h, s), brightness, after }) => {
                let after = match after {
                    After::Dim(percent) => percent,
                    After::Colour(_, percent) => ONE_COLOUR + percent,
                };
                (u16::from_be_bytes([h, s]), brightness, after)
            }
            None => (self.period, self.depth, self.flags()),
        }
    }

    /// The one colour of the leds after the volume, if that's what they show.
    pub fn rest_colour(&self) -> Option<Hs> {
        match self.volume?.after {
            After::Colour(hs, _) => Some(hs),
            After::Dim(_) => None,
        }
    }

    /// What the firmware's numbers mean, the other way round from `numbers` and `rest_colour`. `None` if it takes no such.
    pub fn from_numbers(
        effect: Effect,
        (period, depth, flags): (u16, u8, u8),
        colours: [Hs; 2],
        rest: Option<Hs>,
    ) -> Option<Animation> {
        if period == 0 || depth > 100 {
            return None;
        }
        let [h, s] = period.to_be_bytes();
        let [one, two] = colours;
        if effect == Effect::Volume {
            let after = match (flags.checked_sub(ONE_COLOUR), rest) {
                (None, None) => After::Dim(flags),
                (Some(percent @ 0..=100), Some(hs)) => After::Colour(hs, percent),
                _ => return None,
            };
            let volume = Some(Volume { colour3: Hs(h, s), brightness: depth, after });
            let (colour, colour2) = (Some(one), Some(two));
            return Some(Animation { effect, period: 0, depth: 0, colour, colour2, stagger: false, volume });
        }
        if flags > 7 || rest.is_some() {
            return None;
        }
        let colour = (flags & 2 != 0).then_some(one);
        let colour2 = (flags & 4 != 0).then_some(two);
        Some(Animation { effect, period, depth, colour, colour2, stagger: flags & 1 != 0, volume: None })
    }

    /// `LED_ANIM_*`
    fn flags(&self) -> u8 {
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
                stagger: false,
                volume: None,
            })
        );
        let works =
            Animation::new(&preset(Effect::Construction, Tuning::default()), &Tuning::default(), colour).unwrap();
        assert_eq!((works.colour, works.flags()), (Some(Hs(43, 255)), 2));
    }

    #[test]
    fn the_volume_has_a_brightness_and_no_cycle() {
        let volume = preset(Effect::Volume, Tuning::default());
        let slow = Tuning { period: Some(500), depth: Some(5), stagger: Some(true), ..Default::default() };
        let plain = Animation::new(&volume, &slow, colour).unwrap();
        assert_eq!((plain.colour, plain.colour2), (Some(Hs(85, 255)), Some(Hs(43, 255))));
        assert_eq!(plain.volume, Some(Volume { colour3: Hs(0, 255), brightness: 60, after: After::Dim(70) }));
        assert_eq!(plain.numbers(), (255, 60, 70));
        let colours = [Hs(85, 255), Hs(43, 255)];
        assert_eq!(Animation::from_numbers(Effect::Volume, plain.numbers(), colours, None), Some(plain));
        let why = |tuning| Animation::new(&volume, &tuning, colour).unwrap_err();
        let dim = |dim| Tuning { dim: Some(dim), ..Default::default() };
        assert_eq!(Animation::new(&volume, &dim(0), colour).unwrap().numbers(), (255, 60, 0));
        assert_eq!(why(dim(101)), "it's dimmed to 0-100 %, not 101");
        assert_eq!(why(Tuning { brightness: Some(0), ..Default::default() }), "its brightness is 1-100 %, not 0");
        // a white one is never the 0 that the keyboard refuses
        let white = Tuning { colour3: Some(Colour::Hs(Hs(0, 0))), ..Default::default() };
        assert_eq!(Animation::new(&volume, &white, colour).unwrap().numbers().0, 256);
        let breathe = Animation::new(&preset(Effect::Breathe, Tuning::default()), &dim(5), colour).unwrap();
        assert_eq!(breathe.volume, None);
    }

    #[test]
    fn after_the_volume_there_can_be_one_colour() {
        let volume = preset(Effect::Volume, Tuning::default());
        let one = Tuning { rest: Some(Rest::Colour), dim: Some(5), ..Default::default() };
        let white = Animation::new(&volume, &one, colour).unwrap();
        assert_eq!((white.numbers().2, white.rest_colour()), (161, Some(Hs(1, 0))));
        let blue = Some(RestColour::Colour(Colour::Hs(Hs(170, 255))));
        // off by name is off, however bright a colour would be
        let black = Tuning { rest_colour: Some(RestColour::Off), rest_brightness: Some(60), ..one.clone() };
        assert_eq!(Animation::new(&volume, &black, colour).unwrap().numbers().2, 101);
        let off = Tuning { rest_colour: blue.clone(), rest_brightness: Some(0), ..one.clone() };
        let off = Animation::new(&volume, &off, colour).unwrap();
        assert_eq!((off.numbers().2, off.rest_colour()), (101, Some(Hs(170, 255))));
        let colours = [Hs(85, 255), Hs(43, 255)];
        assert_eq!(Animation::from_numbers(Effect::Volume, off.numbers(), colours, off.rest_colour()), Some(off));
        assert_eq!(Animation::from_numbers(Effect::Volume, off.numbers(), colours, None), None);
        // it only counts when it's asked for
        let kept = Tuning { rest: None, rest_colour: blue, ..one.clone() };
        assert_eq!(Animation::new(&volume, &kept, colour).unwrap().numbers().2, 5);
        let why = Animation::new(&volume, &Tuning { rest_brightness: Some(101), ..one }, colour).unwrap_err();
        assert_eq!(why, "the brightness after the volume is 0-100 %, not 101");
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
