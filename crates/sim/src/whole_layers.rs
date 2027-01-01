//! A pretend keyboard's layers with firmware 6.0, as its `layers_run.c` keeps them: every layer is one list of cells,
//! from the template, its file, or the computer. The pedals' from 2.0 are the same without the files (`pedal_layers.c`).

use model::{Board, Effect};
use wire::ident::Product;
use wire::layer_cells::{Cells, has_way_out, read_layer, sum};
use wire::layer_files::{FileKind, KEYCODES, RESET, SETUP, layer_file, listed, parts};
use wire::layers_bin::{Cell, read_keycodes};
use wire::packet::{Packet, u32_at};

use crate::keyboard::layer_name;
use crate::storage::Storage;

// its status
const NO_FILES: u8 = 0;
const IN_USE: u8 = 1;
const WAITING: u8 = 2;
const OTHER_FIRMWARE: u8 = 3;
const DAMAGED: u8 = 4;
const REFUSED: u8 = 5;
const WERE_RESET: u8 = 7;

// where a layer is from
const TEMPLATE: u8 = 0;
const FILE: u8 = 1;
const COMPUTER: u8 = 2;

// how it went with a layer from the computer
const SET_IN_USE: u8 = 0;
const SET_WAITING: u8 = 1;
const SET_INCOMPLETE: u8 = 2;
const SET_UNKNOWN: u8 = 3;
const SET_REFUSED: u8 = 4;
const SET_OTHER_FIRMWARE: u8 = 5;
const SET_BUSY: u8 = 6;
const SLOTS: usize = 3;
/// what a cell of an animation's effect begins with after its layer: the kind and, two on, the field
const EFFECT: (u8, u8) = (10, 0);
/// and a ball's setting
const TRACKBALL: u8 = 13;

struct Slot {
    number: u8,
    layer: u8,
    sum: u32,
    cells: Cells,
    is_waiting: bool,
}

/// What the files say, before it's in use.
struct Read {
    status: u8,
    setup: u32,
    layers: Vec<(Cells, u8)>,
}

pub struct WholeLayers {
    on: Product,
    /// from firmware 6.7 an encoder can show the computer's volume, and before that there's no such animation
    shows_volume: bool,
    /// from 6.8 the leds after it can be one colour
    has_volume_rest: bool,
    /// from 6.15 a ball has a speed of its own for scrolling
    has_scroll_speed: bool,
    template: Vec<Cells>,
    /// each with where it's from
    layers: Vec<(Cells, u8)>,
    status: u8,
    /// the crc of the `setup` in use
    in_use: u32,
    next: Option<Read>,
    /// the oldest first
    slots: Vec<Slot>,
}

impl WholeLayers {
    pub fn new(on: Product, has: [bool; 3], template: Vec<Cells>) -> WholeLayers {
        let [shows_volume, has_volume_rest, has_scroll_speed] = has;
        let layers = template.iter().map(|cells| (cells.clone(), TEMPLATE)).collect();
        WholeLayers {
            on,
            shows_volume,
            has_volume_rest,
            has_scroll_speed,
            template,
            layers,
            status: NO_FILES,
            in_use: 0,
            next: None,
            slots: vec![],
        }
    }

    pub fn cells(&self, layer: u8) -> &Cells {
        &self.layers[layer as usize].0
    }

    fn takes(&self, cells: &Cells) -> bool {
        read_layer(self.on, cells).is_ok()
            && (self.shows_volume
                || cells.iter().all(|cell| (cell[1], cell[3]) != EFFECT || cell[5] != Effect::Volume as u8))
            && (self.has_volume_rest || cells.iter().all(|cell| (cell[1], cell[3]) != (EFFECT.0, 6)))
            && (self.has_scroll_speed || cells.iter().all(|cell| (cell[1], cell[3]) != (TRACKBALL, 6)))
    }

    pub fn in_use(&self) -> Option<u32> {
        (self.status != NO_FILES).then_some(self.in_use)
    }

    /// A file changed, or the storage was just mounted.
    pub fn load(&mut self, storage: &Storage, board: &Board) {
        self.next = Some(self.read(storage, board));
    }

    fn read(&self, storage: &Storage, board: &Board) -> Read {
        let template = || self.template.iter().map(|cells| (cells.clone(), TEMPLATE)).collect();
        let mut out = Read { status: NO_FILES, setup: 0, layers: template() };
        let Some(setup) = storage.get(SETUP) else { return out };
        out.setup = setup.crc;
        out.status = DAMAGED;
        let Ok((_, list, _)) = parts(FileKind::Setup, &setup.bytes) else { return out };
        if storage.get(RESET).is_some() {
            out.status = WERE_RESET;
            return out;
        }
        // a file counts only if it's the one in the setup, which can be an earlier version of it
        let numbers = |name: &str, kind: FileKind| {
            let crc = listed(list, name)?;
            let file = storage.versions(name).find(|file| file.crc == crc);
            Some(match file.map(|file| parts(kind, &file.bytes)) {
                Some(Ok((id, numbers, _))) if id == board.layout_id => Ok(numbers.to_vec()),
                Some(Ok(_)) => Err(OTHER_FIRMWARE),
                Some(Err(_)) | None => Err(DAMAGED),
            })
        };
        match numbers(KEYCODES, FileKind::Keycodes) {
            Some(Ok(section)) if read_keycodes(&section, 0).is_ok() => {}
            Some(Err(status)) => {
                out.status = status;
                return out;
            }
            Some(Ok(_)) => return out,
            None => {}
        }
        out.status = IN_USE;
        for (number, known) in (0..).zip(&board.layers).filter(|(_, known)| !known.is_app_place) {
            match numbers(&layer_file(&known.name), FileKind::Layer) {
                None => {}
                Some(Err(status)) => out.status = status,
                Some(Ok(numbers)) => {
                    let cells = numbers.as_chunks::<6>().0.to_vec();
                    let is_right = cells.as_flattened().len() == numbers.len()
                        && cells.iter().all(|cell| cell[0] == number)
                        && self.takes(&cells);
                    match is_right {
                        true => out.layers[number as usize] = (cells, FILE),
                        false => out.status = DAMAGED,
                    }
                }
            }
        }
        out
    }

    /// Takes what's waiting, now that no key is down. Says whether anything's different.
    pub fn settle(&mut self, board: &Board) -> bool {
        let sums = |layers: &[(Cells, u8)]| layers.iter().map(|(cells, _)| sum(cells)).collect::<Vec<_>>();
        let before = sums(&self.layers);
        if let Some(Read { status, setup, layers }) = self.next.take() {
            let is_own = |at: usize| board.app_place() != Some(at as u8);
            let ways_out =
                layers.iter().enumerate().filter(|(at, (cells, _))| is_own(*at) && has_way_out(cells, board));
            self.status = if ways_out.count() == 0 { REFUSED } else { status };
            if self.status != REFUSED {
                self.in_use = setup;
                for (at, layer) in layers.into_iter().enumerate().filter(|(at, _)| is_own(*at)) {
                    self.layers[at] = layer;
                }
            }
        }
        for slot in self.slots.extract_if(.., |slot| slot.is_waiting) {
            self.layers[slot.layer as usize] = (slot.cells, COMPUTER);
        }
        before != sums(&self.layers)
    }

    /// Without power only the layers that are kept stay, and they don't have the app's.
    pub fn power_off(&mut self, board: &Board) {
        self.slots.clear();
        let place = board.app_place().expect("they have a place for the app's");
        self.layers[place as usize] = (vec![], TEMPLATE);
    }

    /// The answer to one of the computer's packets, from its seventh byte on. `None` if it has none.
    pub fn answer(&mut self, packet: &Packet, board: &Board) -> Option<Vec<u8>> {
        Some(match packet[3] {
            1 => self.info(board),
            2 => layer_name(board, packet[6]),
            7 => self.state(packet[6]),
            8 => vec![self.begin(packet, board), packet[6]],
            9 => {
                self.take_cells(packet);
                return None;
            }
            10 => vec![self.done(packet, board), packet[6]],
            _ => return None,
        })
    }

    /// The reply to INFO, from its seventh byte on.
    fn info(&self, board: &Board) -> Vec<u8> {
        let status = if self.next.is_some() { WAITING } else { self.status };
        let mut out = vec![2, status];
        out.extend(board.layout_id.to_be_bytes());
        out.push(board.layers.len() as u8);
        out.extend(self.in_use.to_be_bytes());
        out
    }

    fn state(&self, layer: u8) -> Vec<u8> {
        let Some((cells, from)) = self.layers.get(layer as usize) else { return vec![layer] };
        let is_waiting = self.slots.iter().any(|slot| slot.layer == layer && slot.is_waiting);
        [&[layer, *from, u8::from(is_waiting)][..], &sum(cells).to_be_bytes()].concat()
    }

    fn begin(&mut self, request: &Packet, board: &Board) -> u8 {
        let (number, layer) = (request[6], request[7]);
        if u32_at(request, 12) != board.layout_id || layer as usize >= self.layers.len() {
            return SET_OTHER_FIRMWARE;
        }
        self.slots.retain(|slot| slot.number != number && slot.layer != layer);
        if self.slots.len() == SLOTS {
            let Some(oldest) = self.slots.iter().position(|slot| !slot.is_waiting) else { return SET_BUSY };
            self.slots.remove(oldest);
        }
        self.slots.push(Slot { number, layer, sum: u32_at(request, 8), cells: vec![], is_waiting: false });
        SET_IN_USE
    }

    fn take_cells(&mut self, request: &Packet) {
        let slot = self.slots.iter_mut().find(|slot| slot.number == request[6] && !slot.is_waiting);
        let some = request[8..].as_chunks::<6>().0.iter().take(request[7] as usize);
        if let Some(slot) = slot {
            slot.cells.extend(some);
        }
    }

    fn done(&mut self, request: &Packet, board: &Board) -> u8 {
        let Some(at) = self.slots.iter().position(|slot| slot.number == request[6]) else { return SET_INCOMPLETE };
        let slot = &mut self.slots[at];
        if slot.is_waiting {
            return SET_WAITING;
        }
        slot.cells.sort();
        slot.cells.dedup();
        let slot = &self.slots[at];
        let layer = slot.layer;
        if !self.takes(&slot.cells) || slot.cells.iter().any(|cell: &Cell| cell[0] != layer) {
            self.slots.remove(at);
            return SET_UNKNOWN;
        }
        if sum(&slot.cells) != slot.sum {
            return SET_INCOMPLETE;
        }
        let has_out = |other: u8| match other == layer {
            true => has_way_out(&self.slots[at].cells, board),
            false => has_way_out(self.cells(other), board),
        };
        let mut own = (0..self.layers.len() as u8).filter(|other| board.app_place() != Some(*other));
        // each foot has a button for its bootloader
        if self.on == Product::Keyboard && board.app_place() != Some(layer) && !own.any(has_out) {
            self.slots.remove(at);
            return SET_REFUSED;
        }
        self.slots[at].is_waiting = true;
        SET_WAITING
    }

    /// Whether a layer from the computer still waits for keys, just after its last packet and a settle.
    pub fn is_waiting(&self, number: u8) -> bool {
        self.slots.iter().any(|slot| slot.number == number && slot.is_waiting)
    }

    pub fn is_damaged(&self) -> bool {
        self.next.as_ref().map_or(self.status, |next| next.status) == DAMAGED
    }
}
