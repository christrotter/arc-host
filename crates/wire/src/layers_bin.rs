//! `layers.bin`, format 4: what the keyboard's own layers have that its firmware wasn't built with, as numbers. The
//! keyboard reads it over its compiled layers. The format is in the firmware's `layers-overlay.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use model::{
    Animation, AppPlace, Board, Effect, FIRST_DPAD, HapticEffect, HapticWhen, Hs, Layer, LayerField, Lookup, MAIN_LEDS,
    PartField, PartKind, Place, Problem, Setup, TRACKBALL_BEFORE_SCROLL, Target, Turn, When,
};

use crate::files::{LayersFile, cell_name};
use crate::gaps::MAX_ANIMATIONS;
use crate::ident::Product;
use crate::keycodes::keycode_section;
pub use crate::keycodes::{Keycodes, read_keycodes};
use crate::numbers::{Built, Field, Given, LedNumber, Number, Table, read_animation};
use crate::packet::{crc32, u16_at, u32_at};

/// A layer's number, what kind of thing is set, which one, which part of it, and the value's two bytes.
pub type Cell = [u8; 6];
/// A cell's middle three.
pub(crate) type At = [u8; 3];

pub(crate) const KEY: u8 = 1;
const LED: u8 = 2;
const DPAD_LED: u8 = 3;
pub(crate) const ENCODER: u8 = 4;
const ENCODER_LED: u8 = 5;
pub(crate) const LAYER_COLOUR: u8 = 6;
pub(crate) const LAYER_LABEL: u8 = 7;
const PANEL_LED: u8 = 8;
pub(crate) const ANIMATION: u8 = 9;
/// a field of one of the table's animations, on layer 0
pub(crate) const TABLE: u8 = 10;
pub(crate) const LAYER_ANIMATION: u8 = 11;
pub(crate) const TURN: u8 = 12;
pub(crate) const TRACKBALL: u8 = 13;
pub(crate) const LAYER_HAPTIC: u8 = 14;
pub(crate) const KEY_HAPTIC: u8 = 15;
pub(crate) const TURN_HAPTIC: u8 = 16;

const PANELS: &str = "panelLeds";
pub(crate) const UNSET: u16 = 0xFFFF;
pub(crate) const NO_ANIMATION: u8 = 0xFF;
const ALL_TARGETS: u8 = Target::Leds as u8 | Target::Fin as u8 | Target::Wled as u8;

/// The file's contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayersBin {
    /// how many layers the keyboard it's for has, and its layout id
    pub layers: u8,
    pub layout_id: u32,
    /// the crc-32 of the `layers.json` and the `layers-factory.json` it was made from
    pub from: u32,
    pub factory: u32,
    /// sorted
    pub cells: Vec<Cell>,
    /// what the keycodes that the keyboard runs do, for [`read_keycodes`]
    pub keycodes: Vec<u8>,
}

const MAGIC: &[u8; 5] = b"ALAY\x04";
const HEADER: usize = 28;

impl LayersBin {
    pub fn bytes(&self) -> Vec<u8> {
        let body: Vec<u8> = self.cells.iter().flatten().chain(&self.keycodes).copied().collect();
        let mut out = MAGIC.to_vec();
        out.push(self.layers);
        out.extend((self.cells.len() as u16).to_be_bytes());
        for word in [self.layout_id, crc32(&body), self.from, self.factory] {
            out.extend(word.to_be_bytes());
        }
        out.extend((self.keycodes.len() as u16).to_be_bytes());
        out.extend([0, 0]);
        out.extend(body);
        out
    }

    pub fn read(bytes: &[u8]) -> Result<LayersBin, String> {
        if bytes.len() < HEADER || !bytes.starts_with(MAGIC) {
            return Err("it isn't a layers.bin of format 4".into());
        }
        let (cells, keycodes) = (u16_at(bytes, 6) as usize * 6, u16_at(bytes, 24) as usize);
        let body = &bytes[HEADER..];
        if body.len() != cells + keycodes || crc32(body) != u32_at(bytes, 12) {
            return Err("it's damaged".into());
        }
        Ok(LayersBin {
            layers: bytes[5],
            layout_id: u32_at(bytes, 8),
            from: u32_at(bytes, 16),
            factory: u32_at(bytes, 20),
            cells: body[..cells].as_chunks().0.to_vec(),
            keycodes: body[cells..].to_vec(),
        })
    }
}

/// A `layers.json` and what it says.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub file: &'a LayersFile,
    pub look: &'a Lookup<'a>,
}

/// The file for a setup: what's different from the factory's, which the firmware has built in.
pub fn layers_bin(ours: Source, factory: Source) -> Built<LayersBin> {
    let (file, look, factory_file, factory) = (ours.file, ours.look, factory.file, factory.look);
    let mut problems = look.problems.clone();
    let (layers, built_in) = (own_layers(look, &mut problems), own_layers(factory, &mut Vec::new()));
    let mut cells = Vec::new();
    for (number, layer) in &layers {
        // as long as firmware before 6.0 is supported: the old host has cells for wing panel leds that are the layer below's, if the factory's file
        // has none at all. That's nothing new to the keyboard, but without them a computer with it and one with this
        // would keep rewriting each other's file
        let new_panels = file.has(&layer.name, PANELS) && !factory_file.has(&layer.name, PANELS);
        for field in fields(look, *number) {
            let is_new = new_panels && matches!(field, Field::Of(part, _) if part.kind() == PartKind::Panel);
            // one that can't be used stays as it was built in if it's the factory's, so that's no problem
            let theirs = built_in.get(number).filter(|theirs| field.is_same(layer, theirs));
            let theirs = theirs.map(|theirs| cells_of(factory, *number, theirs, field));
            match (cells_of(look, *number, layer, field), theirs) {
                (Ok(ours), Some(Ok(theirs))) if ours == theirs && !is_new => {}
                (Ok(ours), _) => cells.extend(ours),
                (Err(_), Some(_)) => {}
                (Err(why), None) => problems.push(Problem::new(field.on(&layer.name), why)),
            }
        }
    }
    if !same_animations(look.setup, factory.setup) {
        cells.extend(animations(look, &layers, &mut problems));
    }
    cells.sort();
    let made = LayersBin {
        layers: look.board.layers.len() as u8,
        layout_id: look.board.layout_id,
        from: file.crc,
        factory: factory_file.crc,
        cells,
        keycodes: keycode_section(look, Some(factory), &mut problems),
    };
    Built { made, problems }
}

/// Every cell that a setup has a value for. The factory's are what the firmware has built in.
pub fn all_cells(look: &Lookup) -> Vec<Cell> {
    let nothing = &mut Vec::new();
    let layers = own_layers(look, nothing);
    (&unanimated(look, &layers) | &animations(look, &layers, nothing)).into_iter().collect()
}

/// Every cell but the animations'.
fn unanimated(look: &Lookup, layers: &BTreeMap<u8, Layer>) -> BTreeSet<Cell> {
    let of = |(number, layer): (&u8, &Layer)| {
        fields(look, *number)
            .filter_map(|field| cells_of(look, *number, layer, field).ok())
            .flatten()
            .collect::<Vec<_>>()
    };
    layers.iter().flat_map(of).collect()
}

/// A setup's layers that the keyboard has, by number. The app layers' place is one with only a label and a colour.
fn own_layers(look: &Lookup, problems: &mut Vec<Problem>) -> BTreeMap<u8, Layer> {
    let Setup { layers, app_place, .. } = look.setup;
    let place = app_place.as_ref().map(|AppPlace { name, label, colour }| {
        let mut layer = Layer::new(name, When::Key);
        (layer.settings.label, layer.settings.colour) = (label.clone(), colour.clone());
        layer
    });
    let mut out = BTreeMap::new();
    for layer in layers.iter().filter(|l| !l.when.is_app()).cloned().chain(place) {
        match look.board.layer(&layer.name) {
            Some(number) => _ = out.insert(number, layer),
            None => {
                let why = "the keyboard has no such layer: its layers are part of its firmware";
                problems.push(Problem::new(Place::Layer(layer.name), why));
            }
        }
    }
    for (number, known) in look.board.layers.iter().enumerate() {
        if !out.contains_key(&(number as u8)) {
            let why = "the keyboard has it and this setup doesn't, so it stays as its firmware has it";
            problems.push(Problem::new(Place::Layer(known.name.clone()), why));
        }
    }
    out
}

/// What the file has for a layer, but for its animations.
fn fields(look: &Lookup, layer: u8) -> impl Iterator<Item = Field> {
    let is_app_place = look.board.app_place() == Some(layer);
    let takes = move |field: &Field| match is_app_place {
        true => matches!(field, Field::Own(LayerField::Label | LayerField::Colour)),
        false => !field.is_animation() && !places(*field).is_empty(),
    };
    Field::all().filter(takes)
}

fn cells_of(look: &Lookup, number: u8, layer: &Layer, field: Field) -> Result<Vec<Cell>, String> {
    let mut no_animations = Table::new(0);
    Ok(cells(number, field, bytes(Number::of(look, layer, field)?, &mut no_animations)?))
}

fn cells(layer: u8, field: Field, bytes: Vec<[u8; 2]>) -> Vec<Cell> {
    let cell = |([kind, index, sub], [a, b]): (At, [u8; 2])| [layer, kind, index, sub, a, b];
    places(field).into_iter().zip(bytes).map(cell).collect()
}

/// Everything that goes in with the animations, but for the pedals'.
fn animated() -> impl Iterator<Item = Field> {
    Field::all().filter(|field| field.is_animation() && !places(*field).is_empty())
}

fn same_animations(a: &Setup, b: &Setup) -> bool {
    let nothing = Layer::new("", When::Key);
    let is_same = |layer: &Layer| {
        let [a, b] = [a, b].map(|setup| setup.layer(&layer.name).unwrap_or(&nothing));
        animated().all(|field| field.is_same(a, b))
    };
    a.animations == b.animations && a.layers.iter().chain(&b.layers).filter(|l| !l.when.is_app()).all(is_same)
}

/// The table of animations, and what each is on. A file with any replaces all of the firmware's, so they go together.
/// They're numbered in the order that the old host goes through them, for the same file as its.
fn animations(look: &Lookup, layers: &BTreeMap<u8, Layer>, problems: &mut Vec<Problem>) -> BTreeSet<Cell> {
    let all = layers.iter().flat_map(|layer| animated().map(move |field| (layer, field)));
    let in_order: BTreeMap<_, _> =
        all.map(|(layer, field)| (cell_name(&layer.1.name, field), (layer, field))).collect();
    let (mut table, mut out) = (Table::new(MAX_ANIMATIONS), BTreeSet::new());
    for ((number, layer), field) in in_order.into_values() {
        match Number::of(look, layer, field) {
            Ok(unset) if unset == Number::unset(field) => {}
            of => match of.and_then(|animation| bytes(animation, &mut table)) {
                Ok(bytes) => out.extend(cells(*number, field, bytes)),
                Err(why) => problems.push(Problem::new(field.on(&layer.name), why)),
            },
        }
    }
    for (at, animation) in (0..).zip(&table.animations) {
        let cells = table_cells(at, animation, |hs| hs).into_iter();
        out.extend(cells.map(|[kind, index, sub, a, b]| [0, kind, index, sub, a, b]));
    }
    if table.animations.is_empty() {
        out.insert([0, TABLE, 0, 0, 0, Effect::Breathe as u8]); // so it still replaces the firmware's
    }
    out
}

/// The table's cells for an animation, without the layer.
pub(crate) fn table_cells(at: u8, animation: &Animation, colour: impl Fn(Hs) -> Hs) -> Vec<[u8; 5]> {
    let colour = |c: Option<Hs>| c.map_or([0, 0], |hs| [colour(hs).0, colour(hs).1]);
    let (period, depth, flags) = animation.numbers();
    let rest = animation.rest_colour().map(|hs| colour(Some(hs)));
    let [one, other] = [animation.colour, animation.colour2].map(colour);
    let fields = [[0, animation.effect as u8], period.to_be_bytes(), [0, depth], one, other, [0, flags]];
    (0..).zip(fields.into_iter().chain(rest)).map(|(sub, [a, b])| [TABLE, at, sub, a, b]).collect()
}

/// The cells for the balls' speeds while they scroll, which `layers.bin` never had.
const SCROLL_SPEEDS: [At; 2] = [[TRACKBALL, 0, 6], [TRACKBALL, 1, 6]];

/// Where a field goes on a board, a cell for each part of its number. None if it isn't that board's.
pub(crate) fn places_on(on: Product, field: Field) -> Vec<At> {
    match (on, field) {
        (Product::Keyboard, Field::Own(LayerField::Trackball)) => [places(field), SCROLL_SPEEDS.into()].concat(),
        (Product::Keyboard, _) | (_, Field::Own(LayerField::Label | LayerField::Colour | LayerField::Animation)) => {
            places(field)
        }
        // their keys and leds are numbered like the pedals themselves, the left foot's first
        (Product::Pedals, Field::Of(part, of)) if part.kind() == PartKind::Pedal => match of {
            PartField::Key => vec![[KEY, part.index() as u8, 0]],
            PartField::Led => vec![[LED, part.index() as u8, 0]],
            PartField::Animation => vec![[ANIMATION, part.index() as u8, 0]],
            _ => vec![],
        },
        (Product::Pedals, _) => vec![],
    }
}

/// The same on the keyboard, which has nothing of the pedals'.
pub(crate) fn places(field: Field) -> Vec<At> {
    let (part, field) = match field {
        Field::Own(LayerField::Label) => return (0..4).map(|i| [LAYER_LABEL, i, 0]).collect(),
        Field::Own(LayerField::Colour) => return vec![[LAYER_COLOUR, 0, 0]],
        Field::Own(LayerField::Animation) => return vec![[LAYER_ANIMATION, 0, 0]],
        Field::Own(LayerField::Trackball) => {
            return (0..TRACKBALL_BEFORE_SCROLL as u8).map(|i| [TRACKBALL, i / 6, i % 6]).collect();
        }
        Field::Own(LayerField::Haptic) => return (0..5).map(|i| [LAYER_HAPTIC, i, 0]).collect(),
        Field::Of(part, field) => (part, field),
    };
    let at = part.index() as u8;
    // a led's kind and place, and what its animation calls the kind
    let (kind, led, animated) = match part.kind() {
        PartKind::Key if part.index() < MAIN_LEDS => (LED, at, 0),
        PartKind::Key => {
            let from_first = part.index().saturating_sub(FIRST_DPAD);
            (DPAD_LED, (from_first / 5 * 4 + [0, 3, 2, 1, 0][from_first % 5]) as u8, 1)
        }
        PartKind::Encoder => (ENCODER_LED, at, 2),
        PartKind::Panel => (PANEL_LED, at, 0),
        PartKind::Pedal => return vec![],
    };
    match field {
        PartField::Key => vec![[KEY, at, 0]],
        PartField::Ccw => vec![[ENCODER, at, 0]],
        PartField::Cw => vec![[ENCODER, at, 1]],
        PartField::Led => vec![[kind, led, 0]],
        PartField::CcwLed => vec![[kind, led, 1]],
        PartField::CwLed => vec![[kind, led, 2]],
        PartField::Animation => vec![[ANIMATION, led, animated]],
        PartField::Turn => vec![[TURN, at, 0]],
        PartField::Haptic => vec![[KEY_HAPTIC, at, 0], [KEY_HAPTIC, at, 1]],
        PartField::CcwHaptic => vec![[TURN_HAPTIC, at, 0]],
        PartField::CwHaptic => vec![[TURN_HAPTIC, at, 1]],
        PartField::Label => vec![],
    }
}

/// A number's two bytes for each of its places.
pub(crate) fn bytes(number: Number, table: &mut Table) -> Result<Vec<[u8; 2]>, String> {
    let or_unset = |n: Option<u16>| n.unwrap_or(UNSET).to_be_bytes();
    let effect = |n: Option<u8>| or_unset(n.map(u16::from));
    Ok(match number {
        Number::Keycode(k) => vec![k.to_be_bytes()],
        Number::Led(led) => vec![led.bytes()],
        Number::Animation(None) | Number::LayerAnimation(None) => vec![[NO_ANIMATION, 0]],
        Number::Animation(Some(animation)) => vec![[table.number(animation)?, 0]],
        Number::LayerAnimation(Some((animation, targets))) => vec![[table.number(animation)?, targets]],
        Number::Turn(turn) => vec![[0, turn.map_or(0, |t| t as u8)]],
        Number::KeyHaptic(plays, when) => vec![effect(plays), effect(when)],
        Number::TurnHaptic(plays) => vec![effect(plays)],
        Number::Label(text) => text.as_chunks().0.to_vec(),
        // white without one
        Number::Colour(colour) => colour.map_or(vec![[0, 0]], |Hs(h, s)| vec![[h, s]]),
        Number::Trackball(fields) => fields.map(or_unset).to_vec(),
        Number::LayerHaptic(fields) => fields.map(effect).to_vec(),
        Number::AppsOnly => vec![],
    })
}

/// Whether the keyboard takes a cell (`take_entry` in its `layers_overlay.c`). For one that it doesn't, it refuses the
/// whole file or live edit.
pub fn is_taken(cell: Cell, board: &Board) -> bool {
    let [layer, kind, ..] = cell;
    let is_apps = board.app_place() == Some(layer);
    (layer as usize) < board.layers.len()
        && (!is_apps || matches!(kind, LAYER_COLOUR | LAYER_LABEL))
        && (kind != TABLE || layer == 0)
        && is_known(Product::Keyboard, cell)
}

/// Whether a board's firmware has such a thing, and can set it to that.
pub fn is_known(on: Product, cell: Cell) -> bool {
    let ([_, kind, index, sub, a, b], value) = (cell, u16_at(&cell, 4));
    static PLACES: LazyLock<[BTreeSet<At>; 2]> =
        LazyLock::new(|| Product::ALL.map(|on| Field::all().flat_map(|field| places_on(on, field)).collect()));
    let is_place = match kind {
        TABLE => (index as usize) < MAX_ANIMATIONS && sub < 7,
        _ => PLACES[on as usize].contains(&[kind, index, sub]),
    };
    // these can be left out
    let is_effect = value == UNSET || (value as usize) < HapticEffect::COUNT;
    let is_when = value == UNSET || (value as usize) < HapticWhen::ALL.len();
    let is_animation = a == NO_ANIMATION || (a as usize) < MAX_ANIMATIONS;
    is_place
        && match (kind, index, sub) {
            (ANIMATION, ..) => is_animation && b == 0,
            (LAYER_ANIMATION, ..) => is_animation && b <= ALL_TARGETS,
            (TURN, ..) => value as usize <= Turn::ALL.len(),
            (TABLE, _, 0) => (1..=Effect::ALL.len()).contains(&(value as usize)),
            (TABLE, _, 1) => value != 0,
            (TABLE, _, 2) => value <= 100,
            (TABLE, _, 6) => value != 0,
            (TABLE, _, 5) => value <= 201, // `read_animation` knows which effect's they are
            (LAYER_LABEL, ..) => [a, b].iter().all(|c| matches!(c, 0 | b' '..=b'~')),
            (LAYER_HAPTIC, 4, _) | (KEY_HAPTIC, _, 1) => is_when,
            (LAYER_HAPTIC | KEY_HAPTIC | TURN_HAPTIC, ..) => is_effect,
            (TRACKBALL, ..) if value == UNSET => true,
            (TRACKBALL, 2, 1) => (100..=10_000).contains(&value),
            (TRACKBALL, 0 | 1, 0) => value <= 2,
            (TRACKBALL, 0 | 1, 1 | 6) => (1..=120).contains(&value),
            (TRACKBALL, 0 | 1, 2) => (1..=64).contains(&value),
            (TRACKBALL, ..) => value <= 1,
            _ => true,
        }
}

/// The other way: a field's number from its cells' bytes, `None` for an animation that isn't in the table.
pub(crate) fn number(field: Field, bytes: &[[u8; 2]], table: &[Option<Animation>]) -> Option<Number> {
    let unless_unset = |two: &[u8; 2]| Some(u16::from_be_bytes(*two)).filter(|n| *n != UNSET);
    let effect = |two: &[u8; 2]| unless_unset(two).map(|n| n as u8);
    let animation = |at: u8| if at == NO_ANIMATION { Some(None) } else { table.get(at as usize)?.map(Some) };
    let [a, b] = bytes[0];
    Some(match Number::unset(field) {
        Number::Keycode(_) => Number::Keycode(u16::from_be_bytes([a, b])),
        Number::Led(_) => Number::Led(LedNumber::read([a, b])),
        Number::Animation(_) => Number::Animation(animation(a)?),
        Number::LayerAnimation(_) => Number::LayerAnimation(animation(a)?.map(|a| (a, b))),
        Number::Turn(_) => Number::Turn(Turn::ALL.into_iter().map(|(_, turn)| turn).find(|turn| *turn as u8 == b)),
        Number::KeyHaptic(..) => Number::KeyHaptic(effect(&bytes[0]), effect(&bytes[1])),
        Number::TurnHaptic(_) => Number::TurnHaptic(effect(&bytes[0])),
        Number::Label(_) => Number::Label(bytes.concat().try_into().ok()?),
        Number::Colour(_) => Number::Colour(Some(Hs(a, b))),
        Number::Trackball(_) => Number::Trackball(std::array::from_fn(|i| bytes.get(i).and_then(unless_unset))),
        Number::LayerHaptic(_) => Number::LayerHaptic(std::array::from_fn(|i| effect(&bytes[i]))),
        Number::AppsOnly => Number::AppsOnly,
    })
}

/// What the cells of a file say, by layer number. Fails if there's something wrong with them.
pub fn read_cells(cells: &[Cell], board: &Board) -> Result<BTreeMap<u8, Given>, String> {
    if let Some(cell) = cells.iter().find(|cell| !is_taken(**cell, board)) {
        return Err(format!("the keyboard doesn't take {cell:?}"));
    }
    let split = |[layer, kind, index, sub, a, b]: Cell| ((layer, [kind, index, sub]), [a, b]);
    let mut left: BTreeMap<(u8, At), [u8; 2]> = cells.iter().map(|cell| split(*cell)).collect();
    let mut table = Vec::new();
    while let Some([_, effect]) = left.remove(&(0, [TABLE, table.len() as u8, 0])) {
        let rest = [1, 2, 3, 4, 5].map(|sub| left.remove(&(0, [TABLE, table.len() as u8, sub])));
        // one without the rest only replaces what's built in
        table.push(match rest.iter().any(Option::is_some) {
            false => None,
            true => {
                let [period, [_, depth], [h, s], [h2, s2], [_, flags]] = rest.map(Option::unwrap_or_default);
                let animation =
                    read_animation(effect, depth, u16::from_be_bytes(period), [Hs(h, s), Hs(h2, s2)], flags, None);
                Some(animation.ok_or("it has an animation that the keyboard can't show")?)
            }
        });
    }
    let mut out = BTreeMap::<u8, Given>::new();
    for layer in cells.iter().map(|cell| cell[0]).collect::<BTreeSet<_>>() {
        for field in Field::all() {
            let bytes: Option<Vec<_>> = places(field).into_iter().map(|at| left.remove(&(layer, at))).collect();
            if let Some(bytes) = bytes.filter(|bytes| !bytes.is_empty()) {
                let number = number(field, &bytes, &table).ok_or_else(|| format!("{} isn't a value", field.on("")))?;
                out.entry(layer).or_default().insert(field, number);
            }
        }
    }
    match left.first_key_value() {
        Some(((layer, at), _)) => Err(format!("there's no {at:?} on layer {layer}, or a part of it is missing")),
        None => Ok(out),
    }
}
