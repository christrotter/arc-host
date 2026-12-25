//! `_LAYERS` (`0x10`): what the keyboard says about its layers, and live edits: changed cells, which it shows at once
//! while the files that have the change are still on their way. In the firmware's `layers-overlay.md` and
//! `live-layer-edits.md`.

use model::LayerName;

use crate::layers_bin::Cell;
use crate::packet::{Kind, Packet, Status, packet, text, u16_at, u32_at};

const INFO: u8 = 1;
const NAME: u8 = 2;
const LIVE_BEGIN: u8 = 3;
const LIVE_CELLS: u8 = 4;
const LIVE_COMMIT: u8 = 5;
const PER_PACKET: usize = 4;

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
    /// the crc-32 of the `layers.json` that its `layers.bin` was made from; 0 without one
    pub from: u32,
}

pub fn ask_info(id: u16) -> Packet {
    packet(Kind::Layers, INFO, id, &[])
}

pub fn read_info(reply: &Packet) -> Info {
    Info {
        status: Status::read(reply[7]),
        layout_id: u32_at(reply, 8),
        layers: reply[12],
        cells: u16_at(reply, 13),
        live: reply[15],
        last_live: reply[16],
        from: u32_at(reply, 17),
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
