//! `_PROFILE` (`0x0A`): an app layer for the keyboard and the pedals, which hold one at a time. The firmware calls it a
//! profile. The format is in its `app-profiles.md`.

use std::collections::BTreeMap;

use model::{
    Animation, Hs, Layer, LayerField, Lookup, PartField, PartId, PartKind, Place, Problem, TRACKBALL_BEFORE_SCROLL,
    TRANSPARENT, Turn,
};

use crate::gaps::{MAX_APP_ANIMATIONS, MAX_APP_ENTRIES, takes_any_colour};
use crate::numbers::{Built, Field, Given, LedNumber, Number, Table, read_animation};
use crate::packet::{Kind, Packet, answers, packet, u16_at};

/// A slot, what kind of thing is set there, and what to.
pub type Entry = [u8; 8];

/// An app layer as the boards take it. The default is none: they turn theirs off.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Push {
    pub label: [u8; 8],
    pub colour: Option<Hs>,
    /// by slot
    pub entries: Vec<Entry>,
}

// the slots that aren't a key's, whose slot is its place in the matrix
const TURNS: u8 = 0x90;
const PEDALS: u8 = 0xE0;
const ENCODERS: u8 = 0xF0;
const PANELS: u8 = 0xF6;
const TABLE: u8 = 0xFA;
const LAYER_ANIMATION: u8 = 0xFB;
const LAYER_TRACKBALL: u8 = 0xFC;
const LAYER_HAPTIC: u8 = 0xFD;
/// for what isn't in an entry
const NO_SLOT: u8 = 0xFF;

// the kinds of entry
const KEY_AND_LED: u8 = 1;
const TABLE_EFFECT: u8 = 2;
const TABLE_COLOURS: u8 = 3;
const ANIMATION: u8 = 4;
const TURN: u8 = 5;
const TRACKBALL: u8 = 6;
const HAPTIC: u8 = 7;

/// A haptic that an entry leaves out.
const NONE: u8 = 0xFF;
/// A layer without a colour of its own.
const NO_COLOUR: Hs = Hs(255, 255);

// the packets
const VERSION: u8 = 1;
const BEGIN: u8 = 1;
const ENTRIES: u8 = 2;
const COMMIT: u8 = 3;
const ACK: u8 = 4;
const KEYCODE: u8 = 6;
const PER_PACKET: usize = 3;

fn slot(field: Field) -> u8 {
    let (part, field) = match field {
        // in the first packet
        Field::Own(LayerField::Label | LayerField::Colour) => return NO_SLOT,
        Field::Own(LayerField::Animation) => return LAYER_ANIMATION,
        Field::Own(LayerField::Trackball) => return LAYER_TRACKBALL,
        Field::Own(LayerField::Haptic) => return LAYER_HAPTIC,
        Field::Of(part, field) => (part, field),
    };
    let at = part.index() as u8;
    match (part.kind(), field) {
        (PartKind::Key, _) => key_slot(part),
        (PartKind::Panel, _) => PANELS + at,
        (PartKind::Pedal, _) => PEDALS + at,
        (PartKind::Encoder, field) => match field {
            PartField::Ccw | PartField::CcwLed | PartField::CcwHaptic => TURNS + 2 * at,
            PartField::Cw | PartField::CwLed | PartField::CwHaptic => TURNS + 2 * at + 1,
            PartField::Led | PartField::Animation | PartField::Turn => ENCODERS + at,
            PartField::Label | PartField::Key | PartField::Haptic => NO_SLOT,
        },
    }
}

/// A key's place in the keyboard's matrix, six to a row.
fn key_slot(key: PartId) -> u8 {
    #[rustfmt::skip]
    const LAST: [u8; 26] = [
        0, 1, 2, 3, 4,            // the thumbs
        66, 67, 68, 69, 70,
        58, 52, 46,               // the paddles
        111, 117, 123,
        61, 63, 62, 60, 64,       // the dpads: up, right, down, left, press
        127, 129, 128, 126, 130,
    ];
    let at = key.index();
    match (at / 12, at % 12) {
        // the matrix counts rows from the bottom, the right half's after the left's, and its columns from the outside
        (row @ 0..4, column @ 0..6) => ((4 - row) * 6 + column) as u8,
        (row @ 0..4, column) => ((15 - row) * 6 + 11 - column) as u8,
        _ => LAST[at - 48],
    }
}

fn read_led(field: Field, bytes: [u8; 2]) -> LedNumber {
    let is_colour = matches!(field, Field::Of(part, _) if takes_any_colour(true, part.kind()));
    match LedNumber::read(bytes) {
        LedNumber::Off | LedNumber::Base if is_colour => LedNumber::Colour(Hs(bytes[0], bytes[1])),
        led => led,
    }
}

/// What a layer sets, but for what the boards can't take. A keyboard with firmware 6.0 and pedals with 2.0 take app
/// layers as they do the others (`layer_cells`), and what's theirs isn't in this.
pub fn push(look: &Lookup, layer: &Layer) -> Built<Push> {
    let (mut push, mut problems) = (Push::default(), Vec::new());
    let mut table = Table::new(MAX_APP_ANIMATIONS);
    // by slot and kind, and for the kinds that there are several of in a slot, by which one it is
    let mut entries = BTreeMap::<[u8; 4], Entry>::new();
    let (for_keyboard, for_pedals) = (!look.board.has_layer_files, look.board.has_older_pedals());
    let is_for_them = |field: &Field| match field {
        Field::Of(part, _) if part.kind() == PartKind::Pedal => for_pedals,
        Field::Own(LayerField::Label | LayerField::Colour | LayerField::Animation) => for_keyboard || for_pedals,
        _ => for_keyboard,
    };
    for field in in_order().into_iter().filter(is_for_them) {
        let at = slot(field);
        let mut set = |number: Number| {
            let mut add = |which: [u8; 2], [a, b, c, d]: [u8; 4], kind| {
                entries.insert([at, kind, which[0], which[1]], [at, kind, a, b, c, d, 0, 0]);
            };
            match number {
                unset if unset == Number::unset(field) => {}
                Number::Label(label) => push.label = label,
                Number::Colour(colour) => push.colour = colour.filter(|colour| *colour != NO_COLOUR),
                Number::Animation(a) => add([0; 2], [table.number(a.expect("it's set"))?, 0, 0, 0], ANIMATION),
                Number::LayerAnimation(a) => {
                    let (animation, targets) = a.expect("it's set");
                    add([0; 2], [table.number(animation)?, targets, 0, 0], ANIMATION);
                }
                Number::Turn(turn) => add([0; 2], [turn.map_or(0, |t| t as u8), 0, 0, 0], TURN),
                Number::KeyHaptic(effect, when) => {
                    add([0; 2], [effect.unwrap_or(NONE), when.unwrap_or(NONE), 0, 0], HAPTIC);
                }
                Number::TurnHaptic(effect) => add([0; 2], [effect.unwrap_or(NONE), NONE, 0, 0], HAPTIC),
                Number::LayerHaptic(fields) => {
                    for (which, value) in (0..).zip(fields) {
                        value.iter().for_each(|value| add([which, 0], [which, *value, 0, 0], HAPTIC));
                    }
                }
                Number::Trackball(fields) => {
                    // its firmware has no speed for scrolling alone, which `Number::of` has refused
                    for (which, value) in (0..).zip(fields.into_iter().take(TRACKBALL_BEFORE_SCROLL)) {
                        let (ball, which) = (which / 6, which % 6);
                        let mut set = |[high, low]: [u8; 2]| add([ball, which], [ball, which, high, low], TRACKBALL);
                        value.iter().for_each(|value| set(value.to_be_bytes()));
                    }
                }
                Number::Keycode(_) | Number::Led(_) => {
                    let [high, low] = TRANSPARENT.to_be_bytes();
                    let [h, s] = LedNumber::Unset.bytes();
                    let entry = entries.entry([at, KEY_AND_LED, 0, 0]);
                    let entry = entry.or_insert([at, KEY_AND_LED, high, low, 0, 0, h, s]);
                    match number {
                        Number::Keycode(keycode) => entry[2..4].copy_from_slice(&keycode.to_be_bytes()),
                        Number::Led(led) => entry[6..].copy_from_slice(&led.bytes()),
                        _ => unreachable!("it's one of the two"),
                    }
                }
                Number::AppsOnly => {}
            }
            Ok(())
        };
        if let Err(why) = Number::of(look, layer, field).and_then(&mut set) {
            problems.push(Problem::new(field.on(&layer.name), why));
        }
    }
    for (at, animation) in (0..).zip(&table.animations) {
        let Animation { effect, colour, colour2, .. } = *animation;
        let (period, depth, flags) = animation.numbers();
        let [high, low] = period.to_be_bytes();
        let [Hs(h, s), Hs(h2, s2)] = [colour, colour2].map(|c| c.unwrap_or(Hs(0, 0)));
        entries.insert([TABLE, at, TABLE_EFFECT, 0], [TABLE, TABLE_EFFECT, at, effect as u8, depth, flags, high, low]);
        entries.insert([TABLE, at, TABLE_COLOURS, 0], [TABLE, TABLE_COLOURS, at, h, s, h2, s2, 0]);
    }
    if let Some(over) = entries.len().checked_sub(MAX_APP_ENTRIES + 1) {
        // the last of the parts go, not the table or what's for the whole layer
        let last: Vec<_> = entries.keys().rev().filter(|key| key[0] < TABLE).take(over + 1).copied().collect();
        last.iter().for_each(|key| _ = entries.remove(key));
        let why =
            format!("the keyboard takes {MAX_APP_ENTRIES} settings from an app layer, so {} are left out", last.len());
        problems.push(Problem::new(Place::Layer(layer.name.clone()), why));
    }
    push.entries = entries.into_values().collect();
    Built { made: push, problems }
}

/// The parts by name, then the layer's own: the order in which the old host numbers the animations.
fn in_order() -> Vec<Field> {
    let mut all: Vec<_> = Field::all().collect();
    all.sort_by_key(|field| match field {
        Field::Of(part, _) => (0, part.name()),
        Field::Own(_) => (1, ""),
    });
    all
}

/// What a board did with a push.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    Applied,
    /// it will be, once no key is down
    Staged,
    /// a packet didn't arrive
    Incomplete,
    /// it's from another version of the push
    Unsupported,
}

/// A board's answer to a push's last packet, if this is one.
pub fn read_ack(reply: &Packet, number: u16) -> Option<Taken> {
    let all = [Taken::Applied, Taken::Staged, Taken::Incomplete, Taken::Unsupported];
    answers(reply, Kind::Profile, ACK, number).then(|| all.get(reply[6] as usize).copied())?
}

/// Asks for one of the keyboard's own keycodes, from 0. [`crate::packet::read_keycode`] reads the reply.
pub fn ask_keycode(index: u8, id: u16) -> Packet {
    packet(Kind::Profile, KEYCODE, id, &[index])
}

impl Push {
    /// The packets, in order. `number` is another one for each push, and the boards' answers have it.
    pub fn packets(&self, number: u16) -> Vec<Packet> {
        let count = self.entries.len() as u8;
        let Hs(h, s) = self.colour.unwrap_or(NO_COLOUR);
        let begin = [&[VERSION, count, h, s, 0, 0], self.label.as_slice()].concat();
        let entries = self.entries.chunks(PER_PACKET).enumerate().map(|(i, some)| {
            let head = [(i * PER_PACKET) as u8, some.len() as u8];
            packet(Kind::Profile, ENTRIES, number, &[&head, some.concat().as_slice()].concat())
        });
        let mut out = vec![packet(Kind::Profile, BEGIN, number, &begin)];
        out.extend(entries);
        out.push(packet(Kind::Profile, COMMIT, number, &[count]));
        out
    }

    /// The other way. Fails if a packet is missing.
    pub fn read(packets: &[Packet]) -> Result<Push, String> {
        let [begin, entries @ .., commit] = packets else { return Err("there's no push in it".into()) };
        let count = begin[7] as usize;
        let some = |packet: &Packet| packet[8..].as_chunks().0.iter().take(packet[7] as usize).copied().collect();
        let entries: Vec<Entry> = entries.iter().flat_map(|packet| -> Vec<Entry> { some(packet) }).collect();
        if (begin[3], commit[3]) != (BEGIN, COMMIT) || entries.len() != count || commit[6] as usize != count {
            return Err("a part of the push is missing".into());
        }
        let colour = Some(Hs(begin[8], begin[9])).filter(|colour| *colour != NO_COLOUR);
        Ok(Push { label: begin[12..20].try_into().expect("eight bytes"), colour, entries })
    }

    /// What the layer sets, by the entries.
    pub fn given(&self) -> Given {
        let all = |slot, kind| self.entries.iter().filter(move |e| (e[0], e[1]) == (slot, kind));
        let animation = |at: u8| {
            let row = |kind| all(TABLE, kind).find(|e| e[2] == at);
            let ([_, _, _, effect, depth, flags, high, low], [_, _, _, h, s, h2, s2, _]) =
                (*row(TABLE_EFFECT)?, *row(TABLE_COLOURS)?);
            read_animation(effect, depth, u16::from_be_bytes([high, low]), [Hs(h, s), Hs(h2, s2)], flags, None)
        };
        let some = |value: u8| Some(value).filter(|value| *value != NONE);
        let mut out = Given::new();
        for field in Field::all() {
            let (at, unset) = (slot(field), Number::unset(field));
            let of = |kind| all(at, kind).next();
            let number = match unset {
                Number::Label(_) => Some(Number::Label(self.label)),
                Number::Colour(_) => Some(Number::Colour(self.colour)),
                Number::Keycode(_) => of(KEY_AND_LED).map(|e| Number::Keycode(u16_at(e, 2))),
                Number::Led(_) => of(KEY_AND_LED).map(|e| Number::Led(read_led(field, [e[6], e[7]]))),
                Number::Animation(_) => of(ANIMATION).map(|e| Number::Animation(animation(e[2]))),
                Number::LayerAnimation(_) => {
                    of(ANIMATION).map(|e| Number::LayerAnimation(animation(e[2]).map(|animation| (animation, e[3]))))
                }
                Number::Turn(_) => {
                    let turn = |e: &Entry| Turn::ALL.into_iter().map(|(_, turn)| turn).find(|turn| *turn as u8 == e[2]);
                    of(TURN).map(|e| Number::Turn(turn(e)))
                }
                Number::KeyHaptic(..) => of(HAPTIC).map(|e| Number::KeyHaptic(some(e[2]), some(e[3]))),
                Number::TurnHaptic(_) => of(HAPTIC).map(|e| Number::TurnHaptic(some(e[2]))),
                Number::LayerHaptic(mut fields) => {
                    all(at, HAPTIC).for_each(|e| fields[e[2] as usize] = Some(e[3]));
                    Some(Number::LayerHaptic(fields))
                }
                Number::Trackball(mut fields) => {
                    all(at, TRACKBALL).for_each(|e| fields[(e[2] * 6 + e[3]) as usize] = Some(u16_at(e, 4)));
                    Some(Number::Trackball(fields))
                }
                Number::AppsOnly => None,
            };
            if let Some(number) = number.filter(|number| *number != unset) {
                out.insert(field, number);
            }
        }
        out
    }
}
