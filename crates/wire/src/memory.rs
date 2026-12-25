//! What the keyboard has of its layers at some moment: what's built into its firmware, a `layers.bin` over that, and
//! live edits over both. It's how its `layers_overlay.c` keeps them, so a live edit is the difference between two.

use std::collections::BTreeMap;

use model::{Board, Lookup};

use crate::layers_bin::{
    ANIMATION, Cell, ENCODER, KEY, LAYER_ANIMATION, NO_ANIMATION, Source, TABLE, TURN, all_cells, is_taken, layers_bin,
};
use crate::packet::u16_at;

/// The layer with the keyboard's own keys, its bootloader's among them.
const MANAGEMENT: &str = "_MGMT";
const BOOTLOADER: u16 = 0x7C00;

/// A cell's first four bytes: a layer, what kind of thing is set, which one, and which part of it.
pub type Place = [u8; 4];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub cells: BTreeMap<Place, [u8; 2]>,
    has_built_in_animations: bool,
}

/// Whether it goes with the animations.
fn is_animated(place: &Place) -> bool {
    matches!(place[1], ANIMATION | TABLE | LAYER_ANIMATION | TURN)
}

impl Memory {
    /// Only what's built in, which is what the factory's `layers.json` says.
    pub fn built_in(factory: &Lookup) -> Memory {
        let mut memory = Memory { cells: BTreeMap::new(), has_built_in_animations: false };
        memory.put(&all_cells(factory));
        memory.has_built_in_animations = true;
        memory
    }

    /// Puts a file's cells over it, or a live edit's.
    fn put(&mut self, cells: &[Cell]) {
        if self.has_built_in_animations && cells.iter().any(|cell| cell[1] == TABLE) {
            // the first animation replaces all of those
            self.cells.retain(|place, _| !is_animated(place));
            self.has_built_in_animations = false;
        }
        self.cells
            .extend(cells.iter().map(|[layer, kind, index, sub, a, b]| ([*layer, *kind, *index, *sub], [*a, *b])));
    }

    /// The same as the keyboard does it: with one that it doesn't take, it takes none.
    pub fn take(&mut self, cells: &[Cell], board: &Board) -> Result<(), String> {
        match cells.iter().find(|cell| !is_taken(**cell, board)) {
            Some(cell) => Err(format!("the keyboard doesn't take {cell:?}")),
            None => {
                self.put(cells);
                Ok(())
            }
        }
    }

    /// Whether a key starts the bootloader or leads to the layer that has one for it. The keyboard refuses a file and a
    /// live edit that leave none.
    pub fn has_way_out(&self, board: &Board) -> bool {
        let management = board.layer(MANAGEMENT).map(u16::from);
        let leads_there = |keycode: u16| {
            let layer = match keycode {
                BOOTLOADER => return true,
                0x4000..=0x4FFF => keycode >> 8 & 0xF, // LT
                0x5000..=0x51FF => keycode >> 5 & 0xF, // LM
                // TO, MO, TG, OSL and TT
                0x5200..=0x523F | 0x5260..=0x529F | 0x52C0..=0x52DF => keycode & 0x1F,
                _ => return false,
            };
            Some(layer) == management
        };
        let is_ours = |layer: u8| board.app_place() != Some(layer);
        let mut keys = self.cells.iter().filter(|(place, _)| place[1] == KEY && is_ours(place[0]));
        keys.any(|(_, value)| leads_there(u16::from_be_bytes(*value)))
    }

    /// The cells that make it the same as another.
    pub fn changes_to(&self, other: &Memory) -> Vec<Cell> {
        let starts_over = self.has_built_in_animations && !other.has_built_in_animations;
        let ours = |place: &Place| self.cells.get(place).filter(|_| !(starts_over && is_animated(place)));
        let changed = other.cells.iter().filter(|(place, value)| ours(place) != Some(*value));
        // an animation that's gone. The table can keep one that nothing uses
        let is_gone = |place: &&Place| is_animated(place) && place[1] != TABLE && !other.cells.contains_key(*place);
        let gone = self.cells.keys().filter(is_gone).filter(|place| ours(place).is_some());
        let none = |place: &Place| (*place, if place[1] == TURN { [0, 0] } else { [NO_ANIMATION, 0] });

        let all: BTreeMap<_, _> = changed.map(|(place, value)| (*place, *value)).chain(gone.map(none)).collect();
        all.into_iter().map(|([layer, kind, index, sub], [a, b])| [layer, kind, index, sub, a, b]).collect()
    }
}

/// What a setup would leave the keyboard without: a way to its bootloader. Such a file is refused, unless the factory's
/// has none either.
pub fn locks_out(ours: Source, factory: Source) -> bool {
    let built_in = Memory::built_in(factory.look);
    let mut memory = built_in.clone();
    memory.put(&layers_bin(ours, factory).made.cells);
    !memory.has_way_out(ours.look.board) && built_in.has_way_out(ours.look.board)
}

/// The cells that make the keyboard show new files before they're there. There can be more than
/// [`crate::gaps::MAX_LIVE_CELLS`], and then only the files bring it.
pub fn live_cells(old: Source, new: Source, factory: Source) -> Vec<Cell> {
    let built_in = Memory::built_in(factory.look);
    let [(before, ran), (after, runs)] = [old, new].map(|of| {
        let file = layers_bin(of, factory).made;
        let mut memory = built_in.clone();
        memory.put(&file.cells);
        (memory, file.keycodes)
    });
    let mut cells = before.changes_to(&after);
    if ran != runs {
        // the numbers of the keycodes that the keyboard runs go with what they do, which only the file brings
        let first = new.look.board.first_behaviour();
        let is_run = |cell: &Cell| matches!(cell[1], KEY | ENCODER) && (first..=0x7FFF).contains(&u16_at(cell, 4));
        cells.retain(|cell| !is_run(cell));
    }
    cells
}
