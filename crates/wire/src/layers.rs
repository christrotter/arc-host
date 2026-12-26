//! `_LAYERS` (`0x10`): what the keyboard says about its layers, and live edits: changed cells, which it shows at once
//! while the files that have the change are still on their way. In the firmware's `layers-overlay.md` and
//! `live-layer-edits.md`. From firmware 6.0 it takes whole layers instead, of any kind, as its `layer-files.md` says, and
//! so do the pedals from 2.0.

use model::LayerName;

use crate::layer_cells::sum;
use crate::layers_bin::Cell;
use crate::packet::{Kind, Packet, Status, answers, packet, text, u16_at, u32_at};

const INFO: u8 = 1;
const NAME: u8 = 2;
const LIVE_BEGIN: u8 = 3;
const LIVE_CELLS: u8 = 4;
const LIVE_COMMIT: u8 = 5;
const KEYCODE: u8 = 6;
const STATE: u8 = 7;
const SET: u8 = 8;
const SET_CELLS: u8 = 9;
const SET_DONE: u8 = 10;
const PER_PACKET: usize = 4;
/// what INFO's format is from firmware 6.0
const LAYER_FILES: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    /// of its `layers.bin`; `None` for one that this version doesn't know
    pub status: Option<Status>,
    pub layout_id: u32,
    pub layers: u8,
    pub cells: u16,
    /// the live edits that its `layers.bin` doesn't have yet, and the last one's number
    pub live: u8,
    pub last_live: u8,
    /// the crc-32 of the `layers.json` that its `layers.bin` was made from, or of the `setup` whose files are in use; 0
    /// without one
    pub from: u32,
    /// somebody has reset its layers on the keyboard itself
    pub were_reset: bool,
}

pub fn ask_info(id: u16) -> Packet {
    packet(Kind::Layers, INFO, id, &[])
}

pub fn read_info(reply: &Packet) -> Info {
    if reply[6] == LAYER_FILES {
        let were_reset = reply[7] == 7;
        return Info {
            // its last one means something else there
            status: if were_reset { Some(Status::Applied) } else { Status::read(reply[7]) },
            layout_id: u32_at(reply, 8),
            layers: reply[12],
            from: u32_at(reply, 13),
            were_reset,
            cells: 0,
            live: 0,
            last_live: 0,
        };
    }
    Info {
        status: Status::read(reply[7]),
        layout_id: u32_at(reply, 8),
        layers: reply[12],
        cells: u16_at(reply, 13),
        live: reply[15],
        last_live: reply[16],
        from: u32_at(reply, 17),
        were_reset: false,
    }
}

pub fn ask_name(layer: u8, id: u16) -> Packet {
    packet(Kind::Layers, NAME, id, &[layer])
}

pub fn read_name(reply: &Packet) -> LayerName {
    LayerName { name: text(&reply[10..]), is_app_place: reply[8] != 0 }
}

/// One save's changed cells, of which there can be [`crate::gaps::MAX_LIVE_CELLS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveEdit {
    /// 1-255, another one for each edit
    pub number: u8,
    /// the crc-32 of the `layers.json` with the change, and of the one before it
    pub to: u32,
    pub from: u32,
    pub cells: Vec<Cell>,
}

/// What the keyboard did with a live edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveTaken {
    Yes,
    /// there's no room, so only the files can bring it
    Full,
    /// cells are missing, or there's one that the keyboard doesn't have
    Bad,
    /// it would leave no way to its bootloader, or it's in safe start
    Refused,
    OtherFirmware,
}

impl LiveEdit {
    /// The first packet, which has a reply of its own.
    pub fn begin(&self, layout_id: u32, id: u16) -> Packet {
        let words = [self.to, self.from, layout_id].map(u32::to_be_bytes).concat();
        packet(Kind::Layers, LIVE_BEGIN, id, &[&[self.number], &words[..], &[self.cells.len() as u8]].concat())
    }

    /// The others. Only the last has a reply.
    pub fn rest(&self, id: u16) -> Vec<Packet> {
        let cells = self.cells.chunks(PER_PACKET).enumerate().map(|(i, some)| {
            let head = [self.number, (i * PER_PACKET) as u8];
            packet(Kind::Layers, LIVE_CELLS, id, &[&head, some.concat().as_slice()].concat())
        });
        cells.chain([packet(Kind::Layers, LIVE_COMMIT, id, &[self.number])]).collect()
    }
}

pub fn read_live_taken(reply: &Packet) -> Option<LiveTaken> {
    use LiveTaken::*;
    [Yes, Full, Bad, Refused, OtherFirmware].get(reply[6] as usize).copied()
}

/// Asks for one of the keyboard's own keycodes, from 0. [`crate::packet::read_keycode`] reads the reply.
pub fn ask_keycode(index: u8, id: u16) -> Packet {
    packet(Kind::Layers, KEYCODE, id, &[index])
}

/// How a layer stands on the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// another version is there, for when no key is down
    pub is_waiting: bool,
    /// of the cells that are in use ([`sum`])
    pub sum: u32,
}

pub fn ask_state(layer: u8, id: u16) -> Packet {
    packet(Kind::Layers, STATE, id, &[layer])
}

pub fn read_state(reply: &Packet) -> State {
    State { is_waiting: reply[8] != 0, sum: u32_at(reply, 9) }
}

/// Puts a whole layer on the keyboard, of any kind, at once and without a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetLayer<'a> {
    /// another one for each. The keyboard can have three coming in at the same time
    pub number: u8,
    pub layer: u8,
    pub cells: &'a [Cell],
}

/// What the keyboard did with a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerTaken {
    Yes,
    /// it's in use once no key is down
    Waiting,
    /// a packet got lost: any of them can be sent again
    Incomplete,
    /// there's a cell that the keyboard doesn't have
    Unknown,
    /// it would leave no way to its bootloader, or it's in safe start
    Refused,
    OtherFirmware,
    /// it's waiting for a key to be let go
    Busy,
}

impl SetLayer<'_> {
    /// Each has a reply but the ones in between.
    pub fn begin(&self, layout_id: u32, id: u16) -> Packet {
        let words = [sum(self.cells), layout_id].map(u32::to_be_bytes).concat();
        packet(Kind::Layers, SET, id, &[&[self.number, self.layer], &words[..]].concat())
    }

    pub fn rest(&self, id: u16) -> Vec<Packet> {
        let some = |some: &[Cell]| {
            let head = [self.number, some.len() as u8];
            packet(Kind::Layers, SET_CELLS, id, &[&head, some.as_flattened()].concat())
        };
        let done = packet(Kind::Layers, SET_DONE, id, &[self.number]);
        self.cells.chunks(PER_PACKET).map(some).chain([done]).collect()
    }

    /// All of them at once. Only the last one's answer counts ([`read_layer_answer`]).
    pub fn packets(&self, layout_id: u32, id: u16) -> Vec<Packet> {
        [vec![self.begin(layout_id, id)], self.rest(id)].concat()
    }
}

pub fn read_layer_taken(reply: &Packet) -> Option<LayerTaken> {
    use LayerTaken::*;
    [Yes, Waiting, Incomplete, Unknown, Refused, OtherFirmware, Busy].get(reply[6] as usize).copied()
}

/// How a layer went that was sent all at once, if this packet says that. The keyboard can say so with the first packet's
/// answer already, if it doesn't take the layer at all.
pub fn read_layer_answer(reply: &Packet, id: u16) -> Option<LayerTaken> {
    let taken = read_layer_taken(reply)?;
    let is_done = answers(reply, Kind::Layers, SET_DONE, id);
    let is_begun = answers(reply, Kind::Layers, SET, id) && taken != LayerTaken::Yes;
    (is_done || is_begun).then_some(taken)
}
