//! Pretend boards, and the computers that they're plugged into. A test moves the cables and decides what happens to
//! each packet.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use engine::drives::{self, Drive, Drives};
use engine::usb::{Console, Found, Gone, Link, NoConsole, Usb};
use flash::bootloader_serials;
use wire::ident::Product;
use wire::packet::Packet;

use crate::{Keyboard, Pedals};

/// Whether a board keeps its power when its cable is pulled. A USB switch can do either.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Stays,
    Goes,
}

/// What happens to a packet on its way to a board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Arrives,
    IsLost,
    /// it arrives, and what the board says to it doesn't
    ReplyIsLost,
    /// the cable's pulled before it arrives
    UnplugsFirst(Power),
    /// it arrives, and then the cable's pulled
    UnplugsAfter(Power),
}

/// What happens to a file that's put on a bootloader's drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveFate {
    /// the drive takes nothing
    TakesNothing,
    /// the board has all of it, and the drive's gone before the copy's end
    GoesEarly,
    /// the board starts with what it had
    ForgetsIt,
    /// it can't start with it, and is back in its bootloader
    CantStart,
}

/// A board on the bench. It's one of these two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place(usize);

enum Board {
    Keyboard(Box<Keyboard>),
    Pedals(Box<Pedals>),
}

struct Seat {
    board: Board,
    /// the computer that it's plugged into, and which time it is that it's plugged in
    computer: Option<usize>,
    plugged: u64,
    /// it's starting again: the computer that it's back at, and when
    returns: Option<(usize, Instant)>,
    /// it's in its bootloader, at this computer
    bootloader: Option<usize>,
    /// what it has said, for the computer to read
    said: VecDeque<Packet>,
}

type Hook = Box<dyn FnMut(Place, &Packet) -> Fate + Send>;

#[derive(Default)]
struct State {
    seats: Vec<Seat>,
    computers: usize,
    hook: Option<Hook>,
    /// for the next files that are put on drives, the last first
    drive_fates: Vec<DriveFate>,
    /// the bootloaders don't say their serials
    hides_serials: bool,
    /// another program has what the keyboards print
    has_qmk_console: bool,
}

/// Boards that are plugged into one computer at a time, or none.
#[derive(Clone, Default)]
pub struct Bench(Arc<(Mutex<State>, Condvar)>);

/// A computer's USB.
pub struct Computer {
    bench: Bench,
    number: usize,
}

struct Cable {
    bench: Bench,
    place: usize,
    plugged: u64,
}

impl Seat {
    fn tick(&mut self, now: Instant) {
        if let Some((computer, _)) = self.returns.take_if(|(_, at)| now >= *at) {
            self.plug(computer);
        }
        let starts_bootloader = match &self.board {
            Board::Keyboard(keyboard) => keyboard.starts_bootloader(now),
            Board::Pedals(pedals) => pedals.starts_bootloader(now),
        };
        if starts_bootloader {
            return self.start_bootloader();
        }
        let Board::Keyboard(keyboard) = &mut self.board else { return };
        let said = keyboard.tick(now);
        let restarts = keyboard.restarts(now);
        self.say(said);
        if let Some(wait) = restarts {
            let computer = self.computer;
            self.unplug(Power::Goes);
            self.returns = computer.map(|computer| (computer, now + wait));
        }
    }

    fn start_bootloader(&mut self) {
        let computer = self.computer;
        self.unplug(Power::Goes);
        self.bootloader = computer;
    }

    fn plug(&mut self, computer: usize) {
        self.computer = Some(computer);
        self.plugged += 1;
        match &mut self.board {
            Board::Keyboard(keyboard) => keyboard.power_on(Instant::now()),
            Board::Pedals(pedals) => pedals.power_on(),
        }
    }

    /// What no computer hears is gone.
    fn say(&mut self, packets: Vec<Packet>) {
        if self.computer.is_some() {
            self.said.extend(packets);
        }
    }

    fn unplug(&mut self, power: Power) {
        (self.computer, self.returns, self.bootloader) = (None, None, None);
        self.said.clear();
        match &mut self.board {
            Board::Keyboard(keyboard) if power == Power::Goes => keyboard.power_off(),
            Board::Pedals(pedals) if power == Power::Goes => pedals.power_off(),
            _ => {}
        }
    }

    fn found(&self) -> Found {
        match &self.board {
            Board::Keyboard(keyboard) => Found { serial: keyboard.serial(), product: Product::Keyboard },
            Board::Pedals(pedals) => Found { serial: pedals.serial(), product: Product::Pedals },
        }
    }
}

impl Bench {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.0.lock().expect("no test left it half done")
    }

    fn add(&self, board: Board) -> Place {
        let mut state = self.state();
        state.seats.push(Seat {
            board,
            computer: None,
            plugged: 0,
            returns: None,
            bootloader: None,
            said: VecDeque::new(),
        });
        Place(state.seats.len() - 1)
    }

    pub fn add_keyboard(&self, keyboard: Keyboard) -> Place {
        self.add(Board::Keyboard(Box::new(keyboard)))
    }

    pub fn add_pedals(&self, pedals: Pedals) -> Place {
        self.add(Board::Pedals(Box::new(pedals)))
    }

    pub fn add_computer(&self) -> Computer {
        let mut state = self.state();
        state.computers += 1;
        Computer { bench: self.clone(), number: state.computers }
    }

    /// Plugs a board into a computer, whose number is [`Computer::number`]. It starts if it had no power.
    pub fn plug(&self, place: Place, computer: usize) {
        let mut state = self.state();
        let seat = &mut state.seats[place.0];
        assert!(
            seat.computer.is_none() && seat.returns.is_none() && seat.bootloader.is_none(),
            "it's plugged in already"
        );
        seat.plug(computer);
        self.0.1.notify_all();
    }

    pub fn unplug(&self, place: Place, power: Power) {
        self.state().seats[place.0].unplug(power);
        self.0.1.notify_all();
    }

    /// As with its button.
    pub fn start_bootloader(&self, place: Place) {
        self.state().seats[place.0].start_bootloader();
        self.0.1.notify_all();
    }

    pub fn is_in_bootloader(&self, place: Place) -> bool {
        self.state().seats[place.0].bootloader.is_some()
    }

    pub fn set_drive_fates(&self, fates: Vec<DriveFate>) {
        self.state().drive_fates = fates;
    }

    pub fn hide_serials(&self) {
        self.state().hides_serials = true;
    }

    /// Somebody starts `qmk console`, which takes what all keyboards print, or ends it.
    pub fn qmk_console(&self, is_running: bool) {
        self.state().has_qmk_console = is_running;
    }

    pub fn is_plugged_in(&self, place: Place) -> bool {
        self.state().seats[place.0].computer.is_some()
    }

    /// Asks this about every packet to a board, from now on. The bench waits for the answer, so it can't be asked
    /// anything meanwhile.
    pub fn on_packet(&self, hook: impl FnMut(Place, &Packet) -> Fate + Send + 'static) {
        self.state().hook = Some(Box::new(hook));
    }

    /// Nothing happens to packets any more.
    pub fn off_packet(&self) {
        self.state().hook = None;
    }

    pub fn keyboard<T>(&self, place: Place, with: impl FnOnce(&mut Keyboard) -> T) -> T {
        let mut state = self.state();
        state.seats[place.0].tick(Instant::now());
        let Board::Keyboard(keyboard) = &mut state.seats[place.0].board else { panic!("those are pedals") };
        with(keyboard)
    }

    pub fn pedals<T>(&self, place: Place, with: impl FnOnce(&mut Pedals) -> T) -> T {
        let mut state = self.state();
        let Board::Pedals(pedals) = &mut state.seats[place.0].board else { panic!("that's a keyboard") };
        with(pedals)
    }

    /// Something that a board says by itself.
    pub fn say(&self, place: Place, packets: Vec<Packet>) {
        self.state().seats[place.0].say(packets);
        self.0.1.notify_all();
    }
}

impl Computer {
    /// Where a board is that's plugged in, and which time that is.
    fn cable(&self, board: &Found) -> Option<Cable> {
        let state = self.bench.state();
        let is_it = |seat: &Seat| seat.computer == Some(self.number) && seat.found() == *board;
        let place = state.seats.iter().position(is_it)?;
        Some(Cable { bench: self.bench.clone(), place, plugged: state.seats[place].plugged })
    }

    pub fn number(&self) -> usize {
        self.number
    }
}

impl Usb for Computer {
    fn boards(&mut self) -> Result<Vec<Found>, String> {
        let mut state = self.bench.state();
        // nobody reads what one says that's starting again
        state.seats.iter_mut().for_each(|seat| seat.tick(Instant::now()));
        Ok(state.seats.iter().filter(|seat| seat.computer == Some(self.number)).map(Seat::found).collect())
    }

    fn open(&mut self, board: &Found) -> Result<Arc<dyn Link>, String> {
        Ok(Arc::new(self.cable(board).ok_or("it isn't plugged in")?))
    }

    fn console(&mut self, board: &Found) -> Result<Option<Box<dyn Console>>, NoConsole> {
        if self.bench.state().has_qmk_console {
            return Err(NoConsole::Taken);
        }
        let is_keyboard = board.product == Product::Keyboard;
        Ok(self.cable(board).filter(|_| is_keyboard).map(|cable| Box::new(cable) as Box<dyn Console>))
    }

    fn drives(&self) -> Arc<dyn Drives> {
        Arc::new(Computer { bench: self.bench.clone(), number: self.number })
    }
}

impl Drives for Computer {
    fn drives(&self) -> drives::Found {
        let mut state = self.bench.state();
        state.seats.iter_mut().for_each(|seat| seat.tick(Instant::now()));
        let there = state.seats.iter().enumerate().filter(|(_, seat)| seat.bootloader == Some(self.number));
        let drive = |(place, seat): (usize, &Seat)| {
            let Found { serial, product } = seat.found();
            // the RP2040's own is the same on every chip
            let serial = match product {
                Product::Keyboard => bootloader_serials(&serial).pop(),
                Product::Pedals => Some("E0C9125B0D9B".into()),
            };
            Drive {
                path: format!("/pretend/{place}").into(),
                product,
                serial: serial.filter(|_| !state.hides_serials),
                port: Some(place as u32),
            }
        };
        drives::Found { drives: there.map(drive).collect(), is_denied: false }
    }

    fn has_pedal(&self) -> bool {
        Drives::drives(self).drives.iter().any(|drive| drive.product == Product::Pedals)
    }

    fn put(&self, drive: &Drive, file: &[u8]) -> Result<(), (usize, String)> {
        let mut state = self.bench.state();
        let place: usize = drive.path.file_name().and_then(|name| name.to_str()?.parse().ok()).expect("it's ours");
        let fate = state.drive_fates.pop();
        let seat = &mut state.seats[place];
        if seat.bootloader != Some(self.number) || fate == Some(DriveFate::TakesNothing) {
            return Err((0, "it isn't there".into()));
        }
        if !matches!(fate, Some(DriveFate::ForgetsIt | DriveFate::CantStart)) {
            match &mut seat.board {
                Board::Keyboard(keyboard) => keyboard.flash(file),
                Board::Pedals(pedals) => pedals.flash(file),
            }
        }
        if fate != Some(DriveFate::CantStart) {
            seat.bootloader = None;
            seat.returns = Some((self.number, Instant::now() + Duration::from_millis(20)));
        }
        self.bench.0.1.notify_all();
        if fate == Some(DriveFate::GoesEarly) { Err((file.len() - 512, "it's gone".into())) } else { Ok(()) }
    }

    fn port_of(&self, serial: &str) -> Option<u32> {
        let state = self.bench.state();
        state.seats.iter().position(|seat| seat.found().serial == serial).map(|place| place as u32)
    }
}

impl Cable {
    /// The board, if it's still the same time that it's plugged in.
    fn seat<'a>(&self, state: &'a mut State) -> Result<&'a mut Seat, Gone> {
        let seat = &mut state.seats[self.place];
        if seat.computer.is_some() && seat.plugged == self.plugged { Ok(seat) } else { Err(Gone) }
    }
}

/// How often a board gets to do something by itself.
const TICK: Duration = Duration::from_millis(5);

impl Console for Cable {
    fn read(&self, wait: Duration) -> Result<Option<Vec<u8>>, Gone> {
        let until = Instant::now() + wait;
        let mut state = self.bench.state();
        loop {
            let is_taken = state.has_qmk_console;
            let Board::Keyboard(keyboard) = &mut self.seat(&mut state)?.board else { return Err(Gone) };
            // what somebody else reads is gone
            if let Some(report) = keyboard.printed().filter(|_| !is_taken) {
                return Ok(Some(report));
            }
            let now = Instant::now();
            if now >= until {
                return Ok(None);
            }
            state = self.bench.0.1.wait_timeout(state, TICK.min(until - now)).expect("no test left it half done").0;
        }
    }
}

impl Link for Cable {
    fn read(&self, wait: Duration) -> Result<Option<Packet>, Gone> {
        let until = Instant::now() + wait;
        let mut state = self.bench.state();
        loop {
            let now = Instant::now();
            let seat = self.seat(&mut state)?;
            seat.tick(now);
            if let Some(packet) = seat.said.pop_front() {
                return Ok(Some(packet));
            }
            if now >= until {
                return Ok(None);
            }
            let wait = TICK.min(until - now);
            state = self.bench.0.1.wait_timeout(state, wait).expect("no test left it half done").0;
        }
    }

    fn write(&self, packet: &Packet) -> Result<(), Gone> {
        let now = Instant::now();
        let mut state = self.bench.state();
        self.seat(&mut state)?;
        let mut hook = state.hook.take();
        let fate = hook.as_mut().map_or(Fate::Arrives, |hook| hook(Place(self.place), packet));
        state.hook = hook;
        let seat = self.seat(&mut state)?;
        if let Fate::UnplugsFirst(power) = fate {
            seat.unplug(power);
        }
        if !matches!(fate, Fate::IsLost | Fate::UnplugsFirst(_)) {
            let said = match &mut seat.board {
                Board::Keyboard(keyboard) => keyboard.receive(packet, now),
                Board::Pedals(pedals) => pedals.receive(packet, now),
            };
            if fate == Fate::Arrives {
                seat.say(said);
            }
        }
        if let Fate::UnplugsAfter(power) = fate {
            seat.unplug(power);
        }
        let is_there = seat.computer.is_some();
        self.bench.0.1.notify_all();
        if is_there { Ok(()) } else { Err(Gone) }
    }
}
