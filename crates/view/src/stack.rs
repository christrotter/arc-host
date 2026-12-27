//! What every part does and shows while a layer is on: as the layer has it, or as the bottom layer does under it.

use model::{
    Animation, Device, Effect, Hs, Layer, LayerField, Lookup, PartField, PartId, PartKind, PartValue, Target, When,
    is_volume,
};
use serde::Serialize;
use wire::gaps::shows_any_colour;
use wire::numbers::{Field, LedNumber, Number, as_colour};

use crate::words::hex;

/// The layers that are on, the top one first: the layer on show, then the bottom one.
pub struct Stack<'a> {
    pub look: &'a Lookup<'a>,
    pub layers: Vec<&'a Layer>,
}

/// What a led shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Led {
    /// none while it's dark, or shows the base effect, whose colour only the board knows
    pub colour: Option<String>,
    pub is_base: bool,
    /// whether the layer on show leaves it to what's below
    pub is_below: bool,
    pub moves: Option<Moves>,
    /// the layer whose animation it plays
    #[serde(skip)]
    pub animated_by: Option<usize>,
}

/// How a led's colour changes.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moves {
    /// how long one cycle takes, in ms
    pub period: u16,
    /// its colours, evenly spread over a cycle
    pub colours: Vec<String>,
    /// each led later than the one to its right, by one cycle over the whole board
    pub is_staggered: bool,
    /// as diagonal stripes that move over the board
    pub is_striped: bool,
}

/// How many colours a cycle is given in.
const COLOURS: u16 = 48;

/// The three things that an encoder's leds show: while it's still, and while it turns either way.
pub const LEDS: [PartField; 3] = [PartField::Led, PartField::CcwLed, PartField::CwLed];

impl Led {
    /// One that's lit and does nothing else.
    pub fn plain(colour: Hs) -> Led {
        Led { colour: Some(hex(colour)), is_base: false, is_below: false, moves: None, animated_by: None }
    }
}

impl<'a> Stack<'a> {
    pub fn new(look: &'a Lookup<'a>, top: &'a Layer) -> Stack<'a> {
        let bottom = look.setup.layers.iter().find(|layer| layer.when == When::Always && layer.name != top.name);
        Stack { look, layers: [Some(top), bottom].into_iter().flatten().collect() }
    }

    /// The first layer that sets it, and what to.
    pub fn first(&self, part: PartId, field: PartField) -> Option<(usize, PartValue)> {
        self.layers.iter().enumerate().find_map(|(at, layer)| Some((at, layer.get(part, field)?)))
    }

    /// Whether an encoder is volume up or down, by the first layer that says what it does.
    pub fn changes_volume(&self, part: PartId) -> bool {
        [PartField::Ccw, PartField::Cw].into_iter().any(|turn| match self.first(part, turn) {
            Some((_, PartValue::Ccw(keycode) | PartValue::Cw(keycode))) => {
                self.look.keycode(&keycode, Device::Keyboard).is_ok_and(is_volume)
            }
            _ => false,
        })
    }

    /// Whether the board that this is on takes every layer in the same way: the keyboard's firmware from 6.0, the pedals'
    /// from 2.0.
    fn takes_layers(&self, part: PartId) -> bool {
        match part.kind() {
            PartKind::Pedal => !self.look.board.has_older_pedals(),
            _ => self.look.board.has_layer_files,
        }
    }

    /// What a layer has the board do. A value that can't go to the board isn't there either.
    fn number(&self, at: usize, field: Field) -> Option<Number> {
        Number::of(self.look, self.layers[at], field).ok()
    }

    /// The first layer that says something about a led.
    fn first_led(&self, part: PartId, field: PartField) -> Option<(usize, LedNumber)> {
        (0..self.layers.len()).find_map(|at| {
            let any = shows_any_colour(self.look.board, &self.layers[at].when, part.kind());
            match self.number(at, Field::Of(part, field))? {
                Number::Led(LedNumber::Unset) => None,
                Number::Led(LedNumber::Colour(Hs(h, s))) if !any => Some((at, LedNumber::read([h, s]))),
                Number::Led(led) => Some((at, led)),
                _ => None,
            }
        })
    }

    fn animation(&self, at: usize, part: PartId) -> Option<Animation> {
        match self.number(at, Field::Of(part, PartField::Animation))? {
            Number::Animation(animation) => animation,
            _ => None,
        }
    }

    /// A layer's own animation, if it runs on this.
    fn own_animation(&self, at: usize, target: Target) -> Option<Animation> {
        match self.number(at, Field::Own(LayerField::Animation))? {
            Number::LayerAnimation(Some((animation, targets))) if targets & target as u8 != 0 => Some(animation),
            _ => None,
        }
    }

    /// A key's or a pedal's animation, by the layer that its colour is from: that layer's for it, or else one from a
    /// layer over that, which can be the layer's own, as stripes if they're construction's.
    fn animation_over(&self, part: PartId, from: usize) -> Option<(usize, Animation, bool)> {
        if let Some(animation) = self.animation(from, part) {
            return Some((from, animation, false));
        }
        (0..from).find_map(|at| {
            // older firmware plays it from an app layer only
            let is_alone = self.takes_layers(part) || self.layers[at].when.is_app();
            let alone = is_alone.then(|| self.animation(at, part)).flatten();
            let own = || Some((at, self.own_animation(at, Target::Leds)?, true));
            alone.map(|animation| (at, animation, false)).or_else(own)
        })
    }

    /// The template's colour for an encoder.
    fn encoders(&self, part: PartId, field: PartField) -> Option<Hs> {
        let colours = self.look.names.encoders.iter().find(|encoder| encoder.slot == part.name())?;
        // "up" is counter-clockwise on the left half and clockwise on the right (the firmware's `*_ENCODER_UP_CW`)
        let up = if part.name().starts_with('L') { PartField::CcwLed } else { PartField::CwLed };
        let [h, s, _] = match field {
            PartField::Led => colours.still,
            turn if turn == up => colours.up,
            _ => colours.down,
        };
        Some(Hs(h, s))
    }

    /// What one of a part's leds shows; for an encoder's turns, `field` says which.
    pub fn led(&self, part: PartId, field: PartField) -> Led {
        let found = self.first_led(part, field);
        let mut led = Led { colour: None, is_base: false, is_below: true, moves: None, animated_by: None };
        led.is_below = found.is_none_or(|(at, _)| at > 0);
        let hs = match (found, part.kind()) {
            (Some((_, LedNumber::Off)), _) => return led,
            (Some((_, LedNumber::Colour(hs))), _) => Some(hs),
            (_, PartKind::Encoder) => self.encoders(part, field),
            // the firmware's own colour for the logo (its `panel_colour`)
            (None, PartKind::Panel) if part.name().ends_with("LOGO") => Some(Hs(128, 255)),
            _ => None,
        };
        led.colour = hs.map(hex);
        led.is_base = hs.is_none();
        let animation = match part.kind() {
            PartKind::Panel => None,
            PartKind::Encoder if field != PartField::Led => None,
            PartKind::Encoder => {
                // a layer's volume is only there while the encoder changes that
                let has_volume = self.changes_volume(part);
                let counts = |of: &Animation| has_volume || of.effect != Effect::Volume;
                (0..self.layers.len()).find_map(|at| Some((at, self.animation(at, part).filter(counts)?, false)))
            }
            PartKind::Key | PartKind::Pedal => found.and_then(|(from, _)| self.animation_over(part, from)),
        };
        if let Some((at, mut animation, wave)) = animation {
            // white is a colour like any other then
            let real = |hs: Hs| if self.takes_layers(part) { as_colour(hs) } else { hs };
            animation.colour = animation.colour.map(real);
            led.moves = moves(&animation, hs.map(real), wave);
            led.animated_by = Some(at);
        }
        led
    }

    /// The layer's fin, and the lights between the pedals: the top layer's colour, or white if it has none. The mouse layer
    /// isn't shown on the fin, as it has one of its own.
    pub fn colour(&self, is_fin: bool) -> Led {
        let skipped = is_fin && self.layers[0].when == When::Trackball && self.layers.len() > 1;
        let at = usize::from(skipped);
        let hs = match self.number(at, Field::Own(LayerField::Colour)) {
            Some(Number::Colour(Some(hs))) => hs,
            _ => self.app_place_colour(at).unwrap_or(Hs(0, 0)),
        };
        let animation = self.own_animation(at, Target::Fin);
        Led {
            colour: Some(hex(hs)),
            is_base: false,
            is_below: skipped,
            moves: animation.as_ref().and_then(|animation| moves(animation, Some(hs), false)),
            animated_by: animation.map(|_| at),
        }
    }

    /// What an app layer without a colour has.
    fn app_place_colour(&self, at: usize) -> Option<Hs> {
        let place = self.look.setup.app_place.as_ref().filter(|_| self.layers[at].when.is_app())?;
        self.look.colour(place.colour.as_ref()?).ok()
    }
}

/// An animation on a led of this colour, as the firmware's `led_anim_rgb` has it. White, which is how the keyboard says
/// base effect, stays as it is but for a rainbow. (Newer firmware has other numbers for white.)
pub fn moves(animation: &Animation, led: Option<Hs>, wave: bool) -> Option<Moves> {
    let Animation { effect, period, depth, colour, colour2, stagger, volume: _ } = *animation;
    let Hs(hue, saturation) = colour.or(led).unwrap_or(Hs(0, 0));
    if effect == Effect::Volume || effect != Effect::Rainbow && Hs(hue, saturation) == Hs(0, 0) {
        return None;
    }
    let towards = colour2.map_or([0.0; 3], rgb);
    let at = |step: u16| {
        let phase = f32::from(step) / f32::from(COLOURS);
        let far = match effect {
            Effect::Rainbow => {
                let saturation = if saturation < 128 { 255 } else { saturation };
                return hex(Hs(hue.wrapping_add((phase * 256.0) as u8), saturation));
            }
            Effect::Breathe => (1.0 - (phase * std::f32::consts::TAU).cos()) / 2.0,
            Effect::Pulse if phase < 0.125 => 1.0 - phase * 8.0,
            Effect::Pulse => (phase - 0.125) / 0.875,
            Effect::Volume => return hex(Hs(hue, saturation)),
            Effect::Blink | Effect::Construction => f32::from(u8::from(phase >= 0.5)),
        };
        let far = far * f32::from(depth) / 100.0;
        let mut mixed = rgb(Hs(hue, saturation));
        mixed.iter_mut().zip(towards).for_each(|(from, to)| *from += (to - *from) * far);
        format!("#{}", mixed.map(|one| format!("{:02x}", one.round() as u8)).concat())
    };
    Some(Moves {
        period,
        colours: (0..COLOURS).map(at).collect(),
        is_staggered: stagger,
        is_striped: wave && effect == Effect::Construction,
    })
}

fn rgb(hs: Hs) -> [f32; 3] {
    let text = hex(hs);
    [1, 3, 5].map(|at| f32::from(u8::from_str_radix(&text[at..at + 2], 16).expect("it's hexadecimal")))
}
