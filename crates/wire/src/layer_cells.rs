//! One layer as the keyboard takes it from firmware 6.0 and the pedals from 2.0, whatever turns the layer on: a list of
//! cells. A layer's file has the keyboard's, and the packets that show a layer at once have either's. The format is in the firmware's `layer-files.md`.

use std::collections::BTreeMap;

use model::{AppPlace, Board, Hs, Layer, LayerField, LayerValue, Lookup, Problem};

use crate::gaps::MAX_ANIMATIONS;
use crate::ident::Product;
use crate::layers_bin::{
    At, Cell, KEY, KEY_HAPTIC, LAYER_HAPTIC, LAYER_LABEL, TABLE, TRACKBALL, TURN_HAPTIC, UNSET, bytes, is_known,
    number, places_on, table_cells,
};
use crate::memory::leads_out;
use crate::numbers::{Built, Field, Given, LedNumber, Number, Table, as_colour, read_animation};
use crate::packet::{crc32, u16_at};

/// A layer's cells in the order of their bytes, with none for what the layer leaves to those below.
pub type Cells = Vec<Cell>;

/// What says whether a layer is whole: 0 for one that sets nothing.
pub fn sum(cells: &[Cell]) -> u32 {
    crc32(cells.as_flattened())
}

/// What a layer sets on a board, but for what that can't take.
pub fn layer_cells(on: Product, look: &Lookup, layer: &Layer) -> Built<Cells> {
    let mut problems = Vec::new();
    let number = if layer.when.is_app() { look.board.app_place() } else { look.board.layer(&layer.name) };
    let Some(number) = number else {
        let why = "the keyboard has no such layer: its layers are part of its firmware";
        let problem = Problem::new(model::Place::Layer(layer.name.clone()), why);
        return Built { made: vec![], problems: vec![problem] };
    };
    let with_place = with_place_colour(look, layer);
    let layer = with_place.as_ref().unwrap_or(layer);

    let (mut table, mut out) = (Table::new(MAX_ANIMATIONS), Cells::new());
    for field in Field::all().filter(|field| !places_on(on, *field).is_empty()) {
        let set = Number::of(look, layer, field).and_then(|of| match of == Number::unset(field) {
            true => Ok(vec![]),
            false => bytes(with_colour(of), &mut table),
        });
        match set {
            Ok(bytes) => {
                let cells = places_on(on, field).into_iter().zip(bytes);
                let is_set = |([kind, ..], value): &(At, [u8; 2])| *value != unset(*kind);
                out.extend(cells.filter(is_set).map(|([kind, index, sub], [a, b])| [number, kind, index, sub, a, b]));
            }
            Err(why) => problems.push(Problem::new(field.on(&layer.name), why)),
        }
    }
    for (at, animation) in (0..).zip(&table.animations) {
        let cells = table_cells(at, animation, as_colour).into_iter();
        out.extend(cells.map(|[kind, index, sub, a, b]| [number, kind, index, sub, a, b]));
    }
    out.sort();
    Built { made: out, problems }
}

/// An app layer without a colour of its own has the one of the place that app layers take.
fn with_place_colour(look: &Lookup, layer: &Layer) -> Option<Layer> {
    let AppPlace { colour, .. } = look.setup.app_place.as_ref().filter(|_| layer.when.is_app())?;
    let colour = colour.clone().filter(|_| layer.settings.get(LayerField::Colour).is_none())?;
    let mut layer = layer.clone();
    layer.settings.set(LayerValue::Colour(colour));
    Some(layer)
}

fn with_colour(number: Number) -> Number {
    match number {
        Number::Led(LedNumber::Colour(hs)) => Number::Led(LedNumber::Colour(as_colour(hs))),
        Number::Colour(colour) => Number::Colour(colour.map(as_colour)),
        other => other,
    }
}

/// What a kind of cell has where a layer leaves it out, for those that a field has several of.
fn unset(kind: u8) -> [u8; 2] {
    match kind {
        LAYER_LABEL => [0, 0],
        TRACKBALL | LAYER_HAPTIC | KEY_HAPTIC | TURN_HAPTIC => UNSET.to_be_bytes(),
        // these have a cell only for what's set, and then any value is one
        _ => [0xFF, 0xFF],
    }
}

/// Whether one of a layer's keys starts the bootloader or leads to the layer that has a key for it.
pub fn has_way_out(cells: &[Cell], board: &Board) -> bool {
    cells.iter().any(|cell| cell[1] == KEY && leads_out(u16_at(cell, 4), board))
}

/// The other way. Fails if there's a cell that the board doesn't know, as it refuses the whole layer then.
pub fn read_layer(on: Product, cells: &[Cell]) -> Result<Given, String> {
    if let Some(cell) = cells.iter().find(|cell| !is_known(on, **cell)) {
        return Err(format!("there's no such thing on it: {cell:?}"));
    }
    let all: BTreeMap<At, [u8; 2]> =
        cells.iter().map(|[_, kind, index, sub, a, b]| ([*kind, *index, *sub], [*a, *b])).collect();
    let row = |at: u8| {
        let field = |sub: u8| all.get(&[TABLE, at, sub]).copied();
        let ([_, effect], period, [_, depth], [h, s], [h2, s2], [_, flags]) =
            (field(0)?, field(1)?, field(2)?, field(3)?, field(4)?, field(5)?);
        read_animation(
            effect,
            depth,
            u16::from_be_bytes(period),
            [Hs(h, s), Hs(h2, s2)],
            flags,
            field(6).map(|[h, s]| Hs(h, s)),
        )
    };
    let table: Vec<_> = (0..MAX_ANIMATIONS as u8).map(row).collect();
    let mut out = Given::new();
    for field in Field::all() {
        let places = places_on(on, field);
        if places.iter().any(|at| all.contains_key(at)) {
            let bytes: Vec<_> = places.iter().map(|at| all.get(at).copied().unwrap_or(unset(at[0]))).collect();
            let number = number(field, &bytes, &table).ok_or_else(|| format!("{} isn't a value", field.on("")))?;
            out.insert(field, number);
        }
    }
    Ok(out)
}
