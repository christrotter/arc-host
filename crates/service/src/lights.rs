//! The strip on WLED, which shows what the keyboard does: its layer, the mouse, drag scroll, its sleep, and the meeting
//! keys. The segments are wled-pipeline's.
//!
//! One thread keeps what the strip should show and what of that WLED hasn't been told. So the newest wins, and what
//! doesn't get there now gets there a second later.

use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use engine::{Level, Tag, write_whole};
use model::Effect;
use serde_json::{Map, Value, json};
use wire::signals::{LayerLook, Meeting, Mouse, OnOff, Palette, Signal, Sleep};

use crate::http::Address;
use crate::hub::Heard;
use crate::worker::Worker;

// its segments. The meeting keys' leds are on the bezel's sides
const CAMERA: u8 = 0;
const LAYER: u8 = 1;
const MOUSE: u8 = 2;
const MIC: u8 = 4;
const DRAG_SCROLL: u8 = 5;
/// All of the strip, with the bezel's top, which only sleeps.
const SEGMENTS: [u8; 6] = [CAMERA, LAYER, MOUSE, 3, MIC, DRAG_SCROLL];

// its effects
const SOLID: u8 = 0;
const BLINK: u8 = 1;
const BREATHE: u8 = 2;
const COLOUR_LOOP: u8 = 8;
const RAINBOW: u8 = 9;
const FADE: u8 = 12;
const RUNNING: u8 = 15;
const CHASE: u8 = 37;
const TWINKLE_FOX: u8 = 80;
const HEARTBEAT: u8 = 100;
const SOLID_GLITTER: u8 = 103;

/// How long WLED can take for an answer. It's tens of ms as a rule.
const ANSWER: Duration = Duration::from_secs(2);
/// For a look at it. What the keyboard says waits for that, so it's shorter.
const QUICK: Duration = Duration::from_millis(400);
/// Between two looks, and before something that failed is tried again.
const PAUSE: Duration = Duration::from_secs(1);
/// Failing for less than that isn't worth a word.
const HICCUP: Duration = Duration::from_secs(3);
/// An answer that takes longer is a slow one.
const SLOW: Duration = Duration::from_millis(200);
/// How long a slow answer, or that it has started again, is worth a word.
const LATELY: Duration = Duration::from_secs(30);

pub enum Tell {
    /// where WLED is, or `None` if there's no keyboard whose lights it shows
    Wled(Option<Address>),
    Said(Signal),
    /// the keyboard is being flashed, or that's over
    Stripes(bool),
    Meeting(Meeting),
}

/// How WLED is, for the user.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Health {
    /// there's none, or it hasn't answered yet
    #[default]
    Unknown,
    Fine,
    /// it answers, and there's something to know about it
    Warning(String),
    /// it doesn't
    Trouble(String),
}

/// One thing that the strip shows.
struct Part<T> {
    shows: Option<T>,
    /// WLED hasn't been told
    is_due: bool,
}

/// The microphone and the camera.
type Keys = [OnOff; 2];
/// Without a meeting.
const IDLE: Keys = [OnOff::Unknown; 2];

/// One of the steps in which the meeting keys' segments change.
struct Step {
    at: Instant,
    glitters: bool,
    /// how long WLED takes for it, in tenths of a second
    fade: u16,
    shows: Keys,
}

pub struct Lights {
    hub: Arc<Worker<Heard>>,
    /// what the strip showed before it went to sleep, for as long as it does
    saved: PathBuf,
    /// how many times as fast all of it goes, for tests
    faster: u32,
    at: Option<Address>,
    is_asleep: bool,
    /// whether the keyboard sleeps, and how
    sleep: Part<Option<Sleep>>,
    /// how long waking takes, in tenths of a second
    wake_fade: u16,
    layer: Part<LayerLook>,
    mouse: Part<Mouse>,
    drag_scroll: Part<bool>,
    meeting: Keys,
    /// on the meeting keys' segments, while the keyboard is being flashed
    stripes: Part<bool>,
    /// WLED shows them
    is_striped: bool,
    steps: VecDeque<Step>,
    /// its uptime in seconds, and when it said that
    uptime: Option<(u64, Instant)>,
    /// it was found showing something else, and has been told again
    is_wrong: bool,
    next_look: Instant,
    not_before: Instant,
    /// since when it fails
    failing: Option<Instant>,
    /// when it last took long to answer, and when it was last found started again
    slow: Option<Instant>,
    started: Option<Instant>,
    /// what the hub knows
    told: Health,
}

type Result<T> = std::result::Result<T, String>;

impl<T> Default for Part<T> {
    fn default() -> Part<T> {
        Part { shows: None, is_due: false }
    }
}

impl<T: PartialEq> Part<T> {
    fn set(&mut self, new: T) {
        self.is_due |= self.shows.as_ref() != Some(&new);
        self.shows = Some(new);
    }

    fn again(&mut self) {
        self.is_due = self.shows.is_some();
    }

    fn send(&mut self, to: &Address, body: impl Fn(&T) -> Value) -> Result<()> {
        if let Some(shows) = self.shows.as_ref().filter(|_| self.is_due) {
            to.post("/state", &body(shows), ANSWER)?;
        }
        self.is_due = false;
        Ok(())
    }
}

/// The layer's colour, or its own animation as the effect of WLED's that's nearest.
fn layer_body(look: &LayerLook) -> Value {
    let rgb = look.colour;
    let Some(animation) = look.animation else {
        return json!({"tt": 0, "seg": [{"id": LAYER, "col": [rgb], "fx": SOLID}]});
    };
    let effect = match animation.effect {
        Effect::Breathe => BREATHE,
        Effect::Pulse => HEARTBEAT,
        Effect::Blink => BLINK,
        Effect::Construction => RUNNING,
        Effect::Rainbow if animation.stagger => RAINBOW,
        Effect::Rainbow => COLOUR_LOOP,
        // no layer has it for itself
        Effect::Volume => SOLID,
    };
    let left = 100 - u16::from(animation.depth.min(100));
    let darker = rgb.map(|part| (u16::from(part) * left / 100) as u8);
    // WLED's speed is 0-255, and the keyboard's period 200-20,000 ms
    let speed = (256 - (i32::from(animation.period) / 40).min(250)).min(255);
    let colours = [rgb, animation.colour2.unwrap_or(darker)];
    json!({"tt": 0, "seg": [{"id": LAYER, "col": colours, "fx": effect, "sx": speed, "ix": 128, "pal": 0}]})
}

/// It pulses while it's on until it's turned off. The colours are wled-pipeline's.
fn mouse_body(mouse: &Mouse) -> Value {
    match mouse {
        Mouse::On => json!({"tt": 0, "seg": [{"id": MOUSE, "on": true, "fx": SOLID}]}),
        Mouse::Toggled => json!({"tt": 0, "seg": [{"id": MOUSE, "on": true, "fx": FADE, "sx": 128}]}),
        Mouse::Off(ms) => json!({"tt": (ms + 50) / 100, "seg": [{"id": MOUSE, "on": false}]}),
    }
}

fn drag_scroll_body(is_on: &bool) -> Value {
    match is_on {
        true => json!({"tt": 0, "seg": [{"id": DRAG_SCROLL, "on": true, "fx": FADE, "sx": 128}]}),
        false => json!({"tt": 0, "seg": [{"id": DRAG_SCROLL, "on": false}]}),
    }
}

/// In tenths of a second, if the keyboard doesn't say how long it takes itself.
const SLEEP_FADE: u16 = 20;
/// How WLED gets from one look to the next, from its version 16: all of a segment fades, or its leds change one by one,
/// in no order. An older one always fades.
const FADES: u8 = 0;
const ONE_BY_ONE: u8 = 1;
/// What the sparkle changes, and so what's saved before it.
const SLEEP_FIELDS: [&str; 9] = ["id", "on", "bri", "col", "fx", "sx", "ix", "pal", "o1"];

/// The nearest that WLED has to the keyboard's own sparkle: slow twinkles of 3 to 9 s.
fn sleep_body(palette: &Palette) -> Value {
    let [first, _, third] = palette.colours;
    // WLED lights the gaps in the second one, so that's black
    let colours = [first, [0, 0, 0], third];
    // its own rainbow, or only these colours
    let of = if palette.is_rainbow { 11 } else { 5 };
    let segment = |id| {
        json!({"id": id, "on": true, "bri": 64, "col": colours, "fx": TWINKLE_FOX, "sx": 76, "ix": 32, "pal": of,
            "o1": true})
    };
    json!({"tt": SLEEP_FADE, "seg": SEGMENTS.map(segment)})
}

fn tenths(ms: u16) -> u16 {
    if ms == 0 { SLEEP_FADE } else { ms.div_ceil(100) }
}

/// The sparkle replaces what the strip shows led by led, in the time that the keyboard takes for its own leds.
fn fall_asleep_body(sleep: &Sleep) -> Value {
    let mut body = sleep_body(&sleep.palette);
    if sleep.replace_ms > 0 {
        (body["tt"], body["bs"]) = (json!(tenths(sleep.replace_ms)), json!(ONE_BY_ONE));
    }
    body
}

/// Red for off, green for live, and a dim white without a meeting, as on the keys.
fn meeting_segments(keys: Keys, glitters: bool) -> [Value; 2] {
    let segment = |(id, key)| {
        let (rgb, brightness) = match key {
            OnOff::Off => ([255, 0, 0], 255),
            OnOff::Live => ([0, 255, 0], 255),
            OnOff::Unknown => ([255, 255, 255], 63),
        };
        match glitters {
            false => json!({"id": id, "on": true, "bri": brightness, "fx": SOLID, "col": [rgb]}),
            true => json!({"id": id, "on": true, "bri": brightness, "fx": SOLID_GLITTER, "ix": 96,
                "col": [rgb, [0, 0, 0], [255, 255, 255]]}),
        }
    };
    [(MIC, keys[0]), (CAMERA, keys[1])].map(segment)
}

/// Yellow and black ones of 4 leds that move by one every 80 ms, as on the keyboard's displays.
fn stripes_body() -> Value {
    let segment = |id| {
        json!({"id": id, "on": true, "bri": 255, "fx": CHASE, "sx": 225, "ix": 48, "pal": 0,
            "col": [[255, 170, 0], [0, 0, 0]]})
    };
    let segments = [MIC, CAMERA].map(segment);
    json!({"tt": 5, "seg": segments})
}

/// A segment of what WLED says that it shows.
fn segment(state: &Value, id: u8) -> Option<&Value> {
    state["seg"].as_array()?.iter().find(|segment| segment["id"] == id)
}

fn sparkles(state: &Value, id: u8) -> bool {
    segment(state, id).is_some_and(|segment| segment["fx"] == TWINKLE_FOX)
}

fn shows_meeting(state: &Value, keys: Keys) -> bool {
    // a strip with white leds has a fourth colour
    let rgb = |of: &Value| of["col"][0].as_array().map(|colour| colour.iter().take(3).cloned().collect::<Vec<_>>());
    meeting_segments(keys, false).iter().zip([MIC, CAMERA]).all(|(wanted, id)| {
        segment(state, id).is_some_and(|is| {
            ["on", "bri", "fx"].iter().all(|name| is[*name] == wanted[*name]) && rgb(is) == rgb(wanted)
        })
    })
}

impl Lights {
    pub fn new(hub: Arc<Worker<Heard>>, saved: PathBuf, faster: u32) -> Lights {
        let (is_asleep, now) = (saved.exists(), Instant::now());
        Lights {
            hub,
            saved,
            faster,
            at: None,
            is_asleep,
            sleep: Part::default(),
            wake_fade: SLEEP_FADE,
            layer: Part::default(),
            mouse: Part::default(),
            drag_scroll: Part::default(),
            meeting: IDLE,
            stripes: Part::default(),
            is_striped: false,
            steps: VecDeque::new(),
            uptime: None,
            is_wrong: false,
            next_look: now,
            not_before: now,
            failing: None,
            slow: None,
            started: None,
            told: Health::Unknown,
        }
    }

    pub fn run(mut self, told: Receiver<Tell>) {
        const NOTHING_TO_DO: Duration = Duration::from_secs(3600);
        loop {
            let step = self.steps.front().filter(|_| !self.is_asleep).map_or(self.next_look, |step| step.at);
            let next = step.min(self.next_look).max(self.not_before);
            let wait = self.at.as_ref().map_or(NOTHING_TO_DO, |_| next.saturating_duration_since(Instant::now()));
            match told.recv_timeout(wait) {
                Ok(tell) => {
                    self.hear(tell);
                    // whatever has come meanwhile makes this one old
                    told.try_iter().for_each(|tell| self.hear(tell));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if Instant::now() >= self.not_before {
                let result = self.work();
                self.went(result);
            }
        }
        self.leave();
    }

    fn has_stripes(&self) -> bool {
        self.stripes.shows == Some(true)
    }

    fn log(&self, level: Level, text: &str) {
        self.hub.tell(Heard::Log(level, &[Tag::Wled], text.into()));
    }

    fn hear(&mut self, tell: Tell) {
        match tell {
            Tell::Wled(at) if at == self.at => {}
            Tell::Wled(at) => {
                self.leave();
                // the next keyboard says what it shows itself
                (self.sleep, self.layer) = (Part::default(), Part::default());
                (self.mouse, self.drag_scroll) = (Part::default(), Part::default());
                (self.at, self.uptime) = (at, None);
                (self.failing, self.slow, self.started) = (None, None, None);
                self.told = Health::Unknown;
                (self.next_look, self.not_before) = (Instant::now(), Instant::now());
                self.steps = self.show_meeting_now();
            }
            Tell::Said(Signal::Layer(look)) => self.layer.set(look),
            Tell::Said(Signal::Mouse(mouse)) => self.mouse.set(mouse),
            Tell::Said(Signal::DragScroll(is_on)) => self.drag_scroll.set(is_on),
            Tell::Said(Signal::Asleep(sleep)) => self.sleep.set(Some(sleep)),
            Tell::Said(Signal::Awake { .. }) => self.sleep.set(None),
            Tell::Said(_) => {}
            Tell::Stripes(are_on) => {
                let had = self.stripes.shows == Some(true);
                self.stripes = Part { shows: Some(are_on), is_due: are_on && (!had || self.stripes.is_due) };
                if had && !are_on {
                    self.steps = self.show_meeting_in(20);
                }
            }
            Tell::Meeting(Meeting { mic, camera, .. }) => {
                let was = std::mem::replace(&mut self.meeting, [mic, camera]);
                if was != self.meeting {
                    self.steps = self.meeting_steps(was);
                }
            }
        }
    }

    fn show_meeting_now(&self) -> VecDeque<Step> {
        self.show_meeting_in(0)
    }

    /// `fade` is in tenths of a second.
    fn show_meeting_in(&self, fade: u16) -> VecDeque<Step> {
        [Step { at: Instant::now(), glitters: false, fade, shows: self.meeting }].into()
    }

    /// A meeting that starts or ends glitters first. Everything else shows at once.
    fn meeting_steps(&self, was: Keys) -> VecDeque<Step> {
        let step = |ms, glitters, fade, shows| {
            let at = Instant::now() + Duration::from_millis(ms) / self.faster;
            Step { at, glitters, fade, shows }
        };
        match (was, self.meeting) {
            (IDLE, now) if now != IDLE => [step(0, true, 8, now), step(2000, false, 8, now)].into(),
            (was, IDLE) if was != IDLE => [step(0, true, 3, was), step(1000, false, 15, IDLE)].into(),
            _ => self.show_meeting_now(),
        }
    }

    /// Everything goes to WLED once more.
    fn tell_again(&mut self) {
        self.sleep.is_due = self.is_asleep;
        self.layer.again();
        self.mouse.again();
        self.drag_scroll.again();
        self.stripes.is_due = self.has_stripes();
        self.steps = self.show_meeting_now();
    }

    fn work(&mut self) -> Result<()> {
        let Some(at) = self.at.clone() else { return Ok(()) };
        // first what it shows now, as another computer may have left it asleep
        if self.uptime.is_none() {
            self.look(&at)?;
            if Instant::now() < self.not_before {
                return Ok(());
            }
        }
        if self.sleep.is_due {
            match self.sleep.shows.flatten() {
                Some(sleep) => self.fall_asleep(&at, &sleep)?,
                None => self.wake(&at)?,
            }
            self.sleep.is_due = false;
        }
        // asleep, the sparkle has all of the strip
        if !self.is_asleep {
            self.layer.send(&at, layer_body)?;
            self.mouse.send(&at, mouse_body)?;
            self.drag_scroll.send(&at, drag_scroll_body)?;
            if self.has_stripes() {
                // the meeting shows once they're gone
                self.steps.clear();
            }
            self.is_striped |= self.has_stripes();
            self.stripes.send(&at, |_| stripes_body())?;
            while let Some(step) = self.steps.front().filter(|step| step.at <= Instant::now()) {
                let segments = meeting_segments(step.shows, step.glitters);
                at.post("/state", &json!({"tt": step.fade, "seg": segments}), ANSWER)?;
                self.steps.pop_front();
                self.is_striped = false;
            }
        }
        if Instant::now() >= self.next_look {
            self.look(&at)?;
        }
        Ok(())
    }

    fn fall_asleep(&mut self, at: &Address, sleep: &Sleep) -> Result<()> {
        self.wake_fade = tenths(sleep.wake_ms);
        // it may have started again since, and then there's nothing left to replace
        let mut body = sleep_body(&sleep.palette);
        if !self.is_asleep {
            let state = at.get("/state", ANSWER)?;
            let kept = |id| {
                let segment = segment(&state, id)?.as_object()?;
                let field = |name: &str| Some((name.to_string(), segment.get(name)?.clone()));
                Some(SLEEP_FIELDS.into_iter().filter_map(field).collect::<Map<_, _>>())
            };
            let Some(segments) = SEGMENTS.into_iter().map(kept).collect::<Option<Vec<_>>>() else {
                // waking couldn't put it back
                self.log(Level::Warning, "WLED hasn't got all the segments of the strip, so it stays awake");
                return Ok(());
            };
            write_whole(&self.saved, json!(segments).to_string().as_bytes())
                .map_err(|why| format!("couldn't save what it shows, so it stays awake: {why}"))?;
            self.is_asleep = true;
            body = fall_asleep_body(sleep);
        }
        at.post("/state", &body, ANSWER).map(|_| ())
    }

    /// Puts back what it showed before, if it still sleeps. It doesn't if its power went, or another computer woke it.
    fn wake(&mut self, at: &Address) -> Result<()> {
        if !self.is_asleep {
            return Ok(());
        }
        let state = at.get("/state", ANSWER)?;
        if SEGMENTS.into_iter().any(|id| sparkles(&state, id)) {
            let saved = fs::read(&self.saved).ok().and_then(|text| serde_json::from_slice::<Vec<Value>>(&text).ok());
            // WLED would fade a segment out as it sparkles, so the ones that were off go off at once
            let (off, on): (Vec<_>, Vec<_>) =
                saved.unwrap_or_default().into_iter().partition(|segment| segment["on"] == false);
            for (fade, segments) in [(0, off), (self.wake_fade, on)] {
                if !segments.is_empty() {
                    at.post("/state", &json!({"tt": fade, "bs": FADES, "seg": segments}), ANSWER)?;
                }
            }
        }
        fs::remove_file(&self.saved).map_err(|why| format!("couldn't delete what was saved of it: {why}"))?;
        self.is_asleep = false;
        self.tell_again();
        Ok(())
    }

    /// Whether it still shows what it was told.
    fn look(&mut self, at: &Address) -> Result<()> {
        let now = Instant::now();
        self.next_look = now + PAUSE / self.faster;
        let seen = at.get("/si", QUICK)?;
        if now.elapsed() > SLOW {
            self.slow = Some(now);
        }
        let (state, uptime) = (&seen["state"], seen["info"]["uptime"].as_u64().ok_or("it doesn't say its uptime")?);
        let Some((before, then)) = self.uptime else {
            if !self.is_asleep && SEGMENTS.into_iter().all(|id| sparkles(state, id)) {
                self.start_over(at)?;
            }
            self.uptime = Some((uptime, now));
            return Ok(());
        };
        self.uptime = Some((uptime, now));
        // both count whole seconds
        if uptime + 2 < before + now.duration_since(then).as_secs() {
            self.log(Level::Info, "WLED has started again, so it's told everything again");
            self.started = Some(now);
            self.tell_again();
            self.next_look = now;
        } else if !self.is_asleep && self.steps.is_empty() && !self.has_stripes() {
            let is_right = shows_meeting(state, self.meeting);
            if !is_right {
                self.steps = self.show_meeting_now();
                if !self.is_wrong {
                    self.log(Level::Info, "WLED showed something else for the meeting keys, so it's told again");
                }
            }
            self.is_wrong = !is_right;
        }
        Ok(())
    }

    /// The keyboard went to sleep on another computer, and it's on this one now. What the strip showed before is only on
    /// that one, so it gets the preset that WLED starts with.
    fn start_over(&mut self, at: &Address) -> Result<()> {
        self.log(Level::Info, "another computer left WLED asleep, so it shows what it starts with");
        let preset = &at.get("/cfg", ANSWER)?["def"]["ps"];
        at.post("/state", &json!({"bs": FADES, "ps": preset}), ANSWER)?;
        self.tell_again();
        // WLED takes a moment to put it there
        self.not_before = Instant::now() + PAUSE / self.faster;
        Ok(())
    }

    /// Nobody would change the meeting keys' segments any more.
    fn leave(&mut self) {
        if let Some(at) = self.at.as_ref().filter(|_| (self.meeting != IDLE || self.is_striped) && !self.is_asleep) {
            // if it can't be told now, there's no time to try again
            _ = at.post("/state", &json!({"tt": 0, "seg": meeting_segments(IDLE, false)}), QUICK);
        }
    }

    fn went(&mut self, result: Result<()>) {
        let Some(at) = self.at.clone() else { return };
        let now = Instant::now();
        let is_known = matches!(self.told, Health::Trouble(_));
        let health = match result {
            Ok(()) => {
                self.failing = None;
                self.health()
            }
            Err(why) => {
                self.not_before = now + PAUSE / self.faster;
                let since = *self.failing.get_or_insert(now);
                if is_known || now - since < HICCUP / self.faster {
                    return;
                }
                Health::Trouble(why)
            }
        };
        if health != self.told {
            self.told = health.clone();
            self.hub.tell(Heard::Lights(at, health));
        }
    }

    /// How it is while it answers.
    fn health(&self) -> Health {
        let is_lately = |at: Option<Instant>| at.is_some_and(|at| at.elapsed() < LATELY / self.faster);
        let warning = match () {
            _ if self.uptime.is_none() => return Health::Unknown,
            _ if is_lately(self.started) => "it has just started again",
            _ if self.is_asleep => "it's asleep, as the keyboard is",
            _ if is_lately(self.slow) => "it takes long to answer",
            _ => return Health::Fine,
        };
        Health::Warning(warning.into())
    }
}

/// Asks a WLED how it is, at an address that somebody typed.
pub fn test(typed: &str) -> Result<Tested> {
    let at = Address::read(typed)?;
    let asked = Instant::now();
    let seen = match at.get("/si", ANSWER) {
        Ok(seen) => seen,
        Err(why) => return Ok(Tested { health: Health::Trouble(why), words: String::new() }),
    };
    let (ms, info) = (asked.elapsed().as_millis(), &seen["info"]);
    let Some(version) = info["ver"].as_str() else {
        return Ok(Tested { health: Health::Trouble("something else than WLED answers".into()), words: String::new() });
    };
    let there = SEGMENTS.iter().filter(|id| segment(&seen["state"], **id).is_some()).count();
    let health = match () {
        _ if there < SEGMENTS.len() => Health::Warning(format!(
            "it has {there} of the {} segments of the keyboard's strip, so it won't show everything",
            SEGMENTS.len()
        )),
        _ if ms > SLOW.as_millis() => Health::Warning("it takes long to answer".into()),
        _ => Health::Fine,
    };
    let name = info["name"].as_str().map_or(String::new(), |name| format!("“{name}”, "));
    Ok(Tested { health, words: format!("{name}WLED {version}, in {ms} ms") })
}

/// What came of asking a WLED.
pub struct Tested {
    pub health: Health,
    /// what it said about itself
    pub words: String,
}

#[cfg(test)]
mod tests {
    use wire::signals::LookAnimation;

    use super::*;

    /// As the old host sent them, for the same packets.
    #[test]
    fn what_it_tells_wled() {
        let look = |animation| LayerLook { layer: 4, colour: [200, 100, 50], animation };
        let plain = json!({"tt": 0, "seg": [{"id": 1, "col": [[200, 100, 50]], "fx": 0}]});
        assert_eq!(layer_body(&look(None)), plain);
        let of = |effect, period, stagger, colour2| {
            let animation = LookAnimation { effect, period, depth: 60, stagger, colour2 };
            layer_body(&look(Some(animation)))["seg"][0].clone()
        };
        let breathe = json!({"id": 1, "col": [[200, 100, 50], [80, 40, 20]], "fx": 2, "sx": 181, "ix": 128, "pal": 0});
        assert_eq!(of(Effect::Breathe, 3000, false, None), breathe);
        assert_eq!(of(Effect::Breathe, 20_000, false, Some([1, 2, 3]))["col"][1], json!([1, 2, 3]));
        assert_eq!(of(Effect::Breathe, 20_000, false, None)["sx"], 6);
        assert_eq!(of(Effect::Breathe, 20, false, None)["sx"], 255);
        let effects = [
            (Effect::Pulse, false, 100),
            (Effect::Blink, false, 1),
            (Effect::Construction, false, 15),
            (Effect::Rainbow, true, 9),
            (Effect::Rainbow, false, 8),
        ];
        for (effect, stagger, number) in effects {
            assert_eq!(of(effect, 1000, stagger, None)["fx"], number, "{effect:?}");
        }

        assert_eq!(mouse_body(&Mouse::On), json!({"tt": 0, "seg": [{"id": 2, "on": true, "fx": 0}]}));
        let pulse = |id| json!({"tt": 0, "seg": [{"id": id, "on": true, "fx": 12, "sx": 128}]});
        assert_eq!(mouse_body(&Mouse::Toggled), pulse(2));
        assert_eq!(mouse_body(&Mouse::Off(650)), json!({"tt": 7, "seg": [{"id": 2, "on": false}]}));
        let stripes = json!({"id": 4, "on": true, "bri": 255, "fx": 37, "sx": 225, "ix": 48, "pal": 0,
            "col": [[255, 170, 0], [0, 0, 0]]});
        assert_eq!((&stripes_body()["tt"], &stripes_body()["seg"][0]), (&json!(5), &stripes));
        assert_eq!(drag_scroll_body(&true), pulse(5));
        assert_eq!(drag_scroll_body(&false), json!({"tt": 0, "seg": [{"id": 5, "on": false}]}));

        let palette = Palette { is_rainbow: false, colours: [[1, 2, 3], [4, 5, 6], [7, 8, 9]] };
        let asleep = sleep_body(&palette);
        assert_eq!((&asleep["tt"], asleep["seg"].as_array().unwrap().len()), (&json!(20), 6));
        let segment = json!({"id": 5, "on": true, "bri": 64, "col": [[1, 2, 3], [0, 0, 0], [7, 8, 9]], "fx": 80,
            "sx": 76, "ix": 32, "pal": 5, "o1": true});
        assert_eq!(asleep["seg"][5], segment);
        assert_eq!(sleep_body(&Palette { is_rainbow: true, ..palette })["seg"][0]["pal"], 11);
        let sleep = Sleep { palette, replace_ms: 10_000, wake_ms: 2000 };
        let falling = fall_asleep_body(&sleep);
        assert_eq!((&falling["tt"], &falling["bs"], &falling["seg"]), (&json!(100), &json!(1), &asleep["seg"]));
        assert_eq!(fall_asleep_body(&Sleep { replace_ms: 0, ..sleep }), asleep, "firmware before 6.4");
        assert_eq!([0, 1, 2000, 65_535].map(tenths), [20, 1, 20, 656]);

        let [mic, camera] = meeting_segments([OnOff::Off, OnOff::Live], false);
        assert_eq!(mic, json!({"id": 4, "on": true, "bri": 255, "fx": 0, "col": [[255, 0, 0]]}));
        assert_eq!(camera, json!({"id": 0, "on": true, "bri": 255, "fx": 0, "col": [[0, 255, 0]]}));
        let [idle, _] = meeting_segments(IDLE, true);
        let glitter = json!([[255, 255, 255], [0, 0, 0], [255, 255, 255]]);
        assert_eq!(idle, json!({"id": 4, "on": true, "bri": 63, "fx": 103, "ix": 96, "col": glitter}));
    }

    #[test]
    fn whether_it_shows_the_meeting() {
        let keys = [OnOff::Live, OnOff::Off];
        let [mic, mut camera] = meeting_segments(keys, false);
        assert!(shows_meeting(&json!({"seg": [camera, mic]}), keys));
        assert!(!shows_meeting(&json!({"seg": [camera, mic]}), IDLE));
        assert!(!shows_meeting(&json!({"seg": [mic]}), keys));
        // with white leds, and what else WLED says about it
        camera["col"] = json!([[255, 0, 0, 0], [0, 0, 0, 0]]);
        camera["sx"] = json!(128);
        assert!(shows_meeting(&json!({"seg": [camera, mic]}), keys));
        camera["bri"] = json!(10);
        assert!(!shows_meeting(&json!({"seg": [camera, mic]}), keys));
    }
}
