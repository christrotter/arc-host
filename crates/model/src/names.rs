use std::collections::BTreeMap;

/// What the firmware calls things, from the `layer-names.json` it writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names {
    pub layers: Vec<LayerName>,
    /// a colour's hue and saturation, and for some a brightness, which layers don't use
    pub colours: Vec<(String, Vec<u8>)>,
    /// the keyboard's own keycodes, with what each does
    pub keycodes: Vec<(String, String)>,
    /// names for QMK keycodes, in the headers' order
    pub defines: Vec<(String, String)>,
    pub encoders: Vec<EncoderColours>,
}

/// One of the keyboard's layers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerName {
    pub name: String,
    /// whether it's the place app layers take
    pub is_app_place: bool,
}

/// The template's colours for one encoder: what `Led::Base` shows there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncoderColours {
    /// the encoder's part name
    pub slot: String,
    pub still: [u8; 3],
    pub up: [u8; 3],
    pub down: [u8; 3],
}

/// What a keyboard says about itself when it connects. Its numbers change with its firmware, so a setup has only names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    /// changes with the layers' numbers: a built file must carry it
    pub layout_id: u32,
    /// its layers by number, so the bottom one first. A higher one wins
    pub layers: Vec<LayerName>,
    /// its own keycodes
    pub keycodes: BTreeMap<String, u16>,
    /// it keeps every layer in a file of its own, and takes any of them in the same way: from firmware 6.0
    pub has_layer_files: bool,
    /// an encoder's leds can show the computer's volume: from firmware 6.7
    pub shows_volume: bool,
    /// and the leds after the volume can be one colour: from firmware 6.8
    pub has_volume_rest: bool,
    /// a ball has a speed for scrolling apart from its speed as a pointer: from firmware 6.15
    pub has_scroll_speed: bool,
    /// its haptic motors' timing can be set, from firmware 6.17
    pub has_motor_timing: bool,
    pub pedals: Option<Pedals>,
}

/// What the foot pedals say about themselves, through the keyboard or on a cable of their own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pedals {
    pub layout_id: u32,
    /// their own keycodes
    pub keycodes: BTreeMap<String, u16>,
    /// they take any layer in the same way, as a keyboard with firmware 6.0 does: from their firmware 2.0
    pub takes_layers: bool,
}

impl Board {
    /// Whether its pedals are known to have firmware before 2.0.
    pub fn has_older_pedals(&self) -> bool {
        self.pedals.as_ref().is_some_and(|pedals| !pedals.takes_layers)
    }

    pub fn layer(&self, name: &str) -> Option<u8> {
        self.layers.iter().position(|l| l.name == name).map(|i| i as u8)
    }

    /// The number of the layer that app layers take.
    pub fn app_place(&self) -> Option<u8> {
        self.layers.iter().position(|l| l.is_app_place).map(|i| i as u8)
    }

    /// The first number after the keyboard's own keycodes, where it numbers the setup's behaviours from. Its own start
    /// at QMK's SAFE_RANGE.
    pub fn first_behaviour(&self) -> u16 {
        self.keycodes.values().filter(|n| (0x7E40..=0x7FFF).contains(*n)).max().map_or(0x7E40, |n| n + 1)
    }
}
