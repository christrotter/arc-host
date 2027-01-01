//! Where everything that happens comes together, on one thread: it's logged, goes on to whichever part it's for, and the
//! app is told. That comes last, as the app may ask for more at once.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{io, mem, thread};

use engine::{Event, Level, Tag, Tags};
use model::{Front, Recorded};
use serde_json::json;
use wire::console::{Chip, InputTest, Printed};
use wire::ident::Product;
use wire::signals::{Meeting, Signal};

use crate::http::Address;
use crate::lights::Health;
use crate::log::{HAS, SAVED};
use crate::old_host::HAS_THE_BOARDS;
use crate::worker::lock;
use crate::{Parts, as_json, lights, trackball};

/// How many of the apps and sites that were in front are kept.
const RECENT: usize = 40;
/// Between two looks whether the old host runs.
const LOOK: Duration = Duration::from_secs(1);

pub enum Heard {
    Engine(Event),
    Front(Front),
    Meeting(Meeting),
    /// how the WLED at this address is now
    Lights(Address, Health),
    /// why the last copy to the user's folder didn't work, if it didn't
    Copies(Option<String>),
    Log(Level, Tags, String),
    /// an install has ended
    Installed,
}

pub fn run(parts: &Arc<Parts>, heard: Receiver<Heard>) {
    // before anything new comes after it. The first time that's a few days of a keyboard
    parts.note_scans(parts.scans.bring_over(&parts.logs).and_then(|()| parts.scans.catch_up()));
    let look = LOOK / parts.faster;
    let mut next_look = Instant::now() + look;
    loop {
        match heard.recv_timeout(next_look.saturating_duration_since(Instant::now())) {
            Ok(heard) => parts.hear(heard),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if Instant::now() >= next_look {
            next_look = Instant::now() + look;
            parts.look_for_old_host();
            parts.look_at_trackballs();
            parts.look_at_days();
        }
    }
}

impl Parts {
    fn look_for_old_host(&self) {
        if self.only.is_some() {
            return;
        }
        let is_running = self.computer.is_old_host_running();
        if is_running != self.engine.away().is_some() {
            let text =
                if is_running { HAS_THE_BOARDS } else { "the old app has ended, so the boards are used from here" };
            self.log.write(Level::Info, &[Tag::Boards], None, text, &[]);
            self.engine.stay_away(is_running.then(|| HAS_THE_BOARDS.into()));
        }
    }

    fn look_at_trackballs(&self) {
        let today = trackball::date(self.computer.time());
        let (news, result) = self.trackballs.look(&today);
        if result.is_ok() && !news.is_empty() {
            // it could be written again
            lock(&self.now).trackball_trouble = None;
        }
        self.note_trackballs(result);
        for board in news {
            self.tell("trackball", json!({"board": board}));
        }
        let before = mem::replace(&mut lock(&self.now).today, today.clone());
        if !before.is_empty() && before != today {
            // one can be due from today on
            self.tell("boards", self.boards());
        }
    }

    /// Says once why something about the trackballs couldn't be kept.
    pub fn note_trackballs(&self, result: Result<(), String>) {
        let trouble = result.err();
        let Some(why) = &trouble else { return };
        if mem::replace(&mut lock(&self.now).trackball_trouble, trouble.clone()) != trouble {
            self.log.write(Level::Error, &[Tag::Trackball], None, why, &[]);
        }
    }

    /// Says once why a keyboard's minutes couldn't be kept.
    pub fn note_scans(&self, result: io::Result<()>) {
        let trouble = result.err().map(|why| format!("couldn't keep how the keyboard's scans were: {why}"));
        let before = mem::replace(&mut lock(&self.now).scans_trouble, trouble.clone());
        if let Some(why) = trouble.as_ref().filter(|_| before != trouble) {
            self.log.write(Level::Error, &[Tag::Service], None, why, &[]);
        }
    }

    fn look_at_days(&self) {
        let ahead = trackball::ahead(self.computer.time());
        self.note_days(self.log.days().map_or(Ok(()), |days| days.look(ahead, self.faster)));
    }

    /// Says once why the days' counts couldn't be kept.
    pub fn note_days(&self, result: Result<(), String>) {
        let trouble = result.err();
        let Some(why) = &trouble else { return };
        if mem::replace(&mut lock(&self.now).days_trouble, trouble.clone()) != trouble {
            self.log.write(Level::Error, &[Tag::Service], None, why, &[]);
        }
    }

    fn hear(self: &Arc<Parts>, heard: Heard) {
        match heard {
            Heard::Engine(event) => self.hear_engine(event),
            Heard::Front(front) => {
                let is = as_json::front(&front);
                {
                    let mut now = lock(&self.now);
                    now.recent.retain(|before| *before != front);
                    now.recent.insert(0, front.clone());
                    now.recent.truncate(RECENT);
                    now.front = front;
                }
                self.tell("front", json!({"front": is}));
            }
            Heard::Meeting(meeting) => {
                lock(&self.now).meeting = meeting;
                self.engine.set_meeting(meeting);
                self.lights.tell(lights::Tell::Meeting(meeting));
                let is = as_json::meeting(meeting);
                let text = as_json::app(meeting).map_or("no meeting".into(), |app| format!("a meeting in {app}"));
                self.log.write(
                    Level::Info,
                    &[Tag::Meetings],
                    None,
                    &text,
                    &[("mic", is["mic"].clone()), ("camera", is["camera"].clone())],
                );
                self.tell("meeting", json!({"meeting": is}));
            }
            Heard::Lights(at, health) => {
                let before = {
                    let mut now = lock(&self.now);
                    // it can have moved since
                    if now.wled.as_ref() != Some(&at) {
                        return;
                    }
                    mem::replace(&mut now.wled_health, health.clone())
                };
                match (&before, &health) {
                    (Health::Trouble(_), Health::Trouble(_)) => {}
                    (_, Health::Trouble(why)) => {
                        self.log.write(Level::Warning, &[Tag::Wled], None, &format!("WLED: {why}"), &[]);
                    }
                    (Health::Trouble(_), _) => {
                        self.log.write(Level::Info, &[Tag::Wled], None, "WLED answers again", &[])
                    }
                    _ => {}
                }
                self.tell("wled", json!({"wled": self.wled()}));
            }
            Heard::Copies(trouble) => {
                let before = mem::replace(&mut lock(&self.now).copies_trouble, trouble.clone());
                if let Some(why) = trouble.as_ref().filter(|_| trouble != before) {
                    self.log.write(Level::Error, &[Tag::Saving], None, why, &[]);
                }
                if trouble != before {
                    self.tell("copies", json!({"copies": {"trouble": trouble}}));
                }
            }
            Heard::Installed => {
                self.lights.tell(lights::Tell::Stripes(false));
                self.find_wled();
                self.tell_install();
            }
            Heard::Log(level, tags, text) => self.log.write(level, tags, None, &text, &[]),
        }
    }

    fn hear_engine(self: &Arc<Parts>, event: Event) {
        match event {
            Event::Log { level, tags, board, text } => self.log.write(level, tags, board.as_deref(), &text, &[]),
            Event::Boards => {
                self.find_wled();
                let there: Vec<_> = self.engine.boards().into_iter().filter_map(|board| board.id).collect();
                lock(&self.now).demos.retain(|board| there.contains(board));
                self.tell("boards", self.boards());
            }
            Event::Setup { board } => {
                self.find_wled();
                self.copies.tell(board.clone());
                self.tell("setup", json!({"board": board}));
            }
            Event::Moved { board, done, of } => self.tell("moved", json!({"board": board, "done": done, "of": of})),
            Event::WritingOther { board, step, done, of } => {
                let step = as_json::step(step);
                self.tell("writingOther", json!({"board": board, "step": step, "done": done, "of": of}));
            }
            Event::Installing(now) => {
                let boards = self.engine.boards();
                let is_in_use = boards.iter().any(|board| board.is_active && board.id.as_ref() == Some(&now.board));
                if is_in_use {
                    self.lights.tell(lights::Tell::Stripes(true));
                }
                self.tell_install();
            }
            Event::Pushed { board, layer, ms } => {
                let text = layer.as_ref().map_or(format!("{HAS}no app layer"), |layer| format!("{HAS}{layer}"));
                let ms = as_json::ms(ms);
                self.log.write(Level::Debug, &[Tag::Layers], Some(&board), &text, &[("ms", ms.clone())]);
                self.tell("pushed", json!({"board": board, "layer": layer, "ms": ms}));
            }
            Event::Saved { board, shown, ms } => {
                let (shown, ms) = (as_json::ms(shown), as_json::ms(Some(ms)));
                self.log.write(
                    Level::Info,
                    &[Tag::Saving],
                    Some(&board),
                    SAVED,
                    &[("shownMs", shown.clone()), ("ms", ms.clone())],
                );
                self.tell("saved", json!({"board": board, "shownMs": shown, "ms": ms}));
            }
            Event::Printed { board, printed, text } => self.log_printed(&board, printed, &text),
            Event::Said { board, is_active, signal } => self.hear_board(&board, is_active, signal),
        }
    }

    fn hear_board(self: &Arc<Parts>, board: &str, is_active: bool, signal: Signal) {
        if let Signal::Motion(motion) = signal {
            // it's in a file of its own, and nothing else is about it
            let version = || {
                let boards = self.engine.boards();
                let ident = boards.into_iter().find(|one| one.id.as_deref() == Some(board))?.ident?;
                Some(as_json::version(ident.version))
            };
            let today = trackball::date(self.computer.time());
            let setup = self.engine.last_setup(board);
            let recorded = setup.and_then(|setup| setup.setup.keyboard.record_motion).unwrap_or(Recorded::BOTH);
            self.note_trackballs(self.trackballs.hear(board, motion, &today, recorded, version));
            return;
        }
        if let Signal::Awake { .. } | Signal::Asleep(_) = signal {
            let has_changed = {
                let now = &mut *lock(&self.now);
                match signal {
                    Signal::Asleep(_) => now.asleep.insert(board.into()),
                    _ => now.asleep.remove(board),
                };
                let demos = &mut now.demos;
                if signal == (Signal::Awake { is_demo: true }) {
                    demos.insert(board.into())
                } else {
                    demos.remove(board)
                }
            };
            if has_changed {
                self.tell("boards", self.boards());
            }
        }
        if self.settings.debug().is_for_keyboard() {
            self.log_signal(board, signal);
        }
        match signal {
            Signal::Telemetry(second) => {
                let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                self.note_scans(self.scans.hear(board, at, &second));
                if let Some(days) = self.log.days().filter(|_| !lock(&self.now).asleep.contains(board)) {
                    days.was_used(board, at);
                }
                let mut event = as_json::telemetry(&second);
                event["board"] = json!(board);
                self.tell("telemetry", event);
            }
            Signal::Keys(pressed) => {
                if let Some(days) = self.log.days() {
                    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                    days.were_pressed(board, at, pressed);
                }
            }
            Signal::Palette(_, palette) => {
                if lock(&self.now).palettes.insert(board.into(), palette) != Some(palette) {
                    self.tell("boards", self.boards());
                }
                if is_active {
                    self.lights.tell(lights::Tell::Said(signal));
                }
            }
            // only the keyboard in use does anything on this computer
            _ if !is_active => {}
            Signal::MeetingKey(key) => self.meetings.press(key),
            Signal::Screensaver => {
                // it can take a while, and nothing here should wait for it
                let parts = self.clone();
                thread::spawn(move || {
                    if let Err(why) = parts.computer.start_screensaver() {
                        let text = format!("couldn't start the screensaver: {why}");
                        parts.log.write(Level::Error, &[Tag::Service], None, &text, &[]);
                    }
                });
            }
            shown => self.lights.tell(lights::Tell::Said(shown)),
        }
    }

    /// What a keyboard says again and again is logged when it changes.
    fn log_signal(&self, board: &str, signal: Signal) {
        let tag: Tags = match signal {
            // each second is in a file of its own
            Signal::Telemetry(_) => return,
            // that's in the day's numbers, and when keys were pressed is nobody's business
            Signal::Keys(_) => return,
            Signal::Layer(_) | Signal::Mouse(_) | Signal::DragScroll(_) => &[Tag::Layers],
            Signal::MeetingKey(_) => &[Tag::Meetings],
            _ => &[Tag::Boards],
        };
        let is_a_press = matches!(signal, Signal::MeetingKey(_) | Signal::Screensaver);
        let before = lock(&self.now).said.insert((board.into(), mem::discriminant(&signal)), signal);
        if is_a_press || before != Some(signal) {
            self.log.write(Level::Debug, tag, Some(board), &format!("it says {signal:?}"), &[]);
        }
    }

    /// What a keyboard prints, in use or not.
    fn log_printed(&self, board: &str, printed: Printed, text: &str) {
        let (level, tags): (Level, Tags) = match printed {
            // a self-test tests the haptic chip too
            Printed::SelfTest { has_failed: true } => (Level::Error, &[Tag::Boards, Tag::Haptic]),
            Printed::SelfTest { has_failed: false } => (Level::Info, &[Tag::Boards, Tag::Haptic]),
            Printed::Chip { chip, has_failed } => {
                let tags: Tags = match chip {
                    Chip::Haptic => &[Tag::Boards, Tag::Haptic],
                    Chip::Ball => &[Tag::Boards, Tag::Trackball],
                    Chip::Flash => &[Tag::Boards, Tag::Storage],
                };
                (if has_failed { Level::Warning } else { Level::Info }, tags)
            }
            Printed::Stuck => (Level::Error, &[Tag::Boards]),
            Printed::InputTest(InputTest::Fault) | Printed::Refused => (Level::Warning, &[Tag::Boards]),
            Printed::InputTest(InputTest::Step) => (Level::Info, &[Tag::Boards]),
            // that's one or more each time that a layer goes on or off, and one each second
            Printed::Layers | Printed::WledLayer | Printed::Scans if !self.settings.debug().is_for_keyboard() => return,
            Printed::Layers => (Level::Debug, &[Tag::Layers]),
            Printed::WledLayer => (Level::Debug, &[Tag::Layers, Tag::Wled]),
            Printed::InputTest(InputTest::One) | Printed::Scans | Printed::Other => (Level::Debug, &[Tag::Boards]),
        };
        self.log.write(level, tags, Some(board), text, &[("isPrinted", json!(true))]);
    }

    /// WLED is where the keyboard in use says that it is.
    fn find_wled(&self) {
        if self.engine.installing().is_some() {
            // the keyboard goes and comes back on purpose
            return;
        }
        let boards = self.engine.boards();
        let in_use = boards.iter().find(|board| board.is_active && board.product == Product::Keyboard);
        let setup = in_use.and_then(|board| self.engine.setup(board.id.as_deref()?));
        let at = setup.and_then(|setup| Address::read(setup.setup.keyboard.wled.as_deref()?).ok());
        {
            let mut now = lock(&self.now);
            if now.wled == at {
                return;
            }
            (now.wled, now.wled_health) = (at.clone(), Health::Unknown);
        }
        self.lights.tell(lights::Tell::Wled(at));
        self.tell("wled", json!({"wled": self.wled()}));
    }
}
