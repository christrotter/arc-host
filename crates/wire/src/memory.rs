//! What the keyboard has of its layers at some moment: what's built into its firmware, a `layers.bin` over that, and
//! live edits over both. It's how its `layers_overlay.c` keeps them, so a live edit is the difference between two.

use std::collections::BTreeMap;

use model::{Board, Lookup};

use crate::layers_bin::{
    ANIMATION, Cell, ENCODER, KEY, LAYER_ANIMATION, NO_ANIMATION, Source, TABLE, TURN, all_cells, is_taken, layers_bin,
};
use crate::packet::u16_at;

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
