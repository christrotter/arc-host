//! What the firmware can't do for a layer. The app says so next to the setting. The keyboard's from 6.0 and the pedals'
//! from 2.0 take every layer in the same way, which closes most of them.

use model::{Board, Colour, Hs, Led, Lookup, PartId, PartKind, PartValue, When};

pub struct Gap {
    pub on: Layers,
    /// which firmware has it
    pub with: Firmware,
    /// what can't be done
    pub what: &'static str,
    pub why: &'static str,
    pub of: Of,
}

/// What a gap is about.
#[derive(Clone, Copy)]
pub enum Of {
    /// values that aren't sent. Whatever makes the packets reports them
    Stopped(Values),
    /// values that are sent, and show as something else
    Changed(Values),
    /// how many there can be, or something that isn't a value
    Other,
}

type Values = fn(&Lookup, PartId, &PartValue) -> bool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layers {
    Every,
    Apps,
    /// all but the apps'
    Others,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Firmware {
    Any,
    /// the keyboard's before 6.0
    Older,
    /// the keyboard's before 6.7
    BeforeVolume,
    /// the keyboard's 6.7, which has the volume without this
    BeforeVolumeRest,
    /// the keyboard's before 6.15
    BeforeScrollSpeed,
    /// the pedals' before 2.0
    OlderPedals,
}

const PLAIN_COLOUR: &str = "from an app layer, the keyboard takes any value here as a colour";
/// This one is stopped in `numbers.rs`, as it's about a part of a layer's setting.
pub const NO_SCROLL_SPEED: &str = "a speed for scrolling apart from a trackball's other one";
pub const FROM_SCROLL_SPEED: &str = "the keyboard can do it from firmware 6.15 on";
pub const ITS_OWN_LAYERS: &str = "the keyboard's layers and their order are part of its firmware";

/// The most of these the keyboard and the pedals take.
pub const MAX_ANIMATIONS: usize = 32;
pub const MAX_APP_ANIMATIONS: usize = 8;
pub const MAX_PEDAL_ANIMATIONS: usize = 8;
pub const MAX_APP_ENTRIES: usize = 255;
pub const MAX_LIVE_CELLS: usize = 64;

pub const GAPS: &[Gap] = &[
    Gap {
        on: Layers::Apps,
        with: Firmware::Older,
        what: "an encoder's leds off",
        why: PLAIN_COLOUR,
        of: Of::Stopped(|_, part, value| part.kind() == PartKind::Encoder && led(value) == Some(&Led::Off)),
    },
    Gap {
        on: Layers::Apps,
        with: Firmware::Older,
        what: "an encoder's leds back to the template's colour",
        why: PLAIN_COLOUR,
        of: Of::Stopped(|_, part, value| part.kind() == PartKind::Encoder && led(value) == Some(&Led::Base)),
    },
    Gap {
        on: Layers::Apps,
        with: Firmware::OlderPedals,
        what: "a pedal's led off",
        why: "from an app layer, the pedals take any value here as a colour",
        of: Of::Stopped(|_, part, value| part.kind() == PartKind::Pedal && led(value) == Some(&Led::Off)),
    },
    Gap {
        on: Layers::Every,
        with: Firmware::OlderPedals,
        what: "a pedal's led showing the base effect",
        why: "the pedals have no value for it",
        of: Of::Stopped(|_, part, value| part.kind() == PartKind::Pedal && led(value) == Some(&Led::Base)),
    },
    Gap {
        on: Layers::Every,
        with: Firmware::Any,
        what: "a text, a macro, a tap / hold or one of the keyboard's own keycodes on a pedal",
        why: "the pedals have firmware of their own, and only the keyboard's runs these",
        of: Of::Stopped(
            |look, part, value| matches!(value, PartValue::Key(k) if part.kind() == PartKind::Pedal && look.only_on_the_keyboard(k).is_some()),
        ),
    },
    Gap {
        on: Layers::Every,
        with: Firmware::BeforeVolume,
        what: "an encoder's leds showing the computer's volume",
        why: "the keyboard can do it from firmware 6.7 on",
        of: Of::Stopped(|look, _, value| matches!(value, PartValue::Animation(own) if look.is_volume(&own.preset))),
    },
    Gap {
        on: Layers::Every,
        with: Firmware::BeforeVolumeRest,
        what: "one colour on an encoder's leds that the volume doesn't reach",
        why: "the keyboard can do it from firmware 6.8 on",
        of: Of::Stopped(|look, _, value| matches!(value, PartValue::Animation(own) if look.has_volume_rest(own))),
    },
    Gap {
        on: Layers::Every,
        with: Firmware::BeforeScrollSpeed,
        what: NO_SCROLL_SPEED,
        why: FROM_SCROLL_SPEED,
        of: Of::Other,
    },
    Gap {
        on: Layers::Others,
        with: Firmware::Older,
        what: "a name for what an encoder does",
        why: "layers.json has no field for it",
        of: Of::Stopped(|_, _, value| matches!(value, PartValue::Label(_))),
    },
    Gap {
        on: Layers::Apps,
        with: Firmware::Older,
        what: "more than 8 different animations on a layer",
        why: "the keyboard has room for 8 from an app layer, where its other layers share 32",
        of: Of::Other,
    },
    Gap {
        on: Layers::Others,
        with: Firmware::OlderPedals,
        what: "more than 8 different animations on the pedals",
        why: "the pedals have room for 8, for all of these layers together",
        of: Of::Other,
    },
    Gap {
        on: Layers::Apps,
        with: Firmware::Older,
        what: "more than 255 settings on a layer",
        why: "a push counts them in one byte",
        of: Of::Other,
    },
    Gap {
        on: Layers::Every,
        with: Firmware::Older,
        what: "WHITE or BLACK, by name, on a key, a dpad or a wing panel or in an animation",
        why: "their numbers are how the keyboard says base effect, so that shows instead. White as numbers works",
        of: Of::Changed(|look, part, value| {
            matches!(part.kind(), PartKind::Key | PartKind::Panel) && is_named_0_0(look, value)
        }),
    },
    Gap {
        on: Layers::Others,
        with: Firmware::Older,
        what: "WHITE or BLACK, by name, on an encoder",
        why: "their numbers are how these layers say the template's colour, so that shows instead. White as numbers works",
        of: Of::Changed(|look, part, value| part.kind() == PartKind::Encoder && is_named_0_0(look, value)),
    },
    Gap {
        on: Layers::Others,
        with: Firmware::Older,
        what: "an animation on a key or a dpad whose colour is a lower layer's",
        why: "the keyboard plays it only where its layer sets the colour too. From an app layer it plays it either way",
        of: Of::Other,
    },
    Gap {
        on: Layers::Others,
        with: Firmware::OlderPedals,
        what: "an animation on a pedal whose colour is a lower layer's",
        why: "the pedals play it only where its layer sets the colour too. From an app layer they play it either way",
        of: Of::Other,
    },
    Gap {
        on: Layers::Others,
        with: Firmware::Any,
        what: "keeping more than about 330 settings on the pedals while they're unplugged",
        why: "they have 2 KB of memory for it. More than that work too, but only until they're unplugged",
        of: Of::Other,
    },
    Gap {
        on: Layers::Others,
        with: Firmware::OlderPedals,
        what: "a colour of the user's on the lights between the pedals",
        why: "the pedals show the one that's built into their firmware, and nothing sends them another",
        of: Of::Other,
    },
    Gap {
        on: Layers::Others,
        with: Firmware::Any,
        what: "adding, removing or moving a layer, or having an app turn it on",
        why: ITS_OWN_LAYERS,
        of: Of::Other,
    },
    Gap {
        on: Layers::Others,
        with: Firmware::Older,
        what: "showing more than 64 changed cells before the files are saved",
        why: "a live edit has room for 64; a bigger save shows once its files are on the keyboard",
        of: Of::Other,
    },
];

fn led(value: &PartValue) -> Option<&Led> {
    match value {
        PartValue::Led(led) | PartValue::CcwLed(led) | PartValue::CwLed(led) => Some(led),
        _ => None,
    }
}

fn is_named_0_0(look: &Lookup, value: &PartValue) -> bool {
    matches!(led(value), Some(Led::Colour(name @ Colour::Named(_))) if look.colour(name) == Ok(Hs(0, 0)))
}

/// Whether a led of this part shows a colour as it is, whatever its numbers are.
pub fn shows_any_colour(board: &Board, when: &When, part: PartKind) -> bool {
    board.has_layer_files && part != PartKind::Pedal || takes_any_colour(when.is_app(), part)
}

/// Before 6.0: whether every number but "the layer below's" is a colour on this part's leds, and none is off or the base
/// effect.
pub fn takes_any_colour(is_app: bool, part: PartKind) -> bool {
    match part {
        PartKind::Key | PartKind::Panel => false,
        PartKind::Encoder => is_app,
        PartKind::Pedal => true,
    }
}

impl Gap {
    pub fn is_on(&self, board: &Board, when: &When) -> bool {
        let is_its_firmware = match self.with {
            Firmware::Any => true,
            Firmware::Older => !board.has_layer_files,
            Firmware::BeforeVolume => !board.shows_volume,
            Firmware::BeforeVolumeRest => board.shows_volume && !board.has_volume_rest,
            Firmware::BeforeScrollSpeed => !board.has_scroll_speed,
            Firmware::OlderPedals => board.has_older_pedals(),
        };
        is_its_firmware
            && match self.on {
                Layers::Every => true,
                Layers::Apps => when.is_app(),
                Layers::Others => !when.is_app(),
            }
    }
}

/// What keeps a layer from having this value, if something does.
pub fn gap(look: &Lookup, when: &When, part: PartId, value: &PartValue) -> Option<&'static Gap> {
    GAPS.iter().filter(|gap| gap.is_on(look.board, when)).find(|gap| match gap.of {
        Of::Stopped(values) | Of::Changed(values) => values(look, part, value),
        Of::Other => false,
    })
}
