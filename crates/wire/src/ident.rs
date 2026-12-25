//! `_IDENT` (`0x12`): what a board is and what its firmware can do. In the firmware's `ident.md`.

use crate::packet::{Kind, Packet, answers, packet, u16_at};

const REQUEST: u8 = 1;
const FORMAT: u8 = 1;
const FEATURES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    Keyboard,
    Pedals,
}

/// What a board's firmware can do. Each has a version of its own, which only goes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    /// app layers
    Profiles,
    /// it lists its own keycodes
    Keycodes,
    Files,
    Layers,
    FirmwareInfo,
    FirmwareSettings,
    FirmwareBoot,
    FlashOther,
    Meeting,
    Palette,
    Clock,
    Wled,
    WledSleep,
    FlashRun,
    PedalLayers,
    LayerState,
    Telemetry,
    Demo,
    Haptic,
    Inactive,
}

impl Feature {
    /// In the packet's order, each with what it's called.
    pub const ALL: [(&str, Feature); 20] = [
        ("app layers", Feature::Profiles),
        ("list of its keycodes", Feature::Keycodes),
        ("files", Feature::Files),
        ("layers from a file", Feature::Layers),
        ("firmware info", Feature::FirmwareInfo),
        ("settings", Feature::FirmwareSettings),
        ("restart", Feature::FirmwareBoot),
        ("flashing its other half", Feature::FlashOther),
        ("meeting keys", Feature::Meeting),
        ("its colours", Feature::Palette),
        ("clock", Feature::Clock),
        ("WLED", Feature::Wled),
        ("WLED asleep", Feature::WledSleep),
        ("stripes while it's flashed", Feature::FlashRun),
        ("the pedals' layers", Feature::PedalLayers),
        ("the layer that's on", Feature::LayerState),
        ("scan times", Feature::Telemetry),
        ("demo", Feature::Demo),
        ("trying a haptic", Feature::Haptic),
        ("the look of one that isn't in use", Feature::Inactive),
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ident {
    pub product: Product,
    pub version: [u8; 3],
    /// about the half that's plugged in
    pub is_master: bool,
    pub is_left: bool,
    /// by [`Feature`]
    versions: Vec<u8>,
}

impl Product {
    pub const ALL: [Product; 2] = [Product::Keyboard, Product::Pedals];

    /// Its USB product id, which its packets start with.
    pub fn id(self) -> u16 {
        match self {
            Product::Keyboard => 0xF022,
            Product::Pedals => 0xF001,
        }
    }

    pub fn from_id(id: u16) -> Option<Product> {
        Product::ALL.into_iter().find(|product| product.id() == id)
    }

    /// The oldest firmware that this works with.
    pub fn oldest(self) -> [u8; 3] {
        match self {
            Product::Keyboard => [5, 48, 0],
            Product::Pedals => [1, 7, 0],
        }
    }
}

pub fn ask(id: u16) -> Packet {
    packet(Kind::Ident, REQUEST, id, &[])
}

impl Ident {
    /// `None` if it isn't an answer to this request, or from something that isn't ours.
    pub fn read(reply: &Packet, id: u16) -> Option<Ident> {
        if !answers(reply, Kind::Ident, REQUEST, id) || reply[6] != FORMAT {
            return None;
        }
        Some(Ident {
            product: Product::from_id(u16_at(reply, 0))?,
            version: [reply[7], reply[8], reply[9]],
            is_master: reply[10] & 1 != 0,
            is_left: reply[10] & 2 != 0,
            versions: reply[FEATURES..].iter().take(reply[11] as usize).copied().collect(),
        })
    }

    /// The feature's version; 0 if the board doesn't have it.
    pub fn feature(&self, feature: Feature) -> u8 {
        self.versions.get(feature as usize).copied().unwrap_or(0)
    }

    pub fn is_too_old(&self) -> bool {
        self.version < self.product.oldest()
    }
}
