//! Pretend foot pedals: what they do with an app layer, with the block of the keyboard's own layers, and with the
//! keyboard's layer state. As their `pedal_layers.c`, and before 2.0 their `layer_block.c` and `app_profile.c`.

use std::time::Instant;

use flash::Chip;
use model::{Board, LayerName, Pedals as Known};
use wire::ident::Product;
use wire::layer_cells::Cells;
use wire::packet::{Kind, Packet, Status, crc32, u16_at, u32_at};
use wire::pedals::read_block;
use wire::push::Push;

use crate::whole_layers::WholeLayers;
use crate::{Times, from_board, is_from_host};

const MAX_BLOCK: usize = 512;
const HEADER: usize = 16;

/// The foot without the cable, once they've met.
#[derive(Clone, Debug)]
pub struct OtherFoot {
    pub chip: [u8; 12],
    pub version: [u8; 3],
    pub crc: u32,
}

/// One foot, the one with the cable.
pub struct Pedals {
    pub is_left: bool,
    pub other: Option<OtherFoot>,
    /// as with the keyboard's
    pub may_flash: bool,
    /// its firmware's size and crc
    build: (u32, u32),
    pub version: [u8; 3],
    /// their own keycodes, and their layout id
    pub known: Known,
    /// the layers that they know, which are the keyboard's
    board: Board,
    times: Times,
    chip: [u8; 12],
    /// their block, which a power cut leaves as it is
    block: Vec<u8>,
    /// the same from firmware 2.0 on
    whole: WholeLayers,
    on: Option<Running>,
}

struct Running {
    /// they answer some things only to a host that has asked who they are
    is_asked: bool,
    app_layer: Push,
    coming: Option<Vec<Packet>>,
    /// a block that's coming in: its length and its crc
    staging: Option<(usize, u32, Vec<u8>)>,
    waiting: Option<Vec<u8>>,
    is_pedal_down: bool,
    /// the keyboard's layers that are on, and when it last said so
    follows: Option<(u32, Instant)>,
    starts_bootloader: Option<Instant>,
}

impl Pedals {
    pub fn new(known: Known, layers: Vec<LayerName>, chip: [u8; 12], times: Times) -> Pedals {
        let whole = WholeLayers::new(Product::Pedals, [false; 2], vec![vec![]; layers.len()]);
        Pedals {
            board: Board { layout_id: known.layout_id, layers, ..Board::default() },
            whole,
            is_left: true,
            other: None,
            may_flash: false,
            build: (100, 1),
            version: [1, 7, 0],
            known,
            times,
            chip,
            block: vec![],
            on: None,
        }
    }

    pub(crate) fn flash(&mut self, file: &[u8]) {
        let (version, crc, size) = crate::read_build(file, Chip::Pedals);
        (self.version, self.build) = (version, (size, crc));
    }

    pub(crate) fn starts_bootloader(&self, now: Instant) -> bool {
        self.on.as_ref().is_some_and(|on| on.starts_bootloader.is_some_and(|at| now >= at))
    }

    /// From this version on they say more of their firmware, and start their bootloader when they're asked to.
    fn is_new(&self) -> bool {
        self.version >= [1, 8, 0]
    }

    /// From this one on they take every layer as the keyboard does.
    fn takes_layers(&self) -> bool {
        self.version >= [2, 0, 0]
    }

    /// What they have on each layer, the app's too.
    pub fn cells(&self) -> Vec<Cells> {
        (0..self.board.layers.len() as u8).map(|layer| self.whole.cells(layer).clone()).collect()
    }

    pub fn serial(&self) -> String {
        crate::serial(&self.chip)
    }

    pub fn block(&self) -> &[u8] {
        &self.block
    }

    pub fn app_layer(&self) -> &Push {
        &self.on.as_ref().expect("they have power").app_layer
    }

    /// The keyboard's layers that they follow, a bit each.
    pub fn follows(&self, now: Instant) -> Option<u32> {
        let (state, heard) = self.on.as_ref()?.follows?;
        (now - heard <= self.times.follow).then_some(state)
    }

    pub fn has_power(&self) -> bool {
        self.on.is_some()
    }

    pub fn power_on(&mut self) {
        let running = || Running {
            is_asked: false,
            app_layer: Push::default(),
            coming: None,
            staging: None,
            waiting: None,
            is_pedal_down: false,
            follows: None,
            starts_bootloader: None,
        };
        self.on.get_or_insert_with(running);
    }

    pub fn power_off(&mut self) {
        self.on = None;
        self.whole.power_off(&self.board);
    }

    pub fn hold_a_pedal(&mut self, is_down: bool) {
        self.on.as_mut().expect("they have power").is_pedal_down = is_down;
        self.settle();
    }

    /// What a layer key on a pedal says to the keyboard.
    pub fn layer_key(&self, is_pressed: bool, op: u8, layer: u8) -> Packet {
        from_board(Product::Pedals, 0x02, if is_pressed { 0x10 } else { 0x11 }, &[op, layer])
    }

    fn settle(&mut self) {
        let running = self.on.as_mut().expect("they have power");
        if running.is_pedal_down {
            return;
        }
        if let Some(block) = running.waiting.take() {
            self.block = block;
        }
        self.whole.settle(&self.board);
    }

    /// What they make of a block: whether they can use it.
    fn check(&self, block: &[u8]) -> Status {
        if !block.starts_with(b"PL") {
            return Status::None;
        }
        if block.len() < HEADER || block[2] != 2 || u32_at(block, 8) != self.known.layout_id {
            return Status::OtherFirmware;
        }
        if read_block(block).is_ok() { Status::Applied } else { Status::Damaged }
    }

    pub fn receive(&mut self, packet: &Packet, now: Instant) -> Vec<Packet> {
        if packet[..2] == Product::Pedals.id().to_be_bytes() || self.on.is_none() {
            return vec![];
        }
        let (is_new, takes_layers) = (self.is_new(), self.takes_layers());
        let sides = 1 | u8::from(self.is_left) << 1;
        let running = self.on.as_mut().expect("they have power");
        let kind = |kind: Kind| packet[2] == kind as u8;
        let mut reply = from_board(Product::Pedals, packet[2], packet[3], &packet[4..6]);
        let mut put = |at: usize, bytes: &[u8]| reply[at..at + bytes.len()].copy_from_slice(bytes);
        match packet[2] {
            0x14 => running.follows = Some((u32_at(packet, 4), now)),
            _ if kind(Kind::Ident) && packet[3] == 1 && is_from_host(packet) => {
                running.is_asked = true;
                // its features' versions, as 1.7 and 2.0 have them
                let [app_layers, layers, block] = if takes_layers { [0, 14, 1] } else { [5, 0, 3] };
                let is_new = u8::from(is_new);
                let features = [app_layers, 0, 0, layers, 1 + is_new, 0, is_new, 0, 0, 0, 0, 0, 0, 0, block];
                put(6, &[1]);
                put(7, &self.version);
                put(10, &[sides, features.len() as u8]);
                put(12, &features);
                return vec![reply];
            }
            _ if kind(Kind::Firmware) && is_new && packet[3] == 0x0B => {
                put(6, &[u8::from(self.other.is_some()) | sides & 2]);
                put(7, &self.chip);
                if let Some(other) = &self.other {
                    put(19, &other.chip);
                }
                return vec![reply];
            }
            _ if kind(Kind::Firmware) && is_new && packet[3] == 6 => {
                assert!(self.may_flash && packet[6..10] == *b"FLSH", "nothing may ask for that");
                running.starts_bootloader = Some(now + self.times.before_restart);
                return vec![reply];
            }
            _ if kind(Kind::Firmware) && is_new && packet[3] == 1 && packet[6] == 1 => {
                put(6, &[1]);
                if let Some(other) = &self.other {
                    put(7, &[1 | 2 | u8::from(!self.is_left) << 3]);
                    put(8, &other.version);
                    put(15, &other.crc.to_be_bytes());
                }
                return vec![reply];
            }
            // before that only the foot with the cable, and no crc
            _ if kind(Kind::Firmware) && packet[3] == 1 && is_from_host(packet) && running.is_asked => {
                put(6, &[packet[6]]);
                if packet[6] == 0 {
                    put(7, &[1 | 4 | u8::from(is_new) << 1 | u8::from(self.is_left) << 3]);
                    put(8, &self.version);
                    if is_new {
                        put(11, &self.build.0.to_be_bytes());
                        put(15, &self.build.1.to_be_bytes());
                    }
                }
                return vec![reply];
            }
            _ if kind(Kind::Layers) && takes_layers && is_from_host(packet) && running.is_asked => {
                return self.layers_packet(packet, reply);
            }
            _ if kind(Kind::Profile) && !takes_layers => return self.app_layer_packet(packet),
            _ if kind(Kind::PedalLayers) && !takes_layers && is_from_host(packet) && running.is_asked => {
                return self.block_packet(packet, reply);
            }
            _ => {}
        }
        vec![]
    }

    fn layers_packet(&mut self, packet: &Packet, mut reply: Packet) -> Vec<Packet> {
        if packet[3] == 6 {
            return vec![crate::keycode(Product::Pedals, packet, &self.known.keycodes)];
        }
        let Some(answer) = self.whole.answer(packet, &self.board) else { return vec![] };
        reply[6..6 + answer.len()].copy_from_slice(&answer);
        self.settle();
        if packet[3] == 10 && reply[6] == 1 {
            reply[6] = u8::from(self.whole.is_waiting(packet[6]));
        }
        vec![reply]
    }

    fn app_layer_packet(&mut self, packet: &Packet) -> Vec<Packet> {
        let running = self.on.as_mut().expect("they have power");
        let ack = |status: u8| vec![from_board(Product::Pedals, 0x0A, 4, &[packet[4], packet[5], status, 1, 0])];
        match packet[3] {
            1 => running.coming = Some(vec![*packet]),
            2 => {
                if let Some(coming) = running.coming.as_mut().filter(|coming| coming[0][4..6] == packet[4..6]) {
                    coming.push(*packet);
                }
            }
            3 => {
                let coming = running.coming.take().filter(|coming| coming[0][4..6] == packet[4..6]);
                let push = coming.map(|coming| Push::read(&[coming.as_slice(), &[*packet]].concat()));
                let is_whole = matches!(push, Some(Ok(_)));
                if let Some(Ok(push)) = push {
                    running.app_layer = push;
                }
                return if running.is_asked { ack(if is_whole { 0 } else { 2 }) } else { vec![] };
            }
            _ => {}
        }
        vec![]
    }

    fn block_packet(&mut self, packet: &Packet, mut reply: Packet) -> Vec<Packet> {
        let status = self.check(&self.block);
        let running = self.on.as_mut().expect("they have power");
        let mut put = |at: usize, bytes: &[u8]| reply[at..at + bytes.len()].copy_from_slice(bytes);
        match packet[3] {
            1 => {
                let has_block = matches!(status, Status::Applied);
                let status = if running.waiting.is_some() { Status::Pending } else { status };
                put(6, &[2, status as u8]);
                put(8, &self.known.layout_id.to_be_bytes());
                if has_block {
                    put(12, &self.block[12..16]);
                    put(16, &self.block[4..8]);
                }
                put(20, &[1]);
                put(25, &[u8::from(running.waiting.is_some())]);
            }
            2 => return vec![crate::keycode(Product::Pedals, packet, &self.known.keycodes)],
            3 => {
                let length = u16_at(packet, 6) as usize;
                let result = match () {
                    () if running.waiting.is_some() => 1,
                    () if !(HEADER..=MAX_BLOCK).contains(&length) => 2,
                    () => {
                        running.staging = Some((length, u32_at(packet, 8), vec![]));
                        0
                    }
                };
                put(6, &[result]);
            }
            4 => {
                let (from, count) = (u16_at(packet, 6) as usize, packet[8] as usize);
                let mut result = 4;
                if let Some((length, _, bytes)) = &mut running.staging {
                    result = 3;
                    if from == bytes.len() && (1..=20).contains(&count) && from + count <= *length {
                        bytes.extend(&packet[9..9 + count]);
                        result = 0;
                    }
                    put(7, &(bytes.len() as u16).to_be_bytes());
                }
                put(6, &[result]);
            }
            5 => {
                let whole = running.staging.take_if(|(length, _, bytes)| bytes.len() == *length);
                let result = match whole {
                    None => 7,
                    Some((_, crc, bytes)) if crc32(&bytes) != crc => 5,
                    Some((_, _, bytes)) => match self.check(&bytes) {
                        Status::Applied => {
                            self.on.as_mut().expect("they have power").waiting = Some(bytes);
                            0
                        }
                        Status::OtherFirmware => 6,
                        _ => 5,
                    },
                };
                put(6, &[result]);
                self.settle();
            }
            _ => return vec![],
        }
        vec![reply]
    }
}
