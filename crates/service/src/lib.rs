//! The background program: the engine, what goes with it on this computer, and the API that the app and the command line
//! use. `docs/service.md` describes it.

mod api;
mod as_json;
mod bare;
mod building;
mod computer;
mod copies;
mod days;
mod files;
mod firmware;
mod front;
mod http;
mod hub;
mod lights;
mod log;
mod meetings;
mod motion;
pub mod old_host;
mod page;
mod scans;
mod settings;
mod trackball;
mod wear;
mod worker;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::mem::Discriminant;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub use computer::{Allowed, App, Computer, May, ThisComputer};
use engine::usb::Usb;
use engine::{Engine, Event, Host, Level, Limits, Order, Status, Tag, Timing};
pub use log::written_at_second;
use model::{Front, Os};
use serde_json::{Value, json};
use wire::ident::Product;
use wire::signals::{Meeting, Palette, Signal, Time, Volume};

use crate::api::Api;
use crate::bare::Bare;
use crate::building::Building;
use crate::days::Days;
use crate::firmware::{Asked, Ended};
use crate::http::Address;
use crate::hub::Heard;
use crate::lights::{Health, Lights};
use crate::log::Log;
use crate::meetings::Meetings;
use crate::scans::Scans;
use crate::settings::Settings;
use crate::trackball::Trackballs;
use crate::worker::{Worker, lock};

/// The most events that wait for an app that doesn't read them. After that it isn't told any more.
const EVENTS: usize = 1000;

pub struct Config {
    pub data: PathBuf,
    pub logs: PathBuf,
    /// the program for the meeting keys
    pub meeting_helper: PathBuf,
    /// the program that writes a chip with nothing on it, if it's installed
    pub dfu_util: Option<PathBuf>,
    /// the only boards to use, by their USB serials, even while the old host has the others
    pub only: Option<Vec<String>>,
    pub timing: Timing,
    /// how many times as fast everything else goes, for tests
    pub faster: u32,
}

pub struct Service {
    parts: Arc<Parts>,
    api: Api,
    apps: Worker<(App, Instant)>,
    /// held for as long as it runs
    _lock: File,
}

/// What the service's threads share.
struct Parts {
    computer: Arc<dyn Computer>,
    engine: Engine,
    hub: Arc<Worker<Heard>>,
    lights: Worker<lights::Tell>,
    meetings: Meetings,
    /// told which keyboard's setup to copy
    copies: Worker<String>,
    installs: Worker<Order>,
    building: Mutex<Building>,
    bare: Mutex<Bare>,
    dfu_util: Option<PathBuf>,
    settings: Settings,
    trackballs: Trackballs,
    scans: Scans,
    data: PathBuf,
    log: Log,
    logs: PathBuf,
    only: Option<Vec<String>>,
    /// as in [`Config`]
    faster: u32,
    /// of the app that this is in
    build: Option<String>,
    now: Mutex<Now>,
    /// the apps that hear everything. `None` once the service stops
    watchers: Mutex<Option<Vec<SyncSender<Arc<str>>>>>,
}

/// How things are, for an app that asks.
#[derive(Default)]
struct Now {
    front: Front,
    /// what was in front, the last first. It's only kept here
    recent: Vec<Front>,
    /// the keyboards' own colours, by their ids
    palettes: BTreeMap<String, Palette>,
    /// those whose demo runs
    demos: BTreeSet<String>,
    /// which one was asked for last, by the keyboard's id
    demos_asked: BTreeMap<String, &'static str>,
    /// the last of each kind that a keyboard said, while that's logged
    said: HashMap<(String, Discriminant<Signal>), Signal>,
    meeting: Meeting,
    wled: Option<Address>,
    wled_health: Health,
    copies_trouble: Option<String>,
    /// why the last thing about the trackballs couldn't be kept, if it couldn't
    trackball_trouble: Option<String>,
    /// why the last minute of a keyboard couldn't be kept, if it couldn't
    scans_trouble: Option<String>,
    /// the same for the days' counts
    days_trouble: Option<String>,
    /// the keyboards that sleep
    asleep: BTreeSet<String>,
    /// today's date when it was last looked at
    today: String,
    install_ended: Option<Ended>,
    /// what was installed last on each board, which can be in its bootloader now
    installs: Vec<Asked>,
}

/// The engine's way to the rest.
struct ForEngine {
    computer: Arc<dyn Computer>,
    hub: Arc<Worker<Heard>>,
}

impl Host for ForEngine {
    fn time(&self) -> Time {
        self.computer.time()
    }

    fn os(&self) -> Os {
        self.computer.os()
    }

    fn name(&self) -> String {
        self.computer.name()
    }

    fn hear(&self, event: Event) {
        self.hub.tell(Heard::Engine(event));
    }
}

impl Parts {
    /// Tells every app that watches. One that doesn't keep up isn't told any more, and finds its connection closed.
    fn tell(&self, event: &str, mut what: Value) {
        what["event"] = json!(event);
        let line: Arc<str> = what.to_string().into();
        if let Some(watchers) = &mut *lock(&self.watchers) {
            watchers.retain(|watcher| watcher.try_send(line.clone()).is_ok());
        }
    }

    fn watch(&self) -> Receiver<Arc<str>> {
        let (watcher, events) = sync_channel(EVENTS);
        if let Some(watchers) = &mut *lock(&self.watchers) {
            watchers.push(watcher);
        }
        events
    }

    /// They're what the user has set just now, or before.
    fn use_settings(&self) {
        self.log.limit(self.settings.log_space());
        self.note_scans(self.scans.limit(self.settings.metrics_space()));
        self.engine.boards().into_iter().filter_map(|board| board.id).for_each(|board| self.copies.tell(board));
        self.tell("settings", json!({"settings": self.settings.json()}));
        // the reminder may have changed
        self.tell("boards", self.boards());
    }

    fn boards(&self) -> Value {
        let statuses = self.engine.boards();
        let (today, reminder) = (trackball::date(self.computer.time()), self.settings.trackball_days());
        let now = lock(&self.now);
        let board = |status: &Status| {
            let mut board = as_json::board(status);
            board["palette"] = json!(status.id.as_ref().and_then(|id| now.palettes.get(id)).map(as_json::palette));
            let keyboard = status.id.as_ref().filter(|_| status.product == Product::Keyboard);
            board["trackballsDue"] = json!(keyboard.map(|id| self.trackballs.due(id, &today, reminder)));
            let demo = status.id.as_ref().filter(|id| now.demos.contains(*id));
            board["demo"] = json!(demo.map(|id| now.demos_asked.get(id).copied().unwrap_or("animations")));
            board
        };
        let boards: Vec<_> = statuses.iter().map(board).collect();
        json!({"boards": boards, "away": self.engine.away(), "picked": self.engine.picked(), "inBootloader": self.engine.has_pedal_in_bootloader()})
    }

    /// The apps and sites that were in front, to choose one from.
    fn recent(&self) -> Value {
        json!({"recent": lock(&self.now).recent.iter().map(as_json::front).collect::<Vec<_>>()})
    }

    fn wled(&self) -> Value {
        let now = lock(&self.now);
        let mut out = as_json::wled(&now.wled_health);
        out["address"] = json!(now.wled.as_ref().map(Address::host));
        out
    }

    fn status(&self) -> Value {
        let mut out = self.boards();
        let products = [Product::Keyboard, Product::Pedals]
            .map(|product| json!({"product": as_json::product(product), "name": view::names(product).0}));
        let more = json!({
            "version": env!("CARGO_PKG_VERSION"),
            "build": self.build,
            "settings": self.settings.json(),
            "wled": self.wled(),
            "allowed": {
                "site": as_json::allowed(self.computer.allows(May::ReadSite)),
                "control": as_json::allowed(self.computer.allows(May::Control)),
            },
            // what a board can be, also without one
            "products": products,
            "install": self.install_json(),
            "building": lock(&self.building).json(),
            "bare": lock(&self.bare).json(),
            "logs": self.logs,
            "browser": self.computer.browser(),
        });
        let now = lock(&self.now);
        let last = json!({
            "front": as_json::front(&now.front),
            "meeting": as_json::meeting(now.meeting),
            "copies": {"trouble": now.copies_trouble},
        });
        for part in [more, last] {
            let Value::Object(part) = part else { unreachable!("they're objects") };
            out.as_object_mut().expect("it's one too").extend(part);
        }
        out
    }
}

/// For a failure that ends the program: the last line in the log.
pub fn log_failure(logs: &Path, text: &str) {
    Log::new(logs.into(), settings::MOST_LOGS).write(
        Level::Error,
        &[Tag::Service],
        None,
        text,
        &[("isFatal", json!(true))],
    );
}

impl Service {
    /// Why it can't start is for the user.
    pub fn start(usb: impl Usb + 'static, computer: Arc<dyn Computer>, config: Config) -> Result<Service, String> {
        let Config { data, logs, meeting_helper, dfu_util, only, timing, faster } = config;
        let failed = |why: std::io::Error| format!("couldn't use {}: {why}", data.display());
        fs::create_dir_all(&data).map_err(failed)?;
        let only_one = File::create(data.join("service.lock")).map_err(failed)?;
        // the one before may still be ending
        let until = Instant::now() + Duration::from_secs(5) / faster;
        while only_one.try_lock().is_err() {
            if Instant::now() > until {
                return Err("it's running already".into());
            }
            sleep(Duration::from_millis(10));
        }

        let (hub, heard) = Worker::new();
        let hub = Arc::new(hub);
        let away = only.is_none() && computer.is_old_host_running();
        let host = ForEngine { computer: computer.clone(), hub: hub.clone() };
        let limits = Limits { away: away.then(|| old_host::HAS_THE_BOARDS.into()), only: only.clone() };
        let ((lights, for_lights), (copies, to_copy)) = (Worker::new(), Worker::new());
        let (installs, orders) = Worker::new();
        let strip = Lights::new(hub.clone(), data.join("wled-awake.json"), faster);
        lights.run("lights", move || strip.run(for_lights));
        let settings = Settings::open(data.join("settings.json"));
        let ahead = trackball::ahead(computer.time());
        let parts = Arc::new(Parts {
            engine: Engine::start(usb, Arc::new(host), timing, data.clone(), limits),
            computer,
            lights,
            meetings: Meetings::start(meeting_helper, hub.clone(), faster),
            copies,
            installs,
            building: Mutex::default(),
            bare: Mutex::default(),
            dfu_util,
            trackballs: Trackballs::new(data.join("trackball"), faster),
            scans: Scans::new(&data, settings.metrics_space()),
            data: data.clone(),
            log: Log::new(logs.clone(), settings.log_space()).counting(data.join("days.jsonl"), ahead),
            settings,
            logs,
            only,
            faster,
            build: os::update::build(),
            now: Mutex::default(),
            watchers: Mutex::new(Some(Vec::new())),
            hub,
        });
        let started = format!("the service {} has started", env!("CARGO_PKG_VERSION"));
        parts.log.write(Level::Info, &[Tag::Service], None, &started, &[("away", json!(parts.engine.away()))]);

        let (apps, new_apps) = Worker::new();
        let [for_hub, for_copies, for_front, for_installs] = [(); 4].map(|()| parts.clone());
        parts.hub.run("hub", move || hub::run(&for_hub, heard));
        parts.copies.run("copies", move || copies::run(&for_copies, to_copy));
        parts.installs.run("install", move || firmware::run(&for_installs, orders));
        apps.run("front", move || front::run(&for_front, &new_apps));
        parts.use_settings();
        let api = Api::start(parts.clone(), data.join(os::SOCKET)).map_err(failed)?;
        Ok(Service { parts, api, apps, _lock: only_one })
    }

    /// This app is in front now.
    pub fn front(&self, app: App, since: Instant) {
        self.apps.tell((app, since));
    }

    /// The computer is this loud now. `None` if what it plays on has no volume of its own.
    pub fn volume(&self, volume: Option<Volume>) {
        self.parts.engine.set_volume(volume);
    }

    /// Finishes a save that's under way and leaves the boards and WLED as they are without a computer.
    pub fn stop(&self) {
        self.apps.stop();
        self.parts.stop_building();
        self.parts.stop_bare();
        self.parts.engine.stop();
        self.parts.installs.stop();
        self.parts.meetings.stop();
        self.parts.lights.stop();
        self.parts.copies.stop();
        *lock(&self.parts.watchers) = None;
        self.api.stop();
        self.parts.log.write(Level::Info, &[Tag::Service], None, "the service has stopped", &[]);
        self.parts.hub.stop();
        // nothing more is heard now
        let result = self.parts.trackballs.finish(&trackball::date(self.parts.computer.time()));
        self.parts.note_trackballs(result);
        self.parts.note_days(self.parts.log.days().map_or(Ok(()), Days::finish));
    }
}
