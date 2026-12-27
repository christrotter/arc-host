//! What the boards' threads share: which boards are there, how each is doing, what's in front on the computer, and so
//! what every board should show. There's one lock for all of it, held only for a moment, and one thing to wait on.

use std::collections::BTreeMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;

use model::{Front, Os, Pedals};
use wire::console::Printed;
use wire::firmware::{Build, Field, Halves};
use wire::ident::{Feature, Ident, Product};
use wire::other_half::{SENDS_ITSELF, Step};
use wire::signals::{Meeting, Signal, Time, Volume};

use crate::Timing;
use crate::drives::Drives;
use crate::install::Installing;
use crate::keyboard::Job;
use crate::line::Line;
use crate::loaded::{AppLayer, Loaded};
use crate::store::Store;
use crate::usb::Found;

/// What the engine needs from the program that it's in.
pub trait Host: Send + Sync {
    fn time(&self) -> Time;
    fn os(&self) -> Os;
    /// The computer's name in eight letters, which goes on the files that it writes.
    fn name(&self) -> String;
    /// Something happened. The boards' threads call this, so it can't take long or call the engine.
    fn hear(&self, event: Event);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// what's plugged in, or how one of them is doing, isn't what it was
    Boards,
    /// a keyboard has another setup now, or its first one is here
    Setup { board: String },
    /// how far the files are that go to or come from a keyboard, in bytes
    Moved { board: String, done: usize, of: usize },
    /// a keyboard writes its other half's firmware, and how far it is, in bytes. `step` is `None` while the firmware still
    /// goes to the keyboard
    WritingOther { board: String, step: Option<Step>, done: usize, of: usize },
    /// an install has got to its next step
    Installing(Installing),
    /// a board says that it has another app layer now, and how many ms after something else came to be in front. `None` if
    /// it's for another reason
    Pushed { board: String, layer: Option<String>, ms: Option<f32> },
    /// a keyboard has a save, how many ms after it was asked for. The edit itself showed long before that, unless it was
    /// too big for that
    Saved { board: String, shown: Option<f32>, ms: f32 },
    /// a keyboard said something by itself
    Said { board: String, is_active: bool, signal: Signal },
    /// a keyboard printed a line
    Printed { board: String, printed: Printed, text: String },
    /// for the log: what about, and what
    Log { level: Level, tags: Tags, board: Option<String>, text: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// something that was asked for, or that the program had to do, failed
    Error,
    /// it isn't as it should be, but goes on, or may come right by itself
    Warning,
    Info,
    /// only for finding a fault
    Debug,
}

/// What a line in the log is about, to find it by. The app lists those that a log has, so a new one is only added here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Layers,
    Saving,
    Boards,
    Pedals,
    Haptic,
    Trackball,
    /// the chip with a board's files
    Storage,
    Wled,
    Meetings,
    Firmware,
    Build,
    Service,
    App,
}

/// Each line has at least one.
pub type Tags = &'static [Tag];

/// How a board is doing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Starting,
    /// its files are being read
    Loading,
    Ready,
    /// it goes by its new settings then
    Restarting,
    /// it writes its other half's firmware, and does nothing else. Its cable has to stay in
    WritingOther,
    /// it's in its bootloader, to get its firmware
    Flashing,
    /// something's wrong, which is tried again by itself
    Trouble(String),
}

/// A board that's plugged in, for the app.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub product: Product,
    /// what it's known by: a keyboard's left half's serial. `None` until that's known
    pub id: Option<String>,
    /// of the half that's plugged in
    pub serial: String,
    /// what it says that it is and can do
    pub ident: Option<Ident>,
    pub halves: Option<Halves>,
    /// the firmware on the half that's plugged in, and on the other one
    pub builds: [Option<Build>; 2],
    /// for a keyboard, whether it's the one in use
    pub is_active: bool,
    pub stage: Stage,
    /// the app layer that it has
    pub app_layer: Option<String>,
    /// how much of its storage is used, of how much, in KB
    pub storage: Option<(u16, u16)>,
    /// something that the user should know, though it works
    pub warning: Option<String>,
}

/// Which boards may be opened. With nothing set, all of them.
#[derive(Clone, Debug, Default)]
pub struct Limits {
    /// why none may be, if they're left to another program. [`crate::Engine::stay_away`] changes it
    pub away: Option<String>,
    /// the only ones that may be, by the serials that they have on USB
    pub only: Option<Vec<String>>,
}

/// A board and its threads.
pub struct Seat {
    pub key: u64,
    pub found: Found,
    pub line: Arc<Line>,
    /// for the thread that keeps its files. `None` once it has to stop
    pub jobs: Option<Sender<Job>>,
    pub ident: Option<Ident>,
    pub halves: Option<Halves>,
    pub builds: [Option<Build>; 2],
    pub stage: Stage,
    pub loaded: Option<Arc<Loaded>>,
    pub pedals: Option<Arc<Pedals>>,
    /// what it was last given and said that it has
    pub has: Option<Arc<AppLayer>>,
    pub storage: Option<(u16, u16)>,
    pub warning: Option<String>,
    /// it's back from its flash and does what's left of the install, before its files are read
    pub is_for_install: bool,
    /// what the other half had before a build that didn't get there, and that build's crc. It can't say so itself then,
    /// and the same one can be tried again while the cable stays in
    pub unfinished: Option<(u32, Build)>,
}

#[derive(Default)]
pub struct Desk {
    pub seats: Vec<Seat>,
    /// the setup that each keyboard had last, by its id, plugged in or not
    pub setups: BTreeMap<String, Arc<Loaded>>,
    /// the id of the keyboard in use
    pub active: Option<String>,
    pub front: Front,
    /// the setup of the keyboard in use. Without a keyboard it's still the last one's, for the pedals
    pub in_use: Option<Arc<Loaded>>,
    /// what the boards should have by that. `None` until there's a setup
    pub app_layer: Option<Arc<AppLayer>>,
    /// what it was made from
    made_from: Option<(Arc<Loaded>, Front, Option<Pedals>)>,
    /// when something else came to be in front, until it's known which app layer that gives. Then for that app layer
    pub fronted: Option<Instant>,
    pub since: Option<Instant>,
    pub meeting: Meeting,
    /// the computer's, if it's known
    pub volume: Option<Volume>,
    pub is_closing: bool,
    /// boards that are plugged in are being opened, one after another
    pub is_opening: bool,
    /// a pedal's kind of chip is in its bootloader
    pub has_pedal: bool,
    /// where each firmware that was seen has its settings, by the firmware's crc. The half without the cable can't be asked
    pub settings_lists: BTreeMap<u32, Vec<Field>>,
    pub limits: Limits,
    /// the board that's getting its firmware. There's only one at a time
    pub installing: Option<Installing>,
    /// the half that the install waits for, by its USB serial, so that it doesn't start with its files
    pub awaited: Option<String>,
    /// keyboards whose other half never answered the fast loader. They get the next one the slow way
    pub slow_links: Vec<String>,
    /// the boards that are starting again, as they were, and how long each is waited for
    pub restarting: Vec<(Status, Instant)>,
    /// as the app was last told
    told: Vec<Status>,
    /// the parts of the program outside the engine, and when each last showed a sign of life
    pub signs: BTreeMap<&'static str, Instant>,
}

pub struct Shared {
    pub timing: Timing,
    pub host: Arc<dyn Host>,
    pub store: Store,
    pub drives: Arc<dyn Drives>,
    desk: Mutex<Desk>,
    changed: Condvar,
}

impl Seat {
    pub fn is_keyboard(&self) -> bool {
        self.found.product == Product::Keyboard
    }

    /// What the board is known by. The right half alone doesn't know its left one, so until they've met it's its own.
    pub fn id(&self) -> Option<&str> {
        match self.is_keyboard() {
            true => self.halves.as_ref().map(|halves| halves.board().unwrap_or(&halves.this)),
            false => Some(&self.found.serial),
        }
    }

    /// What it's called when something's said about it: its USB serial until its id is known.
    pub fn name(&self) -> &str {
        self.id().unwrap_or(&self.found.serial)
    }

    /// It takes what an install has for it.
    pub fn takes_install(&self) -> bool {
        self.stage == Stage::Ready || self.is_for_install && self.stage == Stage::Loading
    }

    /// Its firmware puts what it runs itself on the other half, so it needs no file for that.
    pub fn sends_itself(&self) -> bool {
        self.ident.as_ref().is_some_and(|ident| ident.feature(Feature::FlashOther) >= SENDS_ITSELF)
    }

    pub fn is_too_old(&self) -> bool {
        self.ident.as_ref().is_some_and(Ident::is_too_old)
    }
}

impl Desk {
    pub fn seat(&mut self, key: u64) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|seat| seat.key == key)
    }

    pub fn keyboards(&self) -> impl Iterator<Item = &Seat> {
        self.seats.iter().filter(|seat| seat.is_keyboard())
    }

    pub fn active(&self) -> Option<&Seat> {
        self.keyboards().find(|seat| seat.id().is_some() && seat.id() == self.active.as_deref())
    }

    pub fn is_active(&self, key: u64) -> bool {
        self.active().is_some_and(|seat| seat.key == key)
    }

    /// The keyboard with this id.
    pub fn keyboard(&self, id: &str) -> Option<&Seat> {
        self.keyboards().find(|seat| seat.id() == Some(id))
    }

    pub fn may_open(&self, board: &Found) -> bool {
        let Limits { away, only } = &self.limits;
        away.is_none() && only.as_ref().is_none_or(|only| only.contains(&board.serial))
    }

    /// The keyboard that's in use: the one the user picked, then the one that already is, then the only one, then the
    /// one that was last. With none of those the user has to pick.
    /// While the boards are let go, no other one takes over.
    fn choose(&self, picked: Option<&str>, last: Option<&str>) -> Option<String> {
        // it can be away for as long as the user takes to move the cable
        let is_installing = |id: &str| self.installing.as_ref().is_some_and(|installing| installing.board == id);
        let is_restarting =
            |id: &str| is_installing(id) || self.restarting.iter().any(|(status, _)| status.id.as_deref() == Some(id));
        let is_there = |id: &&str| self.keyboards().any(|seat| seat.id() == Some(*id)) || is_restarting(id);
        let only = match self.keyboards().collect::<Vec<_>>()[..] {
            // there may be another one that isn't open yet
            [seat] if !self.is_opening => seat.id(),
            _ => None,
        };
        let in_use = self.active.as_deref().filter(is_there);
        // the boards go one after another now, so the last one there isn't the only one that the user has plugged in
        if self.is_closing || self.limits.away.is_some() {
            return in_use.map(String::from);
        }
        let chosen = picked.filter(is_there).or(in_use).or(only).or(last.filter(is_there));
        chosen.map(String::from)
    }

    /// The pedals that are plugged in.
    fn pedals(&self) -> Option<Pedals> {
        self.seats.iter().find_map(|seat| seat.pedals.as_deref().cloned())
    }

    fn status(&self, seat: &Seat) -> Status {
        Status {
            product: seat.found.product,
            id: seat.id().map(String::from),
            serial: seat.found.serial.clone(),
            ident: seat.ident.clone(),
            halves: seat.halves.clone(),
            builds: seat.builds.clone(),
            is_active: self.is_active(seat.key),
            stage: seat.stage.clone(),
            app_layer: seat.has.as_ref().and_then(|has| has.name.clone()),
            storage: seat.storage,
            warning: seat.warning.clone(),
        }
    }

    /// One that's starting again is what it was until it's back.
    fn statuses(&self) -> Vec<Status> {
        let is_restarting = |seat: &&Seat| self.restarting.iter().any(|(status, _)| status.serial == seat.found.serial);
        let others = self.seats.iter().filter(|seat| !is_restarting(seat)).map(|seat| self.status(seat));
        others.chain(self.restarting.iter().map(|(status, _)| status.clone())).collect()
    }

    /// The board is about to start again. This is its stage until it's back.
    pub fn restarts(&mut self, key: u64, until: Instant, stage: Stage) {
        let Some(seat) = self.seat(key) else { return };
        // it's ready again only once it's back
        seat.stage = stage;
        let seat = self.seats.iter().find(|seat| seat.key == key).expect("it was there just now");
        self.restarting.push((self.status(seat), until));
    }

    /// As the app was last told.
    pub fn told(&self) -> &[Status] {
        &self.told
    }
}

impl Shared {
    pub fn new(timing: Timing, host: Arc<dyn Host>, store: Store, drives: Arc<dyn Drives>, desk: Desk) -> Shared {
        Shared { timing, host, store, drives, desk: Mutex::new(desk), changed: Condvar::new() }
    }

    pub fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().expect("a thread of the engine failed")
    }

    /// Waits until something has changed, or this moment.
    pub fn wait<'a>(&self, desk: MutexGuard<'a, Desk>, until: Instant) -> MutexGuard<'a, Desk> {
        let wait = until.saturating_duration_since(Instant::now());
        self.changed.wait_timeout(desk, wait).expect("a thread of the engine failed").0
    }

    /// Changes something, and works out what follows from it. Everyone who waits looks again.
    pub fn change<T>(&self, change: impl FnOnce(&mut Desk) -> T) -> T {
        let mut desk = self.desk();
        let out = change(&mut desk);
        self.settle(&mut desk);
        out
    }

    fn settle(&self, desk: &mut Desk) {
        let remembered = self.store.remembered();
        let is_back = |seat: &Seat| seat.is_for_install || matches!(seat.stage, Stage::Ready | Stage::Trouble(_));
        let back: Vec<_> =
            desk.seats.iter().filter(|seat| is_back(seat)).map(|seat| seat.found.serial.clone()).collect();
        desk.restarting.retain(|(status, until)| Instant::now() < *until && !back.contains(&status.serial));
        let active = desk.choose(remembered.picked.as_deref(), remembered.last.as_deref());
        if active != desk.active {
            // what the boards are given now isn't due to an app switch
            (desk.active, desk.since) = (active, None);
            let text = if desk.active.is_some() { "this keyboard is in use now" } else { "no keyboard is in use now" };
            self.log(desk.active.as_deref(), Level::Info, &[Tag::Boards], text);
        }
        if desk.active.is_some() && desk.active != remembered.last {
            self.keep(self.store.remember(|remembered| remembered.last = desk.active.clone()));
        }
        let loaded = desk.active().and_then(|seat| seat.loaded.clone());
        desk.in_use = loaded.or(desk.in_use.take());
        if let Some(loaded) = desk.in_use.clone() {
            let pedals = desk.pedals().or(remembered.pedals);
            let is_same = desk
                .made_from
                .as_ref()
                .is_some_and(|(from, front, had)| Arc::ptr_eq(from, &loaded) && (front, had) == (&desk.front, &pedals));
            if !is_same {
                let fronted = desk.fronted.take();
                let app_layer = loaded.app_layer(&desk.front, pedals.as_ref());
                if desk.app_layer.as_deref() != Some(&app_layer) {
                    (desk.app_layer, desk.since) = (Some(Arc::new(app_layer)), fronted);
                }
                desk.made_from = Some((loaded, desk.front.clone(), pedals));
            }
        }
        let statuses = desk.statuses();
        if statuses != desk.told {
            desk.told = statuses;
            self.host.hear(Event::Boards);
        }
        self.changed.notify_all();
    }

    /// The pedals that are plugged in, or that last were.
    pub fn pedals(&self) -> Option<Pedals> {
        self.desk().pedals().or(self.store.remembered().pedals)
    }

    pub fn log(&self, board: Option<&str>, level: Level, tags: Tags, text: impl Into<String>) {
        self.host.hear(Event::Log { level, tags, board: board.map(String::from), text: text.into() });
    }

    /// Something that couldn't be written on this computer. The boards don't need it.
    pub fn keep(&self, written: std::io::Result<()>) {
        if let Err(why) = written {
            self.log(None, Level::Error, &[Tag::Service], format!("couldn't write to the app's folder: {why}"));
        }
    }
}
