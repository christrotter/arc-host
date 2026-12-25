use std::fmt;

use crate::{HapticEffect, KeyHaptic, Keycode, Led, PartAnimation, Turn};

fields! {
    /// What a layer sets on one part. Whatever it leaves out comes from the layer below. Which of these a part takes is
    /// [`PartId::fields`].
    struct Part;
    enum PartField;
    enum PartValue;

    /// what pressing a key or a pedal does
    key: Keycode = Key, "key";
    /// what a counter-clockwise turn does
    ccw: Keycode = Ccw, "ccw";
    /// what a clockwise turn does
    cw: Keycode = Cw, "cw";
    /// its led; an encoder's while it's still
    led: Led = Led, "led";
    /// an encoder's leds while it turns counter-clockwise
    ccw_led: Led = CcwLed, "ccwLed";
    /// an encoder's leds while it turns clockwise
    cw_led: Led = CwLed, "cwLed";
    /// its led's animation; an encoder's while it's still
    animation: PartAnimation = Animation, "animation";
    /// how an encoder's leds show a turn
    turn: Turn = Turn, "turn";
    /// what pressing a key feels like
    haptic: KeyHaptic = Haptic, "haptic";
    /// what a counter-clockwise turn feels like
    ccw_haptic: HapticEffect = CcwHaptic, "ccwHaptic";
    /// what a clockwise turn feels like
    cw_haptic: HapticEffect = CwHaptic, "cwHaptic";
    /// what the app calls it on this layer ("volume"); the keyboard never sees it
    label: String = Label, "label";
}

/// One thing on the keyboard or the pedals that a layer can set.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartId(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PartKind {
    /// a key, a thumb key, a paddle, or one of a dpad's directions or its press
    Key,
    /// one of the six encoders, the two rings included
    Encoder,
    /// a part of the led panel on a wing: its logo, or what's around the logo
    Panel,
    /// a foot pedal
    Pedal,
}

/// Every part by name. The names are `profiles.json`'s, so they can't change.
#[rustfmt::skip]
const NAMES: [&str; 92] = [
    // the keys, in the order of the keymap's LAYOUT: rows run across both halves, so the right half's column 1 is its
    // inner one. Thumb 1 is the key nearest the middle, then round the trackball
    "L_R1_C1", "L_R1_C2", "L_R1_C3", "L_R1_C4", "L_R1_C5", "L_R1_C6", "R_R1_C1", "R_R1_C2", "R_R1_C3", "R_R1_C4", "R_R1_C5", "R_R1_C6",
    "L_R2_C1", "L_R2_C2", "L_R2_C3", "L_R2_C4", "L_R2_C5", "L_R2_C6", "R_R2_C1", "R_R2_C2", "R_R2_C3", "R_R2_C4", "R_R2_C5", "R_R2_C6",
    "L_R3_C1", "L_R3_C2", "L_R3_C3", "L_R3_C4", "L_R3_C5", "L_R3_C6", "R_R3_C1", "R_R3_C2", "R_R3_C3", "R_R3_C4", "R_R3_C5", "R_R3_C6",
    "L_R4_C1", "L_R4_C2", "L_R4_C3", "L_R4_C4", "L_R4_C5", "L_R4_C6", "R_R4_C1", "R_R4_C2", "R_R4_C3", "R_R4_C4", "R_R4_C5", "R_R4_C6",
    "L_THUMB_1", "L_THUMB_2", "L_THUMB_3", "L_THUMB_4", "L_THUMB_5", "R_THUMB_1", "R_THUMB_2", "R_THUMB_3", "R_THUMB_4", "R_THUMB_5",
    "L_PADDLE_1", "L_PADDLE_2", "L_PADDLE_3", "R_PADDLE_1", "R_PADDLE_2", "R_PADDLE_3",
    "L_DPAD_UP", "L_DPAD_RIGHT", "L_DPAD_DOWN", "L_DPAD_LEFT", "L_DPAD_PRESS",
    "R_DPAD_UP", "R_DPAD_RIGHT", "R_DPAD_DOWN", "R_DPAD_LEFT", "R_DPAD_PRESS",
    // the encoders, in the keymap's order
    "L_TOP_LOWER", "L_TOP_UPPER", "L_RING", "R_TOP_LOWER", "R_TOP_UPPER", "R_RING",
    "L_PANEL_LOGO", "L_PANEL_SURROUND", "R_PANEL_LOGO", "R_PANEL_SURROUND",
    // the pedals, each foot's from left to right
    "PEDAL_L_LEFT", "PEDAL_L_TOE", "PEDAL_L_BALL", "PEDAL_L_RIGHT", "PEDAL_R_LEFT", "PEDAL_R_TOE", "PEDAL_R_BALL", "PEDAL_R_RIGHT",
];

/// The first part of each kind, and one past the last part.
const FIRST: [(PartKind, u8); 4] =
    [(PartKind::Key, 0), (PartKind::Encoder, 74), (PartKind::Panel, 80), (PartKind::Pedal, 84)];
const END: u8 = NAMES.len() as u8;

/// The keys with a led of their own row: all but the paddles and the dpads.
pub const MAIN_LEDS: usize = 58;
/// The first dpad key; each dpad has its up, right, down, left and press.
pub const FIRST_DPAD: usize = 64;

impl PartId {
    pub fn all() -> impl Iterator<Item = PartId> {
        (0..END).map(PartId)
    }

    /// The part of this kind at this place among its kind: a key's place in the keymap's LAYOUT, an encoder's in the
    /// keymap's encoder map, a panel part's (the left logo, its surround, then the right's) or a pedal's.
    pub fn new(kind: PartKind, index: usize) -> Option<PartId> {
        let id = PartId(Self::first(kind).checked_add(u8::try_from(index).ok()?)?);
        (id.0 < END && id.kind() == kind).then_some(id)
    }

    pub fn from_name(name: &str) -> Option<PartId> {
        NAMES.iter().position(|n| *n == name).map(|i| PartId(i as u8))
    }

    pub fn name(self) -> &'static str {
        NAMES[self.0 as usize]
    }

    pub fn kind(self) -> PartKind {
        FIRST.iter().rev().find(|(_, first)| self.0 >= *first).expect("the first kind starts at 0").0
    }

    /// Its place among the parts of its kind, as [`PartId::new`] takes it.
    pub fn index(self) -> usize {
        (self.0 - Self::first(self.kind())) as usize
    }

    fn first(kind: PartKind) -> u8 {
        FIRST.iter().find(|(k, _)| *k == kind).expect("every kind is listed").1
    }

    /// The paddles and the dpads' presses are the only parts without a led.
    pub fn has_led(self) -> bool {
        self.kind() != PartKind::Key
            || self.index() < MAIN_LEDS
            || (self.index() >= FIRST_DPAD && (self.index() - FIRST_DPAD) % 5 != 4)
    }

    /// What a layer can set on this part.
    pub fn fields(self) -> &'static [PartField] {
        use PartField::*;
        match self.kind() {
            PartKind::Key if self.has_led() => &[Key, Led, Animation, Haptic],
            PartKind::Key => &[Key, Haptic],
            PartKind::Encoder => &[Ccw, Cw, Led, CcwLed, CwLed, Animation, Turn, CcwHaptic, CwHaptic, Label],
            PartKind::Panel => &[Led],
            PartKind::Pedal => &[Key, Led, Animation],
        }
    }
}

impl fmt::Display for PartId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Debug for PartId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_has_a_place_and_a_name() {
        for part in PartId::all() {
            assert_eq!(PartId::new(part.kind(), part.index()), Some(part));
            assert_eq!(PartId::from_name(part.name()), Some(part));
            assert!(!part.fields().is_empty());
        }
        let count = |kind| PartId::all().filter(|p| p.kind() == kind).count();
        assert_eq!([PartKind::Key, PartKind::Encoder, PartKind::Panel, PartKind::Pedal].map(count), [74, 6, 4, 8]);
        assert_eq!(PartId::new(PartKind::Encoder, 6), None);
        assert_eq!(PartId::from_name("L_R5_C1"), None);
    }

    #[test]
    fn leds() {
        let without: Vec<&str> = PartId::all().filter(|p| !p.has_led()).map(|p| p.name()).collect();
        assert_eq!(
            without,
            [
                "L_PADDLE_1",
                "L_PADDLE_2",
                "L_PADDLE_3",
                "R_PADDLE_1",
                "R_PADDLE_2",
                "R_PADDLE_3",
                "L_DPAD_PRESS",
                "R_DPAD_PRESS"
            ]
        );
        assert!(PartId::all().all(|p| p.has_led() == p.fields().contains(&PartField::Led)));
    }
}
