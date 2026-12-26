//! `_PEDAL_LAYERS` (`0x13`): what the pedals do on the keyboard's own layers. They keep it as one block, which goes to
//! them in pieces. The format is in their firmware's `layers-on-pedals.md`.

use std::collections::BTreeMap;

use model::{Animation, Hs, Layer, LayerField, PartId, PartKind, Problem, Target, When};

use crate::gaps::MAX_PEDAL_ANIMATIONS;
use crate::layers_bin::Source;
use crate::numbers::{Built, Field, Given, LedNumber, Number, Table, read_animation};
use crate::packet::{Kind, Packet, Status, crc32, packet, u16_at, u32_at};

const MAGIC: &[u8; 3] = b"PL\x02";
const HEADER: usize = 16;
const PEDALS: usize = 8;
/// an animation's bytes in the table
const ANIMATION: usize = 9;

// what a layer has
const KEYS_AND_LEDS: u8 = 1;
const ANIMATIONS: u8 = 2;

const OFF: [u8; 2] = [255, 0];
const NO_ANIMATION: u8 = 0xFF;
/// What the pedals show of a layer's own animation.
const TARGETS: u8 = Target::Leds as u8 | Target::Fin as u8;

/// The block for every layer but the apps'.
pub fn block(Source { file, look }: Source) -> Built<Vec<u8>> {
    let (mut table, mut problems, mut layers) = (Table::new(MAX_PEDAL_ANIMATIONS), Vec::new(), Vec::new());
    for known in &look.board.layers {
        if known.is_app_place {
            layers.push(0);
            continue;
        }
        let nothing = Layer::new(&known.name, When::Key);
        let layer = look.setup.layer(&known.name).filter(|l| !l.when.is_app()).unwrap_or(&nothing);
        let (mut keys, mut leds, mut animations) = (Vec::new(), Vec::new(), Vec::new());
        for field in fields() {
            let mut set = |number: Number| {
                let mut animation = |of: Option<Animation>| of.map_or(Ok(NO_ANIMATION), |of| table.number(of));
                match number {
                    Number::Keycode(keycode) => keys.extend(keycode.to_be_bytes()),
                    Number::Led(led) => leds.extend(led_bytes(led)),
                    Number::Animation(of) => animations.push(animation(of)?),
                    Number::LayerAnimation(own) => {
                        let (of, targets) = own.filter(|(_, targets)| targets & TARGETS != 0).unzip();
                        animations.extend([animation(of)?, targets.unwrap_or(0) & TARGETS]);
                    }
                    other => unreachable!("no pedal has {other:?}"),
                }
                Ok(())
            };
            if let Err(why) = Number::of(look, layer, field).and_then(&mut set) {
                problems.push(Problem::new(field.on(&layer.name), why));
                set(Number::unset(field)).expect("it takes no room");
            }
        }
        // To the pedals, a layer that isn't in it is the same as one with nothing set: the layer below's, or on the
        // bottom layer what's compiled into them. Until phase 6 a layer is in it when the file has rows for it, as in the
        // old host's block: a computer with that and one with this would keep replacing each other's if they differed
        let sets_some = |field| Number::of(look, layer, field).is_ok_and(|number| number != Number::unset(field));
        let is_in_it = ["pedalKeys", "pedalLeds"].iter().any(|rows| file.has(&known.name, rows))
            || look.board.has_layer_files && fields().filter(|field| !field.is_animation()).any(sets_some);
        let is_animated = animations[..=PEDALS].iter().any(|number| *number != NO_ANIMATION);
        layers.push(if is_in_it { KEYS_AND_LEDS } else { 0 } | if is_animated { ANIMATIONS } else { 0 });
        layers.extend([keys, leds].concat().iter().filter(|_| is_in_it));
        layers.extend(animations.iter().filter(|_| is_animated));
    }

    let mut body = vec![table.animations.len() as u8];
    for animation in &table.animations {
        let Animation { effect, period, depth, colour, colour2, stagger: _ } = *animation;
        let ([high, low], flags) = (period.to_be_bytes(), animation.flags());
        let [Hs(h, s), Hs(h2, s2)] = [colour, colour2].map(|c| c.unwrap_or(Hs(0, 0)));
        body.extend([effect as u8, depth, high, low, h, s, h2, s2, flags]);
    }
    body.extend(layers);
    let mut out = MAGIC.to_vec();
    out.push(look.board.layers.len() as u8);
    let pedals = look.board.pedals.as_ref().map_or(0, |pedals| pedals.layout_id);
    [look.board.layout_id, pedals, crc32(&body)].iter().for_each(|word| out.extend(word.to_be_bytes()));
    out.extend(body);
    Built { made: out, problems }
}

/// What the block has of a layer, in its order.
fn fields() -> impl Iterator<Item = Field> {
    let pedals = PartId::all().filter(|part| part.kind() == PartKind::Pedal);
    let all = pedals.flat_map(|pedal| pedal.fields().iter().map(move |field| Field::Of(pedal, *field)));
    all.chain([Field::Own(LayerField::Animation)])
}

fn led_bytes(led: LedNumber) -> [u8; 2] {
    match led {
        LedNumber::Off => OFF,
        LedNumber::Colour(Hs(255, 0)) => [0, 0], // white too
        // the gaps stop the base effect
        LedNumber::Unset | LedNumber::Base | LedNumber::Colour(_) => led.bytes(),
    }
}

/// The crc-32 that a block has in it, which the pedals give for the one they have.
pub fn crc_of(block: &[u8]) -> u32 {
    u32_at(block, 12)
}

/// What a block has, by the keyboard's layer number.
pub fn read_block(block: &[u8]) -> Result<BTreeMap<u8, Given>, String> {
    if block.len() < HEADER || !block.starts_with(MAGIC) || crc32(&block[HEADER..]) != crc_of(block) {
        return Err("it isn't a block of format 2, or it's damaged".into());
    }
    let mut left = &block[HEADER..];
    let mut take = |count: usize| left.split_off(..count).ok_or("it ends too soon");
    let count = take(1)?[0] as usize;
    let table: Vec<_> = take(count * ANIMATION)?
        .as_chunks::<ANIMATION>()
        .0
        .iter()
        .map(|a| read_animation(a[0], a[1], u16_at(a, 2), [Hs(a[4], a[5]), Hs(a[6], a[7])], a[8]))
        .collect();
    let animation = |number: u8| table.get(number as usize).copied().flatten();
    let mut out = BTreeMap::new();
    for layer in 0..block[3] {
        let has = take(1)?[0];
        let keys = take(if has & KEYS_AND_LEDS != 0 { PEDALS * 2 } else { 0 })?;
        let leds = take(if has & KEYS_AND_LEDS != 0 { PEDALS * 2 } else { 0 })?;
        let mut animations = take(if has & ANIMATIONS != 0 { PEDALS + 2 } else { 0 })?.iter().copied();
        let (mut keys, mut leds) = (keys.as_chunks::<2>().0.iter(), leds.as_chunks::<2>().0.iter());
        let mut given = Given::new();
        for field in fields() {
            let number = match Number::unset(field) {
                Number::Keycode(_) => keys.next().map(|two| Number::Keycode(u16::from_be_bytes(*two))),
                Number::Led(_) => leds.next().map(|led| match *led {
                    OFF => Number::Led(LedNumber::Off),
                    [255, 255] => Number::Led(LedNumber::Unset),
                    [h, s] => Number::Led(LedNumber::Colour(Hs(h, s))),
                }),
                Number::Animation(_) => animations.next().map(|number| Number::Animation(animation(number))),
                Number::LayerAnimation(_) => animations.next().map(|number| {
                    let targets = animations.next().unwrap_or(0);
                    Number::LayerAnimation(animation(number).map(|animation| (animation, targets)))
                }),
                other => unreachable!("no pedal has {other:?}"),
            };
            given.extend(number.map(|number| (field, number)));
        }
        out.insert(layer, given);
    }
    Ok(out)
}

// the requests
const INFO: u8 = 1;
const NAME: u8 = 2;
const BEGIN: u8 = 3;
const CHUNK: u8 = 4;
const COMMIT: u8 = 5;
const PER_CHUNK: usize = 20;

/// What the pedals say about their block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub format: u8,
    /// `None` for one that this version doesn't know
    pub status: Option<Status>,
    /// changes with the pedals' own keycodes' numbers: a block must carry it
    pub layout_id: u32,
    /// the block's, by [`crc_of`]; 0 without one
    pub crc: u32,
    /// of the keyboard that the block is for. The pedals use one for another keyboard too, so it has to be compared
    pub keyboard_layout_id: u32,
    /// whether the other foot has the same block; `None` until it has said so
    pub other_foot_has_it: Option<bool>,
    /// it has a new block, for when no pedal is down
    pub is_waiting: bool,
}

pub fn ask_info(id: u16) -> Packet {
    packet(Kind::PedalLayers, INFO, id, &[])
}

pub fn read_info(reply: &Packet) -> Info {
    Info {
        format: reply[6],
        status: Status::read(reply[7]),
        layout_id: u32_at(reply, 8),
        crc: u32_at(reply, 12),
        keyboard_layout_id: u32_at(reply, 16),
        other_foot_has_it: [None, Some(true), Some(false)].get(reply[20] as usize).copied().flatten(),
        is_waiting: reply[25] != 0,
    }
}

/// Asks for one of the pedals' own keycodes, from 0. [`crate::packet::read_keycode`] reads the reply.
pub fn ask_keycode(index: u8, id: u16) -> Packet {
    packet(Kind::PedalLayers, NAME, id, &[index])
}

/// How the pedals took a piece of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    Yes,
    Busy,
    TooBig,
    /// they're waiting for the piece from here
    From(u16),
    NotBegun,
    Damaged,
    OtherFirmware,
    Incomplete,
    /// this version doesn't know the answer
    Unknown(u8),
}

pub fn read_taken(reply: &Packet) -> Taken {
    match reply[6] {
        0 => Taken::Yes,
        1 => Taken::Busy,
        2 => Taken::TooBig,
        3 => Taken::From(u16_at(reply, 7)),
        4 => Taken::NotBegun,
        5 => Taken::Damaged,
        6 => Taken::OtherFirmware,
        7 => Taken::Incomplete,
        other => Taken::Unknown(other),
    }
}

/// A block goes over in three steps: this, its pieces, and [`commit`]. Each has a reply.
pub fn begin(block: &[u8], id: u16) -> Packet {
    let [a, b] = (block.len() as u16).to_be_bytes();
    let [c, d, e, f] = crc32(block).to_be_bytes();
    packet(Kind::PedalLayers, BEGIN, id, &[a, b, c, d, e, f])
}

/// The piece that starts here, and where the next one does. `None` at the end.
pub fn piece(block: &[u8], from: usize, id: u16) -> Option<(Packet, usize)> {
    let piece = block.get(from..)?.chunks(PER_CHUNK).next()?;
    let [a, b] = (from as u16).to_be_bytes();
    let payload = [&[a, b, piece.len() as u8], piece].concat();
    Some((packet(Kind::PedalLayers, CHUNK, id, &payload), from + piece.len()))
}

pub fn commit(id: u16) -> Packet {
    packet(Kind::PedalLayers, COMMIT, id, &[])
}
