//! Looks for boards every second, runs each one's threads, and does what the app asks.
//!
//! A board has three threads: one reads what it says, one tells it what it needs to know all the time
//! ([`crate::talker`]), and one keeps its files or its keys right ([`crate::keyboard`], [`crate::pedals`]). They end
//! when the board goes away, and the engine waits for them to end before it stops. A keyboard has a fourth, for the text
//! that it prints. Nothing else needs that one, so the keyboard works the same without it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use flash::{Record, Remark};
use model::{Front, HapticEffect, HapticMotor, Pedals};
use wire::console::{Lines, Printed};
use wire::files::{Change, apply};
use wire::firmware::is_flashing_other;
use wire::ident::{Feature, Ident, Product};
use wire::packet::Packet;
use wire::signals::{self, Demo, Half, Meeting, Signal, Volume, haptic, haptic_as, passes_to};

use crate::Timing;
use crate::desk::{Desk, Event, Host, Level, Limits, Seat, Shared, Stage, Status, Tag};
use crate::install::{Firmware, Installing, Order, Stopped};
use crate::keyboard::{self, Job, NotSaved, Save, Saved};
use crate::line::Line;
use crate::loaded::Loaded;
use crate::other_half::NotWritten;
use crate::pedals;
use crate::store::{Backup, Store};
use crate::talker::Talker;
use crate::usb::{Console, Found, Gone, Link, NoConsole, Usb};

/// How long a thread that reads waits before it looks whether it should end.
const READ: Duration = Duration::from_millis(500);

const NOT_THERE: &str = "it isn't plugged in";
const UNPLUGGED: &str = "it was unplugged";

/// What a board's thread does until the board goes away.
type Work = Box<dyn FnOnce(&Shared, Arc<Line>) + Send>;

pub struct Engine {
    shared: Arc<Shared>,
    looker: Mutex<Option<JoinHandle<()>>>,
}

/// A board's threads.
struct Running {
    line: Arc<Line>,
    /// it ends last, as the others wait for answers
    reader: JoinHandle<()>,
    others: [JoinHandle<()>; 2],
    /// what it prints, for a keyboard
    text: Option<Text>,
}

/// The text that a keyboard prints.
struct Text {
    board: Found,
    /// when the last of it came, or when it was last seen that nobody else has it
    heard: Arc<Mutex<Instant>>,
    /// once it's open
    thread: Option<JoinHandle<()>>,
}

/// The thread that looks for boards.
struct Looker<U> {
    shared: Arc<Shared>,
    usb: U,
    running: BTreeMap<u64, Running>,
    next: u64,
    /// what went wrong already, and with which board
    failed: BTreeSet<(Option<String>, String)>,
    /// when it was last seen that another program has what the keyboards print, while one does
    console_taken: Option<Instant>,
}

/// What the thread that reads does with a packet that nobody asked for.
fn hear(shared: &Shared, key: u64, line: &Line, packet: &Packet) {
    if let Some(to) = passes_to(packet) {
        let desk = shared.desk();
        let lines: Vec<_> = match to {
            // only the keyboard in use
            Product::Pedals if !desk.is_active(key) => vec![],
            Product::Pedals => {
                desk.seats.iter().filter(|seat| !seat.is_keyboard()).map(|seat| seat.line.clone()).collect()
            }
            Product::Keyboard => desk.active().map(|seat| seat.line.clone()).into_iter().collect(),
        };
        drop(desk);
        lines.iter().for_each(|line| line.pass_on(packet));
    }
    if let Some(is_flashing) = is_flashing_other(packet) {
        line.is_flashing(is_flashing);
    }
    if let Some(signal) = Signal::read(packet) {
        let mut desk = shared.desk();
        let is_active = desk.is_active(key);
        let Some(seat) = desk.seat(key) else { return };
        let board = seat.name().to_string();
        drop(desk);
        shared.host.hear(Event::Said { board, is_active, signal });
    }
}

fn lock(moment: &Mutex<Instant>) -> MutexGuard<'_, Instant> {
    moment.lock().expect("nothing panics with it")
}

/// Reads what a keyboard prints until it goes away.
fn read_console(shared: &Shared, key: u64, line: &Line, console: &dyn Console, heard: &Mutex<Instant>) {
    let mut lines = Lines::default();
    while !line.is_closed() {
        let new = match console.read(READ.min(shared.timing.look)) {
            Ok(Some(piece)) => {
                *lock(heard) = Instant::now();
                lines.add(&piece)
            }
            Ok(None) => lines.rest().into_iter().collect(),
            Err(Gone) => return,
        };
        for text in new {
            let Some(printed) = Printed::read(&text) else { continue };
            let Some(board) = shared.desk().seat(key).map(|seat| seat.name().to_string()) else { return };
            shared.host.hear(Event::Printed { board, printed, text });
        }
    }
}

impl<U: Usb> Looker<U> {
    fn run(mut self) {
        loop {
            self.look();
            let until = Instant::now() + self.shared.timing.look;
            let mut desk = self.shared.desk();
            while !desk.is_closing && Instant::now() < until {
                desk = self.shared.wait(desk, until);
            }
            if desk.is_closing {
                break;
            }
        }
        for (_, Running { line, reader, others, text }) in self.running {
            others.into_iter().for_each(|thread| thread.join().expect("a board's thread failed"));
            line.close();
            for thread in text.and_then(|text| text.thread).into_iter().chain([reader]) {
                thread.join().expect("a board's thread failed");
            }
        }
    }

    fn look(&mut self) {
        let found = match self.usb.boards() {
            Ok(found) => found,
            // that doesn't mean that there are none
            Err(why) => return self.failed(None, format!("couldn't look for boards: {why}")),
        };
        if !self.shared.desk().restarting.is_empty() {
            // one that doesn't come back isn't waited for any longer
            self.shared.change(|_| {});
        }
        let has_pedal = self.shared.drives.has_pedal();
        if std::mem::replace(&mut self.shared.desk().has_pedal, has_pedal) != has_pedal {
            self.shared.host.hear(Event::Boards);
        }
        let mut there = BTreeSet::new();
        for seat in &self.shared.desk().seats {
            if found.contains(&seat.found) {
                there.insert(seat.found.serial.clone());
            } else {
                // the thread that reads takes it off the desk
                seat.line.close();
            }
        }
        let mut new: Vec<_> = found.into_iter().filter(|board| !there.contains(&board.serial)).collect();
        new.retain(|board| self.shared.desk().may_open(board));
        if !new.is_empty() {
            self.shared.change(|desk| desk.is_opening = true);
            for board in new {
                // it may have been left to another program meanwhile
                if self.shared.desk().may_open(&board) {
                    self.open(board);
                }
            }
            self.shared.change(|desk| desk.is_opening = false);
        }
        self.open_consoles();
        let has_ended = |running: &Running| {
            let console = running.text.iter().filter_map(|text| text.thread.as_ref());
            running.others.iter().chain([&running.reader]).chain(console).all(|thread| thread.is_finished())
        };
        for (_, ended) in self.running.extract_if(.., |_, running| has_ended(running)) {
            let console = ended.text.and_then(|text| text.thread);
            for thread in ended.others.into_iter().chain([ended.reader]).chain(console) {
                thread.join().expect("a board's thread failed");
            }
        }
    }

    fn open(&mut self, board: Found) {
        match self.usb.open(&board) {
            Ok(link) => {
                self.failed.retain(|(serial, _)| *serial != Some(board.serial.clone()));
                self.start(board, link);
            }
            Err(why) => self.failed(Some(board.serial), format!("couldn't open it: {why}")),
        }
    }

    /// A keyboard's text can come a moment after the rest of it, so it's looked for each time until it's there. While another
    /// program has it, nothing's tried but to see whether that has ended.
    fn open_consoles(&mut self) {
        let timing = &self.shared.timing;
        if self.console_taken.is_some_and(|looked| looked.elapsed() < timing.console_taken) {
            return;
        }
        let (mut is_taken, mut answers, mut failed) = (false, 0, Vec::new());
        for (key, running) in &mut self.running {
            let Some(text) = &mut running.text else { continue };
            let is_read = text.thread.as_ref().is_some_and(|thread| !thread.is_finished());
            let is_quiet = lock(&text.heard).elapsed() >= timing.console_quiet;
            if running.line.is_closed() || is_read && !is_quiet && self.console_taken.is_none() {
                continue;
            }
            match self.usb.console(&text.board) {
                Ok(console) => {
                    answers += 1;
                    *lock(&text.heard) = Instant::now();
                    let Some(console) = console.filter(|_| !is_read) else { continue };
                    if let Some(ended) = text.thread.take() {
                        ended.join().expect("a board's thread failed");
                    }
                    let (shared, line, heard, key) =
                        (self.shared.clone(), running.line.clone(), text.heard.clone(), *key);
                    let work = move || read_console(&shared, key, &line, &*console, &heard);
                    let new = thread::Builder::new().name(format!("console {key}")).spawn(work);
                    text.thread = Some(new.expect("the OS has room for a thread"));
                }
                Err(NoConsole::Taken) => is_taken = true,
                Err(NoConsole::Failed(why)) => failed.push((text.board.serial.clone(), why)),
            }
        }
        let was_taken = self.console_taken.is_some();
        if is_taken {
            self.console_taken = Some(Instant::now());
        } else if answers > 0 {
            // with no keyboard there, nobody knows
            self.console_taken = None;
        }
        let news = match (was_taken, self.console_taken.is_some()) {
            (false, true) => Some("someone started qmk console"),
            (true, false) => Some("qmk console closed, resuming logging"),
            _ => None,
        };
        if let Some(news) = news {
            self.shared.log(None, Level::Info, &[Tag::Boards], news);
        }
        for (serial, why) in failed {
            self.failed(Some(serial), format!("couldn't read what it prints, so that's not in the log: {why}"));
        }
    }

    /// It happens again each second, but it's logged once.
    fn failed(&mut self, board: Option<String>, why: String) {
        if self.failed.insert((board.clone(), why.clone())) {
            self.shared.log(board.as_deref(), Level::Warning, &[Tag::Boards], why);
        }
    }

    fn start(&mut self, found: Found, link: Arc<dyn Link>) {
        let key = self.next;
        self.next += 1;
        let line = Arc::new(Line::new(link));
        let (jobs, todo) = channel();
        let product = found.product;
        let seat = Seat {
            key,
            found: found.clone(),
            line: line.clone(),
            jobs: (product == Product::Keyboard).then_some(jobs),
            ident: None,
            halves: None,
            builds: [None, None],
            stage: Stage::default(),
            loaded: None,
            pedals: None,
            has: None,
            storage: None,
            warning: None,
            is_for_install: false,
            unfinished: None,
        };
        // it may not be opened any more by now
        let is_in = self.shared.change(|desk| {
            let may_open = desk.may_open(&found) && !desk.is_closing;
            desk.seats.extend(may_open.then_some(seat));
            may_open
        });
        if !is_in {
            return;
        }
        let run = |name: &str, work: Work| {
            let (shared, line) = (self.shared.clone(), line.clone());
            let thread = thread::Builder::new().name(format!("{name} {key}"));
            thread.spawn(move || work(&shared, line)).expect("the OS has room for a thread")
        };
        let reader = run(
            "read",
            Box::new(move |shared, line| {
                while let Ok(packet) = line.read(READ.min(shared.timing.look)) {
                    if let Some(packet) = packet {
                        hear(shared, key, &line, &packet);
                    }
                }
                line.close();
                shared.change(|desk| desk.seats.retain(|seat| seat.key != key));
            }),
        );
        let talker = run("talk", Box::new(move |shared, line| Talker::new(shared, key, line).run()));
        let keeper = run(
            "keep",
            Box::new(move |shared, line| match product {
                Product::Keyboard => keyboard::Keeper::new(shared, key, &line, todo).run(),
                Product::Pedals => pedals::Keeper { shared, key, line: &line }.run(),
            }),
        );
        let heard = Arc::new(Mutex::new(Instant::now()));
        let text = (product == Product::Keyboard).then_some(Text { board: found, heard, thread: None });
        self.running.insert(key, Running { line, reader, others: [talker, keeper], text });
    }
}

impl Engine {
    /// `folder` is the app's own, for what this computer remembers.
    pub fn start(
        usb: impl Usb + 'static,
        host: Arc<dyn Host>,
        timing: Timing,
        folder: PathBuf,
        limits: Limits,
    ) -> Engine {
        let mut desk = Desk::default();
        desk.limits = limits;
        let shared = Arc::new(Shared::new(timing, host, Store::open(folder), usb.drives(), desk));
        let looker = Looker {
            shared: shared.clone(),
            usb,
            running: BTreeMap::new(),
            next: 0,
            failed: BTreeSet::new(),
            console_taken: None,
        };
        let thread = thread::Builder::new().name("look".into());
        let looker = thread.spawn(move || looker.run()).expect("the OS has room for a thread");
        Engine { shared, looker: Mutex::new(Some(looker)) }
    }

    /// Finishes what's under way, takes the app layer off the boards, and ends every thread.
    pub fn stop(&self) {
        self.shared.change(|desk| {
            (desk.is_closing, desk.since) = (true, None);
            desk.seats.iter_mut().for_each(|seat| seat.jobs = None);
        });
        // a second one waits for the first
        let mut looker = self.looker.lock().expect("the engine didn't stop well");
        if let Some(looker) = looker.take() {
            looker.join().expect("the thread that looks for boards failed");
        }
    }

    /// What's in front on the computer, since when.
    pub fn set_front(&self, front: Front, since: Instant) {
        self.shared.change(|desk| {
            if desk.front != front {
                (desk.front, desk.fronted) = (front, Some(since));
            }
        });
    }

    pub fn set_meeting(&self, meeting: Meeting) {
        self.shared.change(|desk| desk.meeting = meeting);
    }

    /// How loud the computer is. `None` if that isn't known.
    pub fn set_volume(&self, volume: Option<Volume>) {
        self.shared.change(|desk| desk.volume = volume);
    }

    /// A part of the program outside the engine is still at it. The keyboard is only told that the computer's there while
    /// every part that has ever said so says it again within [`Timing::stuck`].
    pub fn sign(&self, part: &'static str) {
        self.shared.desk().signs.insert(part, Instant::now());
    }

    /// Lets go of every board, and opens none, as long as there's a reason. Whoever has the boards then says what they
    /// show, so they're left as they are.
    pub fn stay_away(&self, why: Option<String>) {
        self.shared.change(|desk| {
            if why.is_some() {
                desk.seats.iter().for_each(|seat| seat.line.close());
            }
            desk.limits.away = why;
        });
    }

    /// The keyboard to use whenever it's there, by its id. With `None` the engine chooses.
    pub fn pick(&self, board: Option<String>) {
        self.shared.keep(self.shared.store.remember(|remembered| remembered.picked = board));
        self.shared.change(|_| {});
    }

    pub fn picked(&self) -> Option<String> {
        self.shared.store.remembered().picked
    }

    pub fn boards(&self) -> Vec<Status> {
        self.shared.desk().told().to_vec()
    }

    /// Whether a pedal is in its bootloader, so that it isn't one of the boards. It's known by its kind of chip, which other
    /// things have too.
    pub fn has_pedal_in_bootloader(&self) -> bool {
        let desk = self.shared.desk();
        desk.has_pedal && desk.limits.away.is_none()
    }

    /// Why there are none, if they're left to another program.
    pub fn away(&self) -> Option<String> {
        self.shared.desk().limits.away.clone()
    }

    /// A keyboard's setup, by its id. `None` while it isn't there.
    pub fn setup(&self, board: &str) -> Option<Arc<Loaded>> {
        self.shared.desk().keyboard(board)?.loaded.clone()
    }

    /// The setup that a keyboard had last, plugged in or not.
    pub fn last_setup(&self, board: &str) -> Option<Arc<Loaded>> {
        self.shared.desk().setups.get(board).cloned()
    }

    /// What's known about the pedals, plugged in or not.
    pub fn pedals(&self) -> Option<Pedals> {
        self.shared.pedals()
    }

    /// What the boards can't use even now, or why some changes can't be made. Nothing's saved.
    pub fn check(&self, board: &str, changes: &[Change]) -> Result<Saved, NotSaved> {
        let loaded = self.setup(board).ok_or_else(not_there)?;
        let pedals = self.pedals();
        let setup = loaded.look(pedals.as_ref(), |look| apply(look, changes)).map_err(NotSaved::Refused)?;
        let new = loaded.with_setup(&setup).map_err(NotSaved::Failed)?;
        if let Some(why) = NotSaved::broken(new.broken_since(&loaded, pedals.as_ref())) {
            return Err(why);
        }
        let restarts = loaded.setup.keyboard.needs_restart(&new.setup.keyboard);
        Ok(Saved { problems: new.problems(pedals.as_ref()), restarts })
    }

    /// Puts changes on a keyboard, and waits until they're there. If it fails, the keyboard has what it had before.
    pub fn save(&self, board: &str, changes: Vec<Change>) -> Result<Saved, NotSaved> {
        let (reply, replies) = channel();
        self.shared
            .give(|seat| seat.id() == Some(board), Job::Save(Save { changes, reply }))
            .map_err(NotSaved::Failed)?;
        replies.recv().unwrap_or_else(|_| Err(NotSaved::Failed(UNPLUGGED.into())))
    }

    /// Puts a build on a keyboard's other half, through the cable between them, and waits until it's back with it, which
    /// takes a minute or two. The half with the USB cable has to have the build already. `file` is a `.uf2`.
    pub fn write_other(&self, board: &str, file: Vec<u8>, record: Record) -> Result<(), NotWritten> {
        self.shared.write_other(|seat| seat.id() == Some(board), file, record)
    }

    /// What speaks against a build for a board, by its id.
    pub fn look_over(&self, board: &str, firmware: &Firmware) -> Result<Vec<Remark>, String> {
        self.shared.look_over(board, firmware)
    }

    /// Puts a build on a board, and waits until all of it has it. It takes minutes, and the user may have to move the cable.
    /// If it stops, it can be started again, and goes on from there. Only the user starts one, in the app.
    pub fn install(&self, order: &Order) -> Result<(), Stopped> {
        self.shared.install(order)
    }

    /// Ends an install as long as nothing is being written.
    pub fn cancel_install(&self) {
        self.shared.cancel_install();
    }

    pub fn installing(&self) -> Option<Installing> {
        self.shared.desk().installing.clone()
    }

    pub fn backups(&self, board: &str) -> Vec<Backup> {
        self.shared.store.backups(board)
    }

    /// Plays a haptic effect once on a keyboard, if its haptics are on.
    pub fn play(&self, board: &str, effect: &HapticEffect, half: Half) -> Result<(), String> {
        let packet = haptic(effect.number()?, half);
        let line = self.shared.desk().keyboard(board).map(|seat| seat.line.clone());
        line.ok_or("it isn't plugged in")?.pass_on(&packet);
        Ok(())
    }

    /// The same on both halves as if it had these motors. It goes back to its own after a while.
    pub fn play_as(&self, board: &str, motor: &HapticMotor, effect: &HapticEffect) -> Result<(), String> {
        let packet = haptic_as(motor, effect.number()?);
        let seat = self.shared.desk().keyboard(board).map(|seat| (seat.line.clone(), seat.loaded.clone()));
        let (line, loaded) = seat.ok_or("it isn't plugged in")?;
        let own = loaded.and_then(|loaded| loaded.setup.keyboard.haptic_motor);
        if own.is_none_or(|own| own.drive.is_none()) {
            return Err("its firmware can't try a motor's values, only from 6.3 on".into());
        }
        line.pass_on(&packet);
        Ok(())
    }

    /// Lets a keyboard show off, or ends that. Any key ends it too.
    pub fn demo(&self, board: &str, demo: Option<Demo>) -> Result<(), String> {
        let version = |ident: &Ident| ident.feature(Feature::Demo);
        let seat = self.shared.desk().keyboard(board).map(|seat| (seat.line.clone(), seat.ident.as_ref().map(version)));
        let (line, version) = seat.ok_or("it isn't plugged in")?;
        // older firmware would start its first one instead
        if demo.is_some_and(|demo| version.is_some_and(|version| version < demo.since())) {
            return Err("its firmware doesn't have that demo, only from 6.12 on".into());
        }
        line.pass_on(&signals::demo(demo));
        Ok(())
    }
}

fn not_there() -> NotSaved {
    NotSaved::Failed(NOT_THERE.into())
}

impl Drop for Engine {
    fn drop(&mut self) {
        if !thread::panicking() {
            self.stop();
        }
    }
}
