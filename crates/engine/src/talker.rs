//! What a board is told all the time: that the computer is there, what time it is, how a meeting stands, how loud
//! it is, and which app
//! layer it should have. It has a thread of its own, so an app layer never waits for a file.

use std::sync::Arc;
use std::time::Instant;

use wire::firmware::stripes;
use wire::ident::{Feature, Product};
use wire::layers::{LayerTaken, SetLayer, read_layer_answer};
use wire::packet::Packet;
use wire::push::{Taken, read_ack};
use wire::signals::{Meeting, Volume, clock, heartbeat, inactive, meeting, volume};

use crate::desk::{Desk, Event, Level, Shared, Tag};
use crate::keyboard::{LAYER_FILES, VOLUME};
use crate::line::{Line, seed};
use crate::loaded::AppLayer;
use crate::usb::Gone;

/// How often an app layer is sent before it waits for the next look.
const PUSHES: u32 = 3;

pub struct Talker<'a> {
    pub shared: &'a Shared,
    pub key: u64,
    pub line: Arc<Line>,
    /// the app layer that the board has, once it's known
    has: Option<Arc<AppLayer>>,
    /// one that it can't take, or that it hasn't answered for yet, and when that's sent again
    refused: Option<(Arc<AppLayer>, Option<Instant>)>,
    number: u16,
    next_beat: Instant,
    next_clock: Option<Instant>,
    meeting: (Meeting, Option<Instant>),
    volume: (Option<Volume>, Option<Instant>),
    is_stuck: bool,
    /// it shows that it's being flashed
    has_stripes: bool,
}

/// What to do next.
enum Next {
    Beat { is_active: bool, stuck: Option<&'static str>, stripes: bool },
    Clock,
    Meeting(Meeting),
    Volume(Option<Volume>),
    Push(Arc<AppLayer>, Place, Option<Instant>),
}

/// How a board takes an app layer.
#[derive(Clone, Copy)]
enum Place {
    /// as a layer like any other: its number and the board's layout id
    Layer(Product, u8, u32),
    /// in the packets for a keyboard before firmware 6.0 and pedals before 2.0
    Push,
}

impl Place {
    /// Whether two app layers are the same to the board. What's for the other one can differ.
    fn is_same(self, a: &AppLayer, b: &AppLayer) -> bool {
        a.name == b.name
            && match self {
                Place::Layer(Product::Keyboard, ..) => a.cells == b.cells,
                Place::Layer(Product::Pedals, ..) => a.pedal_cells == b.pedal_cells,
                Place::Push => a.push == b.push,
            }
    }
}

fn as_taken(layer: LayerTaken) -> Taken {
    match layer {
        LayerTaken::Yes => Taken::Applied,
        LayerTaken::Waiting => Taken::Staged,
        LayerTaken::Incomplete | LayerTaken::Busy => Taken::Incomplete,
        LayerTaken::Unknown | LayerTaken::Refused | LayerTaken::OtherFirmware => Taken::Unsupported,
    }
}

impl<'a> Talker<'a> {
    pub fn new(shared: &'a Shared, key: u64, line: Arc<Line>) -> Talker<'a> {
        let now = Instant::now();
        Talker {
            shared,
            key,
            line,
            has: None,
            refused: None,
            number: seed(),
            next_beat: now,
            next_clock: Some(now + shared.timing.first_clock),
            meeting: (Meeting::default(), None),
            volume: (None, None),
            is_stuck: false,
            has_stripes: false,
        }
    }

    /// Until the board's gone or the engine stops.
    pub fn run(mut self) {
        while let Some(next) = self.next() {
            let done = match next {
                Next::Beat { is_active, stuck, stripes } => {
                    self.show_stripes(stripes).and_then(|()| self.beat(is_active, stuck))
                }
                Next::Clock => self.tell_time(),
                Next::Meeting(state) => {
                    // the keyboard forgets it after 5 s
                    self.meeting = (state, (state.app != 0).then(|| Instant::now() + 2 * self.shared.timing.heartbeat));
                    self.line.send(&meeting(state))
                }
                Next::Volume(now) => {
                    // it forgets this after 5 s too
                    self.volume = (now, now.map(|_| Instant::now() + 2 * self.shared.timing.heartbeat));
                    self.line.send(&volume(now))
                }
                Next::Push(app_layer, place, since) => self.push(app_layer, place, since),
            };
            if done == Err(Gone) {
                return;
            }
        }
    }

    /// The app layer that the board should have, and how. `None` if that isn't known yet, or if it's fine as it is.
    fn wanted(&self, desk: &Desk) -> Option<(Arc<AppLayer>, Place)> {
        let none = Arc::default();
        let seat = desk.seats.iter().find(|seat| seat.key == self.key)?;
        let has_layer_files = seat.ident.as_ref().is_some_and(|ident| ident.feature(Feature::Layers) >= LAYER_FILES);
        let place = match (has_layer_files, seat.found.product) {
            (true, Product::Keyboard) => {
                let board = &seat.loaded.as_ref()?.board;
                Place::Layer(Product::Keyboard, board.app_place()?, board.layout_id)
            }
            // they number the layers as the keyboard does
            (true, Product::Pedals) => {
                let place = desk.in_use.as_ref()?.board.app_place()?;
                Place::Layer(Product::Pedals, place, seat.pedals.as_ref()?.layout_id)
            }
            (false, _) => Place::Push,
        };
        let wanted = match () {
            // it would stay on without a computer
            () if desk.is_closing => self.has.is_some().then_some(none)?,
            // an app layer may still be there from when it was in use, here or on another computer
            () if seat.is_keyboard() && !desk.is_active(self.key) => none,
            () if seat.is_keyboard() && seat.loaded.is_none() => return None,
            () => desk.app_layer.clone()?,
        };
        let has_it = self.has.as_ref().is_some_and(|has| place.is_same(has, &wanted));
        (!has_it).then_some((wanted, place))
    }

    fn next(&mut self) -> Option<Next> {
        let mut desk = self.shared.desk();
        loop {
            let (now, stuck) = (Instant::now(), self.stuck(&desk));
            let (is_active_keyboard, is_closing) = (desk.is_active(self.key), desk.is_closing);
            let installing = desk.installing.as_ref().map(|installing| installing.board.clone());
            let seat = desk.seat(self.key)?;
            let stripes = installing.is_some()
                && installing.as_deref() == seat.id()
                && seat.ident.as_ref().is_some_and(|ident| ident.feature(Feature::FlashRun) > 0);
            let shows_volume = seat.ident.as_ref().is_some_and(|ident| ident.feature(Feature::Layers) >= VOLUME);
            let (is_keyboard, is_known) = (seat.is_keyboard(), seat.ident.is_some() && seat.id().is_some());
            let mut until = now + self.shared.timing.check;
            if is_known && !seat.is_too_old() {
                if let Some((wanted, place)) = self.wanted(&desk) {
                    match &self.refused {
                        Some((refused, again)) if *refused == wanted && !again.is_some_and(|again| now >= again) => {
                            until = until.min(again.unwrap_or(until));
                        }
                        // the first one isn't due to an app switch
                        _ => return Some(Next::Push(wanted, place, desk.since.filter(|_| self.has.is_some()))),
                    }
                }
                if is_closing {
                    return None;
                }
                if is_keyboard {
                    if now >= self.next_beat {
                        return Some(Next::Beat { is_active: is_active_keyboard, stuck, stripes });
                    }
                    until = until.min(self.next_beat);
                }
                if let Some(at) = self.next_clock.filter(|_| is_active_keyboard) {
                    if now >= at {
                        return Some(Next::Clock);
                    }
                    until = until.min(at);
                }
                if is_active_keyboard {
                    let (told, again) = self.meeting;
                    if desk.meeting != told || again.is_some_and(|again| now >= again) {
                        return Some(Next::Meeting(desk.meeting));
                    }
                    until = until.min(again.unwrap_or(until));
                }
                if is_active_keyboard && shows_volume {
                    let (told, again) = self.volume;
                    if desk.volume != told || again.is_some_and(|again| now >= again) {
                        return Some(Next::Volume(desk.volume));
                    }
                    until = until.min(again.unwrap_or(until));
                }
            } else if is_closing {
                return None;
            }
            desk = self.shared.wait(desk, until);
        }
    }

    /// A part of the program that hasn't done anything for too long. The keyboard shouldn't show that the computer is
    /// there when it isn't really.
    fn stuck(&self, desk: &Desk) -> Option<&'static str> {
        let limit = self.shared.timing.stuck;
        let ours = [("the thread that reads", self.line.last_read()), ("the thread for files", self.line.last_work())];
        let signs = desk.signs.iter().map(|(part, last)| (*part, *last)).chain(ours);
        signs.filter(|(_, last)| last.elapsed() > limit).map(|(part, _)| part).next()
    }

    /// They go by themselves after a while, so they're asked for with each beat.
    fn show_stripes(&mut self, are_on: bool) -> Result<(), Gone> {
        if are_on || self.has_stripes {
            self.line.send(&stripes(are_on))?;
        }
        self.has_stripes = are_on;
        Ok(())
    }

    fn beat(&mut self, is_active: bool, stuck: Option<&'static str>) -> Result<(), Gone> {
        self.next_beat = Instant::now() + self.shared.timing.heartbeat;
        if stuck.is_some() != self.is_stuck {
            self.is_stuck = stuck.is_some();
            let (level, text) = match stuck {
                Some(part) => {
                    (Level::Warning, format!("{part} hangs, so the keyboard isn't told that the computer is there"))
                }
                None => (Level::Info, "nothing hangs any more".into()),
            };
            self.shared.log(None, level, &[Tag::Service, Tag::Boards], text);
        }
        match (stuck, is_active) {
            (Some(_), _) => Ok(()),
            (None, true) => self.line.send(&heartbeat()),
            (None, false) => self.line.send(&inactive()),
        }
    }

    fn tell_time(&mut self) -> Result<(), Gone> {
        let time = self.shared.host.time();
        self.line.send(&clock(time))?;
        // when the minute turns
        let left = 60 - u64::from(time.second.min(59));
        self.next_clock = Some(Instant::now() + std::time::Duration::from_secs(left));
        Ok(())
    }

    fn push(&mut self, app_layer: Arc<AppLayer>, place: Place, since: Option<Instant>) -> Result<(), Gone> {
        let timing = &self.shared.timing;
        let mut taken = None;
        for again in 0..PUSHES {
            self.number = self.number.wrapping_add(1);
            let (number, is_first) = (self.number, self.has.is_none() && again == 0);
            let wait = if is_first { timing.first_push_answer } else { timing.push_answer };
            taken = match place {
                Place::Push => {
                    let packets = app_layer.push.packets(number);
                    self.line.ask(&packets, wait, move |reply| read_ack(reply, number))?
                }
                Place::Layer(product, layer, layout_id) => {
                    let cells = match product {
                        Product::Keyboard => &app_layer.cells,
                        Product::Pedals => &app_layer.pedal_cells,
                    };
                    // the thread for files has the odd numbers
                    let set = SetLayer { number: (number as u8) << 1, layer, cells };
                    let read = move |reply: &Packet| read_layer_answer(reply, number);
                    self.line.ask(&set.packets(layout_id, number), wait, read)?.map(as_taken)
                }
            };
            // something newer to show doesn't wait for the rest of the tries
            let is_newer = || self.wanted(&self.shared.desk()).is_some_and(|(wanted, _)| wanted != app_layer);
            if !matches!(taken, None | Some(Taken::Incomplete)) || is_newer() {
                break;
            }
        }
        match taken {
            Some(Taken::Applied | Taken::Staged) => {
                let ms = since.map(|since| since.elapsed().as_secs_f32() * 1000.0);
                (self.has, self.refused) = (Some(app_layer.clone()), None);
                let layer = app_layer.name.clone();
                let id = self.shared.change(|desk| {
                    let seat = desk.seat(self.key)?;
                    seat.has = Some(app_layer);
                    seat.id().map(String::from)
                });
                if let Some(board) = id {
                    self.shared.host.hear(Event::Pushed { board, layer, ms });
                }
            }
            // it won't take it later either
            Some(Taken::Unsupported) => self.refused = Some((app_layer, None)),
            None | Some(Taken::Incomplete) => {
                self.refused = Some((app_layer, Some(Instant::now() + timing.check)));
            }
        }
        Ok(())
    }
}
