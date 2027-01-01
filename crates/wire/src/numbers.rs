//! What a layer sets, as the boards' numbers. It's the same for every kind of layer; only how the numbers are packed
//! differs. Leaving something out is a number too, so whatever packs them can't forget it.

use std::collections::BTreeMap;

use model::{
    Animation, Colour, Device, Hs, KeyHaptic, Layer, LayerField, LayerValue, Led, Lookup, PartAnimation, PartField,
    PartId, PartKind, PartValue, Place, Problem, TRANSPARENT, TrackballNumbers, Turn, screen_label, target_bits,
};

use crate::gaps::{FROM_SCROLL_SPEED, Gap, NO_SCROLL_SPEED, Of, gap};

/// Something a layer can set: a field of its own, or of a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    Own(LayerField),
    Of(PartId, PartField),
}

/// What a field is set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Keycode(u16),
    Led(LedNumber),
    Animation(Option<Animation>),
    Turn(Option<Turn>),
    /// a key's effect, and when it plays
    KeyHaptic(Option<u8>, Option<u8>),
    TurnHaptic(Option<u8>),
    Label([u8; 8]),
    Colour(Option<Hs>),
    /// a layer's own, with its targets' bits
    LayerAnimation(Option<(Animation, u8)>),
    Trackball(TrackballNumbers),
    LayerHaptic([Option<u8>; 5]),
    /// only the app shows it
    AppsOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedNumber {
    /// what the layer below shows
    Unset,
    Off,
    Base,
    Colour(Hs),
}

/// What a board has been given for a layer.
pub type Given = BTreeMap<Field, Number>;

/// Something made for a board, and what had to be left out of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Built<T> {
    pub made: T,
    pub problems: Vec<Problem>,
}

impl Field {
    pub fn all() -> impl Iterator<Item = Field> {
        let parts = PartId::all().flat_map(|part| part.fields().iter().map(move |field| Field::Of(part, *field)));
        LayerField::ALL.iter().map(|field| Field::Own(*field)).chain(parts)
    }

    pub fn on(self, layer: &str) -> Place {
        match self {
            Field::Own(field) => Place::Setting(layer.into(), field),
            Field::Of(part, field) => Place::Part(layer.into(), part, field),
        }
    }

    /// Whether two layers set it to the same.
    pub fn is_same(self, a: &Layer, b: &Layer) -> bool {
        match self {
            Field::Own(field) => a.settings.get(field) == b.settings.get(field),
            Field::Of(part, field) => a.get(part, field) == b.get(part, field),
        }
    }

    /// An animation, or something else that goes with the animations.
    pub fn is_animation(self) -> bool {
        matches!(self, Field::Own(LayerField::Animation) | Field::Of(_, PartField::Animation | PartField::Turn))
    }
}

impl Number {
    /// What a layer has that doesn't set this.
    pub fn unset(field: Field) -> Number {
        match field {
            Field::Own(LayerField::Label) => Number::Label([0; 8]),
            Field::Own(LayerField::Colour) => Number::Colour(None),
            Field::Own(LayerField::Animation) => Number::LayerAnimation(None),
            Field::Own(LayerField::Trackball) => Number::Trackball(Default::default()),
            Field::Own(LayerField::Haptic) => Number::LayerHaptic(Default::default()),
            Field::Of(_, PartField::Key | PartField::Ccw | PartField::Cw) => Number::Keycode(TRANSPARENT),
            Field::Of(_, PartField::Led | PartField::CcwLed | PartField::CwLed) => Number::Led(LedNumber::Unset),
            Field::Of(_, PartField::Animation) => Number::Animation(None),
            Field::Of(_, PartField::Turn) => Number::Turn(None),
            Field::Of(_, PartField::Haptic) => Number::KeyHaptic(None, None),
            Field::Of(_, PartField::CcwHaptic | PartField::CwHaptic) => Number::TurnHaptic(None),
            Field::Of(_, PartField::Label) => Number::AppsOnly,
        }
    }

    /// What a layer sets this to, or why that can't go to a board.
    pub fn of(look: &Lookup, layer: &Layer, field: Field) -> Result<Number, String> {
        match field {
            Field::Own(LayerField::Label) => Ok(Number::Label(label_bytes(&layer.screen_label()))),
            Field::Own(own) => {
                layer.settings.get(own).map_or(Ok(Self::unset(field)), |value| Self::of_layer(look, value))
            }
            Field::Of(part, of) => match layer.get(part, of) {
                None => Ok(Self::unset(field)),
                Some(value) => match gap(look, &layer.when, part, &value) {
                    Some(Gap { what, why, of: Of::Stopped(_), .. }) => {
                        Err(format!("{what} isn't possible on this layer: {why}"))
                    }
                    _ => Self::of_part(look, part, value),
                },
            },
        }
    }

    fn of_layer(look: &Lookup, value: LayerValue) -> Result<Number, String> {
        Ok(match value {
            LayerValue::Label(label) => Number::Label(label_bytes(&screen_label("", Some(&label)))),
            LayerValue::Colour(colour) => Number::Colour(Some(look.colour(&colour)?)),
            LayerValue::Animation(own) if look.is_volume(&own.preset) => return Err(ONLY_ENCODERS.into()),
            LayerValue::Animation(own) => {
                Number::LayerAnimation(Some((look.animation(&own.preset, &own.tuning)?, target_bits(&own.targets)?)))
            }
            LayerValue::Trackball(trackball) => {
                let has_scroll = [&trackball.right, &trackball.left].iter().any(|ball| ball.scroll_cpi.is_some());
                if has_scroll && !look.board.has_scroll_speed {
                    return Err(format!("{NO_SCROLL_SPEED} isn't possible: {FROM_SCROLL_SPEED}"));
                }
                Number::Trackball(trackball.numbers()?)
            }
            LayerValue::Haptic(haptic) => Number::LayerHaptic(haptic.numbers()?),
        })
    }

    fn of_part(look: &Lookup, part: PartId, value: PartValue) -> Result<Number, String> {
        let device = if part.kind() == PartKind::Pedal { Device::Pedals } else { Device::Keyboard };
        let is_new = match device {
            Device::Keyboard => look.board.has_layer_files,
            Device::Pedals => !look.board.has_older_pedals(),
        };
        Ok(match value {
            PartValue::Key(k) | PartValue::Ccw(k) | PartValue::Cw(k) => Number::Keycode(look.keycode(&k, device)?),
            PartValue::Led(led) | PartValue::CcwLed(led) | PartValue::CwLed(led) => Number::Led(match led {
                Led::Off => LedNumber::Off,
                Led::Base => LedNumber::Base,
                // a led has a hue and a saturation, and black is neither
                Led::Colour(Colour::Named(name)) if is_new && name == "BLACK" => LedNumber::Off,
                Led::Colour(colour) => LedNumber::Colour(look.colour(&colour)?),
            }),
            PartValue::Animation(own) if look.is_volume(&own.preset) && part.kind() != PartKind::Encoder => {
                return Err(ONLY_ENCODERS.into());
            }
            PartValue::Animation(PartAnimation { preset, tuning }) => {
                Number::Animation(Some(look.animation(&preset, &tuning)?))
            }
            PartValue::Turn(turn) => Number::Turn(Some(turn)),
            PartValue::Haptic(KeyHaptic { effect, when }) => {
                Number::KeyHaptic(effect.map(|e| e.number()).transpose()?, when.map(|w| w as u8))
            }
            PartValue::CcwHaptic(effect) | PartValue::CwHaptic(effect) => Number::TurnHaptic(Some(effect.number()?)),
            PartValue::Label(_) => Number::AppsOnly,
        })
    }
}

const ONLY_ENCODERS: &str = "only an encoder can show the volume";

/// A label with zeros after it.
fn label_bytes(label: &str) -> [u8; 8] {
    let mut bytes = [0; 8];
    bytes.iter_mut().zip(label.bytes()).for_each(|(to, from)| *to = from);
    bytes
}

/// The keyboard's bytes for a led. A colour that has the same bytes as one of the others is that one there.
impl LedNumber {
    pub fn bytes(self) -> [u8; 2] {
        match self {
            LedNumber::Unset => [255, 255],
            LedNumber::Off => [254, 255],
            LedNumber::Base => [0, 0],
            LedNumber::Colour(Hs(h, s)) => [h, s],
        }
    }

    pub fn read(bytes: [u8; 2]) -> LedNumber {
        match bytes {
            [255, 255] => LedNumber::Unset,
            [254, 255] => LedNumber::Off,
            [0, 0] => LedNumber::Base,
            [h, s] => LedNumber::Colour(Hs(h, s)),
        }
    }
}

/// A colour's numbers where three pairs mean something else ([`LedNumber`]). Those become the colour next to them: a red,
/// or white, which has every hue.
pub fn as_colour(hs: Hs) -> Hs {
    match hs {
        Hs(255, 255) => Hs(0, 255),
        Hs(254, 255) => Hs(253, 255),
        Hs(0, 0) => Hs(1, 0),
        other => other,
    }
}

/// The different animations that something holds, each at its number.
pub struct Table {
    pub animations: Vec<Animation>,
    room: usize,
}

impl Table {
    pub fn new(room: usize) -> Table {
        Table { animations: Vec::new(), room }
    }

    /// An animation's number, which is a new one if it isn't there yet.
    pub fn number(&mut self, animation: Animation) -> Result<u8, String> {
        let at = self.animations.iter().position(|a| *a == animation).unwrap_or(self.animations.len());
        if at == self.room {
            return Err(format!("there's only room for {} different animations", self.room));
        }
        if at == self.animations.len() {
            self.animations.push(animation);
        }
        Ok(at as u8)
    }
}

/// An animation from a board's bytes; `None` for one that it can't show.
pub fn read_animation(
    effect: u8,
    depth: u8,
    period: u16,
    colours: [Hs; 2],
    flags: u8,
    rest: Option<Hs>,
) -> Option<Animation> {
    let effect = model::Effect::ALL.into_iter().find(|(_, e)| *e as u8 == effect)?.1;
    Animation::from_numbers(effect, (period, depth, flags), colours, rest)
}
