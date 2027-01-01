//! A pretend keyboard: its two halves, and what it does with each packet. No I/O and no threads: [`crate::Bench`] gives
//! it packets and the time.

use std::collections::{BTreeSet, VecDeque};
use std::mem;
use std::time::{Duration, Instant};

use flash::Chip;
use model::{Board, Lookup, Names, Os, Setup};
use wire::files::LayersFile;
use wire::firmware::Field;
use wire::ident::Product;
use wire::layer_cells::{Cells, layer_cells};
use wire::layer_files::{KEYCODES, RESET, SETUP};
use wire::memory::Memory;
use wire::packet::{Kind, Packet, crc32};
use wire::push::Push;
use wire::signals::{Copy, LayerLook, Meeting, Motion, Moved, OnOff, Signal, Sleep, Telemetry, Volume, read_volume};

use crate::overlay::{Files, Overlay};
use crate::storage::{Desk, NO_STORAGE, Storage};
use crate::whole_layers::WholeLayers;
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
    /// zlib's crc of all of it
    pub crc: u32,
}

/// Its settings' fields, in the order of `settings_schema.c`, with their places and sizes. The first are QMK's own.
const FIELDS: [(&str, u16, u8); 28] = [
    ("magic", 0, 2),
    ("debug", 2, 1),
    ("default_layer", 3, 1),
    ("keymap", 4, 2),
    ("backlight", 6, 1),
    ("audio", 7, 1),
    ("rgblight", 8, 4),
    ("unicode", 12, 1),
    ("steno", 13, 1),
    ("handedness", 14, 1),
    ("rgb_matrix", 23, 8),
    ("haptic", 31, 4),
    ("rgblight_ext", 35, 1),
    ("connection", 36, 1),
    ("cpi_right", 15, 1),
    ("cpi_left", 16, 1),
    ("cpi_dragscroll", 17, 1),
    ("motion_record", 18, 1),
    ("user_version", 19, 4),
    ("sparkle_palette", 37, 1),
    ("haptic_effect", 38, 4),
    ("hold_mode", 42, 1),
    ("tapping_term", 43, 2),
    ("oneshot_timeout", 45, 2),
    ("haptic_when", 47, 1),
    ("haptic_motor", 48, 1),
    ("haptic_drive", 49, 4),
    ("haptic_timing", 53, 4),
];
const MEMORY: usize = 57;
type Settings = [u8; MEMORY];

/// Whose setting it is: 2 is the user's own.
fn block(name: &str, at: u16) -> u8 {
    if at >= 37 || name == "user_version" { 2 } else { u8::from((15..19).contains(&at)) }
}

fn field<'m>(memory: &'m mut Settings, name: &str) -> &'m mut [u8] {
    let (_, at, size) = FIELDS.into_iter().find(|(one, ..)| *one == name).expect("it has no such setting");
    &mut memory[at as usize..][..size as usize]
}

/// How this version lists them, with this format for the user's own.
pub fn fields(version: [u8; 3], user_format: u32) -> Vec<Field> {
    let field = |(name, at, size): (&str, u16, u8)| {
        let name = if name == "motion_record" && version < MOTION { "kb_unused" } else { name };
        let name = if name == "haptic_motor" && version < [5, 50, 0] { "user_unused" } else { name };
        let format = if name == "user_version" { user_format } else { u32::from(!name.ends_with("unused")) };
        Field { name: name.into(), at, size, block: block(name, at), format }
    };
    let has = |name: &str| match name {
        "haptic_drive" => version >= MOTOR_VALUES,
        "haptic_timing" => version >= MOTOR_TIMING,
        _ => true,
    };
    FIELDS.into_iter().filter(|(name, ..)| has(name)).map(field).collect()
}

pub struct Keyboard {
    pub firmware: Firmware,
    /// its scans in a second while it copies its files to the other half
    pub scans_while_copying: u16,
    /// the version on the half without the cable. `None` while that hasn't said
    pub other_version: Option<[u8; 3]>,
    /// how often it's asked about the other half after its next starts before they've met
    pub meets_after: usize,
    /// the other half's switch says the same side as this one's
    pub has_wrong_side: bool,
    /// zlib's crc of the other half's firmware, if it was written through the cable between them
    pub other_crc: Option<u32>,
    /// how the next writes of that firmware end: a status and a step, as in the firmware's `rom_link.c`
    pub other_fails: Vec<(u8, u8)>,
    /// how often it began to write that
    pub other_writes: usize,
    /// it can send its other half what it runs itself, as from 6.9
    pub sends_itself: bool,
    /// whether it was told to do that without its loader, for each time
    pub slow_ways: Vec<bool>,
    /// its storage only comes after the other half was written, as if it took very long
    pub mounts_after_other: bool,
    /// its storage failed its test at the start, so it refuses everything about files for good
    pub has_no_storage: bool,
    /// a test has to allow it: nothing else may ever start a bootloader
    pub may_flash: bool,
    /// whether it was last told to show that it's being flashed
    pub has_stripes: bool,
    /// the next firmware that it's given has its own settings in another way, with this format, and resets them
    pub next_format: Option<u32>,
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
    /// its settings, and the format of the user's own
    memory: Settings,
    format: u32,
}

/// What a keyboard has only while it has power.
struct Running {
    since: Instant,
    /// of `meets_after`, those that are left
    unmet: usize,
    is_mounted: bool,
    files: Desk,
    /// the last file request and its reply
    answered: Option<([u8; 5], Packet)>,
    overlay: Overlay,
    /// with firmware 6.0, in place of the overlay and the app layer
    whole: Option<WholeLayers>,
    app_layer: Push,
    /// one that's coming in: its number, how many entries it has, and those that came
    coming: Option<(u16, u8, Vec<Packet>)>,
    waiting: Option<Push>,
    is_key_down: bool,
    layers: BTreeSet<u8>,
    asleep: Option<Sleep>,
    heartbeat: Option<Instant>,
    inactive: Option<Instant>,
    said_layers: Instant,
    said_second: Instant,
    second: u16,
    clock: Option<Packet>,
    played: Option<(u8, u8)>,
    /// the motor that it was last asked to try: its kind and values as they're saved
    tried: Option<[u8; 9]>,
    meeting: Meeting,
    /// the computer's, and when it said so
    volume: Option<(Volume, Instant)>,
    copy: OtherHalf,
    /// its settings as they were when it started
    uses: Settings,
    /// the demo that runs, by its number in the packet
    demo: u8,
    /// it has been asked to start again, and does it then
    restarts: Option<Instant>,
    /// the same for its bootloader
    starts_bootloader: Option<Instant>,
    /// what it has printed that nobody has read yet
    printed: VecDeque<u8>,
    /// the number of its next packet about a trackball or a mouse button
    motion: u8,
}

impl Running {
    /// Whether the other half has been heard, for one more question about it.
    fn has_met(&mut self) -> bool {
        let has_met = self.unmet == 0;
        self.unmet = self.unmet.saturating_sub(1);
        has_met
    }
}

/// The first version with a file for each layer.
const LAYER_FILES: [u8; 3] = [6, 0, 0];
/// from this one on the haptic motors' values are settings
const MOTOR_VALUES: [u8; 3] = [6, 3, 0];
/// and from this one on an LRA's timing
const MOTOR_TIMING: [u8; 3] = [6, 17, 0];
/// from this one on an encoder's leds can show the computer's volume
const VOLUME: [u8; 3] = [6, 7, 0];
/// from this one on the leds after the volume can be one colour
const VOLUME_REST: [u8; 3] = [6, 8, 0];
/// from this one on a ball has a speed of its own for scrolling
const SCROLL_SPEED: [u8; 3] = [6, 15, 0];
/// from this one on it can send how its trackballs move
const MOTION: [u8; 3] = [6, 6, 0];
/// from this one on it has a second demo, and starting one wakes it
const DEMO_WAVE: [u8; 3] = [6, 12, 0];

/// The copy to the other half.
struct OtherHalf {
    state: Copy,
    /// a file changed, and this is when the host last asked for something
    due: Option<Instant>,
    until: Option<Instant>,
    /// what the other half has in use: the crc of the `layers.json` that its file was made from
    has: Option<u32>,
}

/// The reply to a layer's NAME, from its seventh byte on.
pub(crate) fn layer_name(board: &Board, number: u8) -> Vec<u8> {
    let mut out = vec![number, board.layers.len() as u8];
    if let Some(layer) = board.layers.get(number as usize) {
        out.extend([u8::from(layer.is_app_place), 0]);
        out.extend(layer.name.as_bytes());
    }
    out
}

fn factory_setup(firmware: &Firmware) -> (LayersFile, Setup, Names) {
    let (file, setup) = LayersFile::read(&firmware.factory).expect("the factory's layers can be read");
    (file, setup, wire::files::read_names(&firmware.names).expect("the names can be read"))
}

impl Keyboard {
    /// `chips` are the two halves' ids, the left one's first.
    pub fn new(firmware: Firmware, chips: [[u8; 12]; 2], times: Times) -> Keyboard {
        let halves =
            chips.map(|chip| Half { chip, storage: Storage::default(), seeded: None, memory: [0; MEMORY], format: 1 });
        let other_version = Some(firmware.version);
        Keyboard {
            firmware,
            scans_while_copying: 1500,
            other_version,
            meets_after: 0,
            has_wrong_side: false,
            other_crc: None,
            other_fails: vec![],
            other_writes: 0,
            sends_itself: false,
            slow_ways: vec![],
            mounts_after_other: false,
            has_no_storage: false,
            may_flash: false,
            next_format: None,
            has_stripes: false,
            times,
            halves,
            cable: 0,
            on: None,
        }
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
        let this = (self.firmware.version, self.firmware.crc);
        let other = (self.other_version.unwrap_or(this.0), self.other_crc());
        (self.firmware.version, self.firmware.crc) = other;
        (self.other_version, self.other_crc) = (Some(this.0), Some(this.1));
    }

    fn other_crc(&self) -> u32 {
        let is_another = self.other_version.is_some_and(|version| version != self.firmware.version);
        self.other_crc.unwrap_or(self.firmware.crc ^ u32::from(is_another))
    }

    /// One of the settings that the half with the cable has in its memory.
    pub fn is_set_to(&self, name: &str) -> Vec<u8> {
        field(&mut self.halves[self.cable].memory.clone(), name).to_vec()
    }

    /// What a bootloader does with a build. Its first three bytes are its version here, and it doesn't end with `0xFF`.
    pub(crate) fn flash(&mut self, file: &[u8]) {
        let (version, crc, _) = crate::read_build(file, Chip::Keyboard);
        self.other_crc = Some(self.other_crc());
        (self.firmware.version, self.firmware.crc) = (version, crc);
        let half = &mut self.halves[self.cable];
        if let Some(format) = self.next_format.filter(|format| *format != half.format) {
            half.format = format;
            for (name, at, size) in FIELDS.into_iter().filter(|(name, at, _)| block(name, *at) == 2) {
                let value = u8::from(name == "user_version");
                half.memory[at as usize..][..size as usize].fill(value);
            }
        }
    }

    pub(crate) fn starts_bootloader(&self, now: Instant) -> bool {
        self.on.as_ref().is_some_and(|on| on.starts_bootloader.is_some_and(|at| now >= at))
    }

    /// Its layers as it shows them, with firmware 6.0.
    pub fn cells(&self) -> Vec<Cells> {
        let whole = self.running().whole.as_ref().expect("its firmware is older");
        (0..self.firmware.board.layers.len() as u8).map(|layer| whole.cells(layer).clone()).collect()
    }

    pub fn has_layer_files(&self) -> bool {
        self.firmware.version >= LAYER_FILES
    }

    /// Its own layers as it shows them, with the live edits. With firmware before 6.0.
    pub fn shown(&self) -> &Memory {
        &self.running().overlay.shown
    }

    pub fn live_edits(&self) -> usize {
        self.running().overlay.live_edits()
    }

    /// The crc of the `layers.json` that its `layers.bin` in use was made from, or of the `setup` in use.
    pub fn in_use(&self) -> Option<u32> {
        let running = self.running();
        running.whole.as_ref().map_or(running.overlay.in_use, WholeLayers::in_use)
    }

    /// Somebody resets its layers on its own screen.
    pub fn reset_layers(&mut self) {
        self.storage_mut().put(RESET, vec![], 0, b"firmware");
        self.load_layers();
        self.settle();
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

    pub fn tried(&self) -> Option<[u8; 9]> {
        self.running().tried
    }

    /// How loud it thinks that the computer is. It forgets that after 5 s.
    pub fn volume(&self, now: Instant) -> Option<Volume> {
        let (volume, said) = self.running().volume?;
        (now.saturating_duration_since(said) <= 2 * self.times.heartbeat).then_some(volume)
    }

    pub fn meeting(&self) -> Meeting {
        self.running().meeting
    }

    /// The number of the demo that runs, or 0.
    pub fn demo(&self) -> u8 {
        self.running().demo
    }

    /// One of its settings, by the firmware's name, as it goes by it now.
    pub fn uses(&self, name: &str) -> Vec<u8> {
        field(&mut self.running().uses.clone(), name).to_vec()
    }

    /// Changes a setting on its own screen, which counts at once.
    pub fn set(&mut self, name: &str, bytes: &[u8]) {
        field(&mut self.halves[self.cable].memory, name).copy_from_slice(bytes);
        field(&mut self.on.as_mut().expect("it has power").uses, name).copy_from_slice(bytes);
    }

    /// How long it's off USB as it starts again, if it's time for that.
    pub(crate) fn restarts(&self, now: Instant) -> Option<Duration> {
        let is_due = self.on.as_ref()?.restarts.is_some_and(|at| now >= at);
        is_due.then_some(self.times.restart)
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
        self.firmware.board.has_layer_files = self.has_layer_files();
        let shows_volume = self.firmware.version >= VOLUME;
        let has_volume_rest = self.firmware.version >= VOLUME_REST;
        self.firmware.board.shows_volume = shows_volume;
        self.firmware.board.has_volume_rest = has_volume_rest;
        let has_scroll_speed = self.firmware.version >= SCROLL_SPEED;
        self.firmware.board.has_scroll_speed = has_scroll_speed;
        self.firmware.board.has_motor_timing = self.firmware.version >= MOTOR_TIMING;
        let (_, setup, names) = factory_setup(&self.firmware);
        let board = &self.firmware.board;
        let look = Lookup::new(&setup, &names, board, Os::MacOs);
        let overlay = Overlay::new(&look);
        // the app layers' place is empty until the computer fills it
        let own = |name: &String| {
            setup.layer(name).map(|layer| layer_cells(Product::Keyboard, &look, layer).made).unwrap_or_default()
        };
        let template = || board.layers.iter().map(|known| own(&known.name)).collect();
        let whole = self.has_layer_files().then(|| {
            WholeLayers::new(Product::Keyboard, [shows_volume, has_volume_rest, has_scroll_speed], template())
        });
        self.on = Some(Running {
            since: now,
            unmet: self.meets_after,
            is_mounted: false,
            files: Desk::default(),
            answered: None,
            overlay,
            whole,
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
            tried: None,
            meeting: Meeting::default(),
            volume: None,
            copy: OtherHalf { state: Copy::Unknown, due: None, until: None, has: None },
            uses: self.halves[self.cable].memory,
            demo: 0,
            restarts: None,
            starts_bootloader: None,
            printed: VecDeque::new(),
            motion: 0,
        });
        self.self_test(0, None);
    }

    /// Prints a line.
    pub fn print(&mut self, line: &str) {
        let printed = &mut self.on.as_mut().expect("it has power").printed;
        printed.extend(line.bytes().chain(*b"\n"));
    }

    /// The next report with text in it.
    pub(crate) fn printed(&mut self) -> Option<Vec<u8>> {
        let printed = &mut self.on.as_mut()?.printed;
        let mut report: Vec<u8> = printed.drain(..printed.len().min(32)).collect();
        let is_empty = report.is_empty();
        report.resize(32, 0);
        (!is_empty).then_some(report)
    }

    /// Both halves test themselves, as when they start and from their screen: which time it is, and how the haptic chip of the
    /// half without the cable fails.
    pub fn self_test(&mut self, run: u8, fails: Option<&str>) {
        let halves = ["left", "right"];
        let (this, other) = (halves[self.cable], halves[1 - self.cable]);
        self.print(&format!(
            "selftest: {this} (usb), run {run}: BALL ok, HAPTIC ok, LINK ok, KEYS ok, FLASH ok: all ok"
        ));
        let (haptic, all) = fails.map_or(("ok".into(), "all ok"), |why| (format!("FAIL {why}"), "1 FAILED"));
        self.print(&format!(
            "selftest: {other}, run {run}: BALL ok, HAPTIC {haptic}, LINK ok, KEYS ok, FLASH ok: {all}"
        ));
        if self.firmware.version >= [6, 2, 0] {
            let of_haptic = match fails {
                Some(_) => "no answer, i2c timed out: FAULT",
                None => "status 0xE0, id 7 (7 is right), over-current no, too hot no, last calibration ok",
            };
            self.print(&format!("chip: {other} haptic: {of_haptic}"));
        }
    }

    fn print_layers(&mut self) {
        let state: u32 = self.layers().iter().map(|layer| 1 << layer).sum();
        self.print(&format!("Layer changed to: {state}"));
        let top = self.layers().last().copied().unwrap_or_default();
        self.print(&format!("Raw-hid: Send WLED layer data: 240 34 5 {top} rgb 0 0 0"));
    }

    pub fn power_off(&mut self) {
        self.on = None;
    }

    /// Holds a key down, or lets it go: new layers wait for that.
    /// Presses a key or lets go of it, and gives what the keyboard says then.
    pub fn hold_a_key(&mut self, is_down: bool) -> Vec<Packet> {
        let running = self.on.as_mut().expect("it has power");
        running.is_key_down = is_down;
        if is_down && mem::take(&mut running.demo) > 0 { vec![self.layer_state()] } else { vec![] }
    }

    /// Turns a layer on or off, as a layer key does, and gives what the keyboard says then.
    pub fn set_layer(&mut self, layer: u8, is_on: bool) -> Vec<Packet> {
        let running = self.on.as_mut().expect("it has power");
        if if is_on { running.layers.insert(layer) } else { running.layers.remove(&layer) } {
            self.print_layers();
            return vec![self.layer_state(), self.layer_look()];
        }
        vec![]
    }

    /// Goes to sleep in this way, or wakes, and gives what it says then.
    pub fn sleep(&mut self, sleep: Option<Sleep>) -> Vec<Packet> {
        let running = self.on.as_mut().expect("it has power");
        (running.asleep, running.demo) = (sleep, 0);
        match sleep {
            Some(sleep) => vec![Signal::Asleep(sleep).packet(), self.layer_state()],
            None => vec![Signal::Awake { is_demo: false }.packet(), self.layer_look(), self.layer_state()],
        }
    }

    fn layer_state(&self) -> Packet {
        let trackball = self.firmware.board.layer(model::TRACKBALL_LAYER);
        let on = self.running().layers.iter().filter(|layer| Some(**layer) != trackball);
        let state = on.fold(0u32, |state, layer| state | 1 << layer);
        let flags = 1 | u8::from(self.running().demo > 0) << 1;
        let mut rest = [&state.to_be_bytes()[..], &[0, flags, 0, 0, 0, 0]].concat();
        if let Some(sleep) = self.running().asleep {
            rest[5] |= 4;
            rest.extend(sleep.bytes());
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
        if let Some(whole) = &mut self.on.as_mut().expect("it has power").whole {
            return whole.load(storage, &self.firmware.board);
        }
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
        if !self.has_layer_files() {
            self.seed();
        }
        self.load_layers();
    }

    /// What it says as a trackball or a mouse button moves, at this time by its own clock: nothing, unless it's set to
    /// and a computer is there.
    pub fn moves(&mut self, now: Instant, time: u32, what: Moved) -> Vec<Packet> {
        let is_on = self.firmware.version >= MOTION && self.uses("motion_record") == [2] && self.has_host(now).0;
        let running = self.on.as_mut().expect("it has power");
        if !is_on {
            return vec![];
        }
        let number = running.motion;
        running.motion = number.wrapping_add(1);
        vec![Signal::Motion(Motion { number, time, what }).packet()]
    }

    /// What it does by itself as time goes on, and says.
    pub fn tick(&mut self, now: Instant) -> Vec<Packet> {
        let Some(running) = &mut self.on else { return vec![] };
        let may_mount = !self.has_no_storage && (!self.mounts_after_other || self.other_writes > 0);
        if !running.is_mounted && may_mount && now - running.since >= self.times.mount {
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
            running.printed.extend(format!("matrix scan frequency: {scans}\n").bytes());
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
        if let Some(whole) = &mut running.whole {
            if whole.settle(&self.firmware.board) {
                let place = self.firmware.board.app_place().expect("it has a place for app layers");
                match whole.cells(place).is_empty() {
                    true => _ = running.layers.remove(&place),
                    false => _ = running.layers.insert(place),
                }
                self.print_layers();
            }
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
            self.print_layers();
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
            0x17 if packet[3] == 2 && self.firmware.version >= MOTOR_VALUES => {
                running.played = Some((packet[4], packet[5]));
                running.tried = Some(packet[6..15].try_into().expect("it's 9 bytes"));
            }
            0x19 if self.firmware.version >= VOLUME => running.volume = read_volume(packet).map(|volume| (volume, now)),
            0x16 => {
                let wakes = self.firmware.version >= DEMO_WAVE;
                let mut said = vec![];
                if running.asleep.is_some() && packet[3] > 0 {
                    if !wakes {
                        // it ends at once
                        return vec![self.layer_state()];
                    }
                    said = self.sleep(None);
                }
                self.on.as_mut().expect("it has power").demo = if wakes { packet[3] } else { packet[3].min(1) };
                said.push(self.layer_state());
                return said;
            }
            0x09 => running.clock = Some(*packet),
            0x0E => {
                let [mic, camera] = [packet[4], packet[5]].map(OnOff::read);
                running.meeting = Meeting { app: packet[6], mic, camera };
            }
            _ if kind(Kind::Ident) && packet[3] == 1 && is_from_host(packet) => {
                // its features' versions, as 5.48 has them
                const FEATURES: [u8; 20] = [8, 1, 2, 13, 2, 1, 3, 1, 1, 1, 1, 1, 1, 1, 0, 3, 1, 1, 1, 1];
                let mut features = FEATURES;
                if running.whole.is_some() {
                    let layers = match self.firmware.version {
                        version if version >= SCROLL_SPEED => 18,
                        version if version >= VOLUME_REST => 17,
                        version if version >= VOLUME => 16,
                        _ => 14,
                    };
                    (features[0], features[1], features[3]) = (0, 2, layers);
                }
                features[16] += u8::from(self.firmware.version >= MOTION);
                if self.firmware.version >= MOTOR_TIMING {
                    features[18] = 3;
                }
                features[7] += u8::from(self.sends_itself);
                features[17] += u8::from(self.firmware.version >= DEMO_WAVE);
                put(6, &[1]);
                put(7, &self.firmware.version);
                put(10, &[1 | u8::from(self.cable == 0) << 1, FEATURES.len() as u8]);
                put(12, &features);
                return vec![reply];
            }
            _ if kind(Kind::Firmware) && packet[3] == 0x0B => {
                let has_met = running.has_met();
                put(6, &[u8::from(has_met) | u8::from(self.cable == 0) << 1]);
                put(7, &self.halves[self.cable].chip);
                if has_met {
                    put(19, &self.halves[1 - self.cable].chip);
                }
                return vec![reply];
            }
            _ if kind(Kind::Firmware) => return self.firmware_packet(packet, reply, now),
            _ if kind(Kind::Layers) && running.whole.is_some() => return self.whole_layers_packet(packet, reply),
            _ if kind(Kind::Profile) && running.whole.is_none() => return self.app_layer_packet(packet),
            _ if kind(Kind::Layers) => {
                let board = &self.firmware.board;
                match packet[3] {
                    1 => {
                        put(6, &[1]);
                        put(7, &running.overlay.info(board));
                    }
                    2 => put(6, &layer_name(board, packet[6])),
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
            // it knows these, and there's nothing to see of them here
            0x02 | 0x03 | 0x17 => {}
            kind => {
                self.print(&format!("Raw-hid: received unexpected type: {kind:02x} "));
                let first: Vec<_> = packet[..5].iter().map(|byte| format!("0x{byte:02x}")).collect();
                self.print(&format!("Raw-hid: {} ", first.join(" ")));
            }
        }
        vec![]
    }

    /// As its `layers_run.c`.
    fn whole_layers_packet(&mut self, packet: &Packet, mut reply: Packet) -> Vec<Packet> {
        let running = self.on.as_mut().expect("it has power");
        let whole = running.whole.as_mut().expect("it has them");
        let board = &self.firmware.board;
        if packet[3] == 6 {
            return vec![crate::keycode(Product::Keyboard, packet, &board.keycodes)];
        }
        let Some(answer) = whole.answer(packet, board) else { return vec![] };
        reply[6..6 + answer.len()].copy_from_slice(&answer);
        self.settle();
        if packet[3] == 10 && reply[6] == 1 {
            let whole = self.running().whole.as_ref().expect("it has them");
            reply[6] = u8::from(whole.is_waiting(packet[6]));
        }
        vec![reply]
    }

    /// As its `firmware.c`.
    fn firmware_packet(&mut self, packet: &Packet, mut reply: Packet, now: Instant) -> Vec<Packet> {
        const OK: u8 = 0;
        const BAD_RANGE: u8 = 1;
        const BAD_KEY: u8 = 2;
        let mut put = |at: usize, bytes: &[u8]| reply[at..at + bytes.len()].copy_from_slice(bytes);
        let other_crc = self.other_crc();
        let Half { memory, format, .. } = &mut self.halves[self.cable];
        let format = *format;
        let (at, size) = (u16::from_be_bytes([packet[6], packet[7]]) as usize, packet[8] as usize);
        match packet[3] {
            1 => {
                let is_other = packet[6] != 0;
                let has_met = !is_other || self.on.as_mut().is_some_and(Running::has_met);
                let version = if is_other { self.other_version } else { Some(self.firmware.version) };
                let version = version.filter(|_| has_met);
                let is_left = (self.cable == 0) != (is_other && !self.has_wrong_side);
                let (master, left) = (if is_other { 0 } else { 4 }, if is_left { 8 } else { 0 });
                put(6, &[u8::from(is_other), master | left]);
                if let Some(version) = version {
                    let crc = if is_other { other_crc } else { self.firmware.crc };
                    put(7, &[1 | 2 | master | left]);
                    put(8, &version);
                    put(11, &301_234u32.to_be_bytes());
                    put(15, &crc.to_be_bytes());
                    put(19, &1u32.to_be_bytes());
                    put(23, b"1a2b3c");
                }
                if !is_other {
                    put(29, &(MEMORY as u16).to_be_bytes());
                    put(31, &[fields(self.firmware.version, format).len() as u8]);
                }
            }
            2 => {
                put(6, &[packet[6], fields(self.firmware.version, format).len() as u8]);
                if let Some(Field { name, at, size, block, format }) =
                    fields(self.firmware.version, format).get(packet[6] as usize)
                {
                    put(8, &at.to_be_bytes());
                    put(10, &[*size, *block]);
                    put(12, &format.to_be_bytes());
                    put(16, name.as_bytes());
                }
            }
            3 => {
                put(6, &packet[6..9]);
                match memory.get(at..at + size).filter(|_| size <= 22) {
                    Some(bytes) => put(9, &[&[OK], bytes].concat()),
                    None => put(9, &[BAD_RANGE]),
                }
            }
            4 => {
                put(6, &packet[6..9]);
                let place = memory.get_mut(at..at + size).filter(|_| size <= 16);
                put(
                    9,
                    &[match place {
                        _ if packet[9..13] != *b"SETW" => BAD_KEY,
                        Some(place) => {
                            place.copy_from_slice(&packet[13..13 + size]);
                            OK
                        }
                        None => BAD_RANGE,
                    }],
                );
            }
            5 if packet[6..10] == *b"RBOT" => {
                self.on.as_mut().expect("it has power").restarts = Some(now + self.times.before_restart);
            }
            5 => put(6, &[BAD_KEY]),
            6 if self.may_flash => match packet[6..10] == *b"FLSH" {
                true => {
                    let at = now + self.times.before_restart;
                    self.on.as_mut().expect("it has power").starts_bootloader = Some(at);
                }
                false => put(6, &[BAD_KEY]),
            },
            8 => return self.write_other(packet),
            9 => {
                self.has_stripes = packet[6] == 1;
                return vec![];
            }
            // a test that gets here would have wiped a real one, or put it in its bootloader
            0x06 | 0x0A => panic!("nothing may ask for that"),
            _ => return vec![],
        }
        vec![reply]
    }

    /// As its `rom_link.c`. The image's first three bytes are its version here.
    fn write_other(&mut self, packet: &Packet) -> Vec<Packet> {
        if packet[6..11] == *b"FLOT\x01" && self.sends_itself {
            return self.send_itself(packet);
        }
        let file = self.storage().get("fw-other.bin").map(|file| file.bytes.clone()).unwrap_or_default();
        let of = file.len().saturating_sub(16) as u32;
        let say = |status: u8, step: u8, done: u32| {
            let mut rest = [&packet[4..6], &[status, step], &done.to_be_bytes(), &of.to_be_bytes()].concat();
            rest.resize(28, 0);
            from_board(Product::Keyboard, packet[2], packet[3], &rest)
        };
        if packet[6..10] != *b"FLOT" {
            return vec![say(2, 0, 0)];
        }
        self.other_writes += 1;
        let is_whole = file.get(..8) == Some(&[b'A', b'R', b'F', b'W', 8, 1, 0, 0])
            && file[8..12] == of.to_be_bytes()
            && file[12..16] == crc32(&file[16..]).to_be_bytes();
        let fails = if is_whole { self.other_fails.pop() } else { Some((13, 1)) };
        // before the last one it only says what the other half sent
        let steps = [(1, 0), (2, of), (3, 0), (10, 0), (4, 0), (5, 0), (6, of / 2), (6, of), (7, of), (8, of)];
        let last = fails.map_or(9, |(_, step)| step);
        let under = steps.into_iter().filter(|(step, _)| *step < last || *step == 10 && last > 3);
        let mut out: Vec<_> = under.map(|(step, done)| say(0xFF, step, done)).collect();
        out.push(say(fails.map_or(0, |(status, _)| status), last, of));
        match fails {
            None => {
                self.other_version = Some([file[16], file[17], file[18]]);
                self.other_crc = Some(crc32(&file[16..]));
            }
            Some((_, step)) if step >= 3 => self.other_version = None,
            Some(_) => {}
        }
        out
    }

    /// The same with what it runs itself, and with what it says for the log.
    fn send_itself(&mut self, packet: &Packet) -> Vec<Packet> {
        // about what 6.9 is
        let of = 271_000u32;
        let say = |status: u8, step: u8, rest: &[u8]| {
            let mut rest = [&packet[4..6], &[status, step], rest].concat();
            rest.resize(28, 0);
            from_board(Product::Keyboard, packet[2], packet[3], &rest)
        };
        let far = |done: u32| [done.to_be_bytes(), of.to_be_bytes()].concat();
        self.other_writes += 1;
        self.slow_ways.push(packet[11] == 1);
        let is_this = packet[12..16] == self.firmware.crc.to_be_bytes();
        let fails = if is_this { self.other_fails.pop() } else { Some((14, 1)) };
        let last = fails.map_or(9, |(_, step)| step);
        let mut out = vec![];
        for (step, done) in [(1, 0), (3, 0), (4, 0), (5, 0), (6, of / 2), (6, of), (8, of)] {
            if step < last {
                out.push(say(0xFF, step, &far(done)));
            }
            if step == 3 && last > 3 {
                out.push(say(0xFF, 10, &[1, 0x79, 0, 20, 2, 72, 0, 3]));
            }
        }
        let result = u8::from(fails.is_some());
        out.push(say(0xFF, 12, &[u8::from(packet[11] == 0), result, 7, 0, 0, 0, 0, 0, 3, 0x27, 0x10]));
        out.push(say(0xFF, 13, &[2, 188, 1, 144, 0, 110, 10, 0, 16, 104]));
        out.push(say(fails.map_or(0, |(status, _)| status), last, &far(of)));
        match fails {
            None => (self.other_version, self.other_crc) = (Some(self.firmware.version), Some(self.firmware.crc)),
            Some((_, step)) if step >= 5 => self.other_version = None,
            Some(_) => {}
        }
        out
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
        if self.has_no_storage || now - running.since < self.times.files {
            reply[5] = NO_STORAGE;
            return reply;
        }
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
            let is_older = running.whole.is_none();
            let counts = match &running.whole {
                Some(whole) => {
                    [SETUP, RESET].contains(&&*name)
                        || whole.is_damaged() && (name.starts_with("l-") || name == KEYCODES)
                }
                None => matches!(name.as_str(), "layers.json" | "layers.bin"),
            };
            if is_older && name == "layers.json" && storage.get(&name).is_none() {
                self.seed();
            }
            if counts {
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
            files: Duration::from_millis(3500),
            mount: s(4),
            quiet: s(2),
            copy: s(16),
            heartbeat: Duration::from_millis(2500),
            layer_state: s(2),
            second: s(1),
            follow: s(5),
            before_restart: Duration::from_millis(50),
            restart: s(1),
        }
    }

    /// The same, this many times as fast.
    pub fn faster(by: u32) -> Times {
        let Times { files, mount, quiet, copy, heartbeat, layer_state, second, follow, before_restart, restart } =
            Times::real();
        Times {
            files: files / by,
            mount: mount / by,
            quiet: quiet / by,
            copy: copy / by,
            heartbeat: heartbeat / by,
            layer_state: layer_state / by,
            second: second / by,
            follow: follow / by,
            before_restart: before_restart / by,
            restart: restart / by,
        }
    }
}
