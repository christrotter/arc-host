//! A pretend keyboard: its two halves, and what it does with each packet. No I/O and no threads: [`crate::Bench`] gives
//! it packets and the time.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use model::{Board, Lookup, Names, Os, Setup};
use wire::files::LayersFile;
use wire::ident::Product;
use wire::memory::Memory;
use wire::packet::{Kind, Packet, crc32};
use wire::push::Push;
use wire::signals::{Copy, LayerLook, Meeting, OnOff, Palette, Signal, Telemetry};

use crate::overlay::{Files, Overlay};
use crate::storage::{Desk, NO_STORAGE, Storage};
use crate::{Times, from_board, is_from_host};

/// What a pretend keyboard's firmware was built with.
#[derive(Clone)]
pub struct Firmware {
    pub version: [u8; 3],
    /// its layers, its own keycodes and its layout id
    pub board: Board,
    /// `layers-factory.json` and `layer-names.json`
    pub factory: Vec<u8>,
    pub names: Vec<u8>,
}

pub struct Keyboard {
    pub firmware: Firmware,
    /// its scans in a second while it copies its files to the other half
    pub scans_while_copying: u16,
    times: Times,
    halves: [Half; 2],
    /// which half has the cable: 0 is the left one
    cable: usize,
    on: Option<Running>,
}

#[derive(Clone)]
struct Half {
    /// the chip's id, which its USB serial is made of
    chip: [u8; 12],
    storage: Storage,
    /// the factory file that it last made `layers.json` from
    seeded: Option<u32>,
}

/// What a keyboard has only while it has power.
struct Running {
    since: Instant,
    is_mounted: bool,
    files: Desk,
    /// the last file request and its reply
    answered: Option<([u8; 5], Packet)>,
    overlay: Overlay,
    app_layer: Push,
    /// one that's coming in: its number, how many entries it has, and those that came
    coming: Option<(u16, u8, Vec<Packet>)>,
    waiting: Option<Push>,
    is_key_down: bool,
    layers: BTreeSet<u8>,
    asleep: Option<Palette>,
    heartbeat: Option<Instant>,
    inactive: Option<Instant>,
    said_layers: Instant,
    said_second: Instant,
    second: u16,
    clock: Option<Packet>,
    played: Option<(u8, u8)>,
    meeting: Meeting,
    copy: OtherHalf,
}

/// The copy to the other half.
struct OtherHalf {
    state: Copy,
    /// a file changed, and this is when the host last asked for something
    due: Option<Instant>,
    until: Option<Instant>,
    /// what the other half has in use: the crc of the `layers.json` that its file was made from
    has: Option<u32>,
}

fn factory_setup(firmware: &Firmware) -> (LayersFile, Setup, Names) {
    let (file, setup) = LayersFile::read(&firmware.factory).expect("the factory's layers can be read");
    (file, setup, wire::files::read_names(&firmware.names).expect("the names can be read"))
}

impl Keyboard {
    /// `chips` are the two halves' ids, the left one's first.
    pub fn new(firmware: Firmware, chips: [[u8; 12]; 2], times: Times) -> Keyboard {
        let halves = chips.map(|chip| Half { chip, storage: Storage::default(), seeded: None });
        Keyboard { firmware, scans_while_copying: 1500, times, halves, cable: 0, on: None }
    }

    pub fn serial(&self) -> String {
        crate::serial(&self.halves[self.cable].chip)
    }

    /// What it's known by: its left half's serial.
    pub fn id(&self) -> String {
        crate::serial(&self.halves[0].chip)
    }

    pub fn storage(&self) -> &Storage {
        &self.halves[self.cable].storage
    }

    pub fn storage_mut(&mut self) -> &mut Storage {
        &mut self.halves[self.cable].storage
    }

    /// Whether the other half has all the files too.
    pub fn has_copied(&self) -> bool {
        self.running().copy.state == Copy::Same
    }

    /// Moves the cable to the other half, which takes the power with it.
    pub fn swap_cable(&mut self) {
        self.on = None;
        self.cable = 1 - self.cable;
    }

    /// Its own layers as it shows them, with the live edits.
    pub fn shown(&self) -> &Memory {
        &self.running().overlay.shown
    }

    pub fn live_edits(&self) -> usize {
        self.running().overlay.live_edits()
    }

    /// The crc of the `layers.json` that its `layers.bin` in use was made from.
    pub fn in_use(&self) -> Option<u32> {
        self.running().overlay.in_use
    }

    pub fn app_layer(&self) -> &Push {
        &self.running().app_layer
    }

    pub fn clock(&self) -> Option<Packet> {
        self.running().clock
    }

    /// The haptic effect that it was last asked to play, and on which half.
    pub fn played(&self) -> Option<(u8, u8)> {
        self.running().played
    }

    pub fn meeting(&self) -> Meeting {
        self.running().meeting
    }

    /// Whether it shows that a computer is there, and whether that one is using another keyboard.
    pub fn has_host(&self, now: Instant) -> (bool, bool) {
        let running = self.running();
        let is_there = |last: Option<Instant>| last.is_some_and(|last| now - last <= self.times.heartbeat);
        (is_there(running.heartbeat), is_there(running.inactive))
    }

    /// The layers that are on, by number, apart from the bottom one.
    pub fn layers(&self) -> &BTreeSet<u8> {
        &self.running().layers
    }

    fn running(&self) -> &Running {
        self.on.as_ref().expect("it has power")
    }

    pub fn has_power(&self) -> bool {
        self.on.is_some()
    }

    pub fn power_on(&mut self, now: Instant) {
        if self.on.is_some() {
            return;
        }
        let (_, setup, names) = factory_setup(&self.firmware);
        let overlay = Overlay::new(&Lookup::new(&setup, &names, &self.firmware.board, Os::MacOs));
        self.on = Some(Running {
            since: now,
            is_mounted: false,
            files: Desk::default(),
            answered: None,
            overlay,
            app_layer: Push::default(),
            coming: None,
            waiting: None,
            is_key_down: false,
            layers: BTreeSet::new(),
            asleep: None,
            heartbeat: None,
            inactive: None,
            said_layers: now,
            said_second: now,
            second: 0,
            clock: None,
            played: None,
            meeting: Meeting::default(),
            copy: OtherHalf { state: Copy::Unknown, due: None, until: None, has: None },
        });
    }

    pub fn power_off(&mut self) {
        self.on = None;
    }

    /// Holds a key down, or lets it go: new layers wait for that.
    pub fn hold_a_key(&mut self, is_down: bool) {
        self.on.as_mut().expect("it has power").is_key_down = is_down;
    }

    /// Turns a layer on or off, as a layer key does, and gives what the keyboard says then.
    pub fn set_layer(&mut self, layer: u8, is_on: bool) -> Vec<Packet> {
        let running = self.on.as_mut().expect("it has power");
        if if is_on { running.layers.insert(layer) } else { running.layers.remove(&layer) } {
            return vec![self.layer_state(), self.layer_look()];
        }
        vec![]
    }

    /// Goes to sleep in these colours, or wakes, and gives what it says then.
    pub fn sleep(&mut self, palette: Option<Palette>) -> Vec<Packet> {
        self.on.as_mut().expect("it has power").asleep = palette;
        match palette {
            Some(palette) => vec![Signal::Asleep(palette).packet(), self.layer_state()],
            None => vec![Signal::Awake.packet(), self.layer_look(), self.layer_state()],
        }
    }

    fn layer_state(&self) -> Packet {
        let trackball = self.firmware.board.layer(model::TRACKBALL_LAYER);
        let on = self.running().layers.iter().filter(|layer| Some(**layer) != trackball);
        let state = on.fold(0u32, |state, layer| state | 1 << layer);
        let mut rest = [&state.to_be_bytes()[..], &[0, 1, 0, 0, 0, 0]].concat();
        if let Some(Palette { is_rainbow, colours }) = self.running().asleep {
            rest[5] |= 4;
            rest.push(u8::from(is_rainbow));
            rest.extend(colours.concat());
        }
        from_board(Product::Keyboard, 0x14, 0, &rest)
    }

    fn layer_look(&self) -> Packet {
        let layer = self.running().layers.last().copied().unwrap_or(0);
        Signal::Layer(LayerLook { layer, colour: [layer * 10, 20, 30], animation: None }).packet()
    }

    /// Reads the layers again, after a mount or a change to a file.
    fn load_layers(&mut self) {
        let storage = &self.halves[self.cable].storage;
        let files = Files {
            layers_bin: storage.get("layers.bin").map(|file| file.bytes.as_slice()),
            layers: storage.get("layers.json").map(|file| file.crc),
            factory: crc32(&self.firmware.factory),
        };
        let running = self.on.as_mut().expect("it has power");
        running.overlay.load(&files, &self.firmware.board);
    }

    /// `layers.json` from the factory's, if there's none or it's still an earlier factory's.
    fn seed(&mut self) {
        let half = &mut self.halves[self.cable];
        let factory = crc32(&self.firmware.factory);
        let has = half.storage.get("layers.json").map(|file| file.crc);
        if has.is_none() || has == half.seeded && has != Some(factory) {
            half.storage.put("layers.json", self.firmware.factory.clone(), 0, b"firmware");
            half.seeded = Some(factory);
        } else if has == Some(factory) {
            half.seeded = has;
        }
    }

    fn mount(&mut self) {
        let storage = &mut self.halves[self.cable].storage;
        for (name, bytes) in
            [("layers-factory.json", &self.firmware.factory), ("layer-names.json", &self.firmware.names)]
        {
            if storage.get(name).is_none_or(|file| file.crc != crc32(bytes)) {
                storage.put(name, bytes.clone(), 0, b"firmware");
            }
        }
        self.seed();
        self.load_layers();
    }

    /// What it does by itself as time goes on, and says.
    pub fn tick(&mut self, now: Instant) -> Vec<Packet> {
        let Some(running) = &mut self.on else { return vec![] };
        if !running.is_mounted && now - running.since >= self.times.mount {
            running.is_mounted = true;
            self.mount();
        }
        self.settle();
        self.copy(now);

        let mut out = Vec::new();
        let times = &self.times;
        let has_host = self.has_host(now).0;
        let running = self.on.as_mut().expect("it has power");
        if has_host && now - running.said_layers >= times.layer_state {
            running.said_layers = now;
            out.push(self.layer_state());
        }
        let running = self.on.as_mut().expect("it has power");
        if now - running.said_second >= times.second {
            running.said_second = now;
            running.second += 1;
            let scans = if running.copy.state == Copy::Copying { self.scans_while_copying } else { 3168 };
            let telemetry = Telemetry { second: running.second, scans, copy: running.copy.state, ..Default::default() };
            if has_host {
                out.push(Signal::Telemetry(telemetry).packet());
            }
        }
        out
    }

    /// What waits for no key to be down.
    fn settle(&mut self) {
        let running = self.on.as_mut().expect("it has power");
        if running.is_key_down {
            return;
        }
        running.overlay.settle(&self.firmware.board);
        if let Some(push) = running.waiting.take() {
            let place = self.firmware.board.app_place().expect("it has a place for app layers");
            // it's on while it has anything in it
            match push == Push::default() {
                true => _ = running.layers.remove(&place),
                false => _ = running.layers.insert(place),
            }
            running.app_layer = push;
        }
    }

    /// Brings the other half's files along, once the host has been quiet for a while.
    fn copy(&mut self, now: Instant) {
        let running = self.on.as_mut().expect("it has power");
        let copy = &mut running.copy;
        if copy.due.is_some_and(|asked| now - asked >= self.times.quiet) {
            copy.due = None;
            copy.until = Some(now + self.times.copy);
            copy.state = Copy::Copying;
        }
        if copy.until.is_some_and(|until| now >= until) {
            copy.until = None;
            copy.state = Copy::Same;
            copy.has = running.overlay.in_use;
            let (this, seeded) = (self.halves[self.cable].storage.clone(), self.halves[self.cable].seeded);
            let other = &mut self.halves[1 - self.cable];
            (other.storage, other.seeded) = (this, seeded);
        }
        if let Some(has) = running.copy.has {
            running.overlay.other_half_has(has);
        }
    }

    /// What it does with a packet, and says to it.
    pub fn receive(&mut self, packet: &Packet, now: Instant) -> Vec<Packet> {
        if packet[..2] == Product::Keyboard.id().to_be_bytes() || self.on.is_none() {
            return vec![];
        }
        self.tick(now);
        let running = self.on.as_mut().expect("it has power");
        let kind = |kind: Kind| packet[2] == kind as u8;
        let mut reply = from_board(Product::Keyboard, packet[2], packet[3], &packet[4..6]);
        let mut put = |at: usize, bytes: &[u8]| reply[at..at + bytes.len()].copy_from_slice(bytes);
        match packet[2] {
            0x02 if matches!(packet[3], 0x10 | 0x11) => return self.pedal_key(packet[3] == 0x10, packet[4], packet[5]),
            0x06 => running.heartbeat = Some(now),
            0x18 => running.inactive = Some(now),
            0x17 if packet[3] == 1 => running.played = Some((packet[4], packet[5])),
            0x09 => running.clock = Some(*packet),
            0x0E => {
                let [mic, camera] = [packet[4], packet[5]].map(OnOff::read);
                running.meeting = Meeting { app: packet[6], mic, camera };
            }
            _ if kind(Kind::Ident) && packet[3] == 1 && is_from_host(packet) => {
                // its features' versions, as 5.48 has them
                const FEATURES: [u8; 20] = [8, 1, 2, 13, 2, 1, 3, 1, 1, 1, 1, 1, 1, 1, 0, 3, 1, 1, 1, 1];
                put(6, &[1]);
                put(7, &self.firmware.version);
                put(10, &[1 | u8::from(self.cable == 0) << 1, FEATURES.len() as u8]);
                put(12, &FEATURES);
                return vec![reply];
            }
            _ if kind(Kind::Firmware) && packet[3] == 0x0B => {
                put(6, &[1 | u8::from(self.cable == 0) << 1]);
                put(7, &self.halves[self.cable].chip);
                put(19, &self.halves[1 - self.cable].chip);
                return vec![reply];
            }
            _ if kind(Kind::Profile) => return self.app_layer_packet(packet),
            _ if kind(Kind::Layers) => {
                let board = &self.firmware.board;
                match packet[3] {
                    1 => {
                        put(6, &[1]);
                        put(7, &running.overlay.info(board));
                    }
                    2 => {
                        put(6, &[packet[6], board.layers.len() as u8]);
                        if let Some(layer) = board.layers.get(packet[6] as usize) {
                            put(8, &[u8::from(layer.is_app_place)]);
                            put(10, layer.name.as_bytes());
                        }
                    }
                    3 => put(6, &[running.overlay.begin(packet, board), packet[6]]),
                    4 => {
                        running.overlay.entries(packet);
                        return vec![];
                    }
                    5 => put(6, &[running.overlay.commit(packet, board), packet[6]]),
                    _ => return vec![],
                }
                self.settle();
                return vec![reply];
            }
            _ if kind(Kind::Files) => return vec![self.file_packet(packet, now)],
            _ => {}
        }
        vec![]
    }

    fn pedal_key(&mut self, is_pressed: bool, op: u8, layer: u8) -> Vec<Packet> {
        match (op, is_pressed) {
            (1, _) => self.set_layer(layer, is_pressed),
            (2, true) => self.set_layer(layer, !self.layers().contains(&layer)),
            (3, true) => {
                self.on.as_mut().expect("it has power").layers.clear();
                self.set_layer(layer, true)
            }
            _ => vec![],
        }
    }

    fn app_layer_packet(&mut self, packet: &Packet) -> Vec<Packet> {
        let number = u16::from_be_bytes([packet[4], packet[5]]);
        let ack = |status: u8| {
            let [high, low] = number.to_be_bytes();
            vec![from_board(Product::Keyboard, Kind::Profile as u8, 4, &[high, low, status, 1, 0])]
        };
        let running = self.on.as_mut().expect("it has power");
        match packet[3] {
            1 if packet[6] != 1 => return ack(3),
            1 => running.coming = Some((number, packet[7], vec![*packet])),
            2 => {
                if let Some((_, _, packets)) = running.coming.as_mut().filter(|coming| coming.0 == number) {
                    packets.push(*packet);
                }
            }
            3 => {
                let coming = running.coming.as_ref().filter(|coming| coming.0 == number && coming.1 == packet[6]);
                let all = coming.map(|(_, _, packets)| {
                    let mut entries = packets[1..].to_vec();
                    entries.sort_by_key(|entries| entries[6]);
                    entries.dedup();
                    [&packets[..1], &entries, &[*packet]].concat()
                });
                let Some(Ok(push)) = all.map(|all| Push::read(&all)) else { return ack(2) };
                running.coming = None;
                running.waiting = Some(push);
                self.settle();
                let is_applied = self.running().waiting.is_none();
                let mut out = ack(u8::from(!is_applied));
                out.extend(is_applied.then(|| self.layer_look()));
                return out;
            }
            6 => return vec![crate::keycode(Product::Keyboard, packet, &self.firmware.board.keycodes)],
            _ => {}
        }
        vec![]
    }

    fn file_packet(&mut self, packet: &Packet, now: Instant) -> Packet {
        let head: [u8; 5] = packet[..5].try_into().expect("a packet is longer");
        let running = self.on.as_mut().expect("it has power");
        if let Some((_, reply)) = running.answered.as_ref().filter(|(last, _)| *last == head) {
            return *reply;
        }
        let mut reply = from_board(Product::Keyboard, packet[2], packet[3], &[packet[4], 0]);
        let storage = &mut self.halves[self.cable].storage;
        let mut changed = None;
        match packet[3] {
            1 => {
                reply[6] = 1;
                reply[7] = if running.is_mounted { 3 } else { 1 };
                reply[12..14].copy_from_slice(&storage.used_kb().to_be_bytes());
                reply[14..16].copy_from_slice(&15_872u16.to_be_bytes());
                (reply[16], reply[17]) = (5, 21);
                reply[21] = running.copy.state as u8;
            }
            11 | 12 => {}
            _ if !running.is_mounted => reply[5] = NO_STORAGE,
            _ => match running.files.answer(storage, packet, &mut reply, now) {
                Ok(name) => changed = name,
                Err(status) => reply[5] = status,
            },
        }
        running.answered = Some((head, reply));
        if let Some(due) = &mut running.copy.due {
            *due = now;
        }
        if let Some(name) = changed {
            running.copy.due = Some(now);
            running.copy.state = Copy::Unknown;
            if name == "layers.json" && storage.get(&name).is_none() {
                self.seed();
            }
            if matches!(name.as_str(), "layers.json" | "layers.bin") {
                self.load_layers();
                self.settle();
            }
        }
        reply
    }
}

impl Times {
    /// As measured on the real boards.
    pub fn real() -> Times {
        let s = Duration::from_secs;
        Times {
            mount: s(4),
            quiet: s(2),
            copy: s(16),
            heartbeat: Duration::from_millis(2500),
            layer_state: s(2),
            second: s(1),
            follow: s(5),
        }
    }

    /// The same, this many times as fast.
    pub fn faster(by: u32) -> Times {
        let Times { mount, quiet, copy, heartbeat, layer_state, second, follow } = Times::real();
        Times {
            mount: mount / by,
            quiet: quiet / by,
            copy: copy / by,
            heartbeat: heartbeat / by,
            layer_state: layer_state / by,
            second: second / by,
            follow: follow / by,
        }
    }
}
