//! The engine on pretend boards, 50 times as fast as on real ones.

mod boards;
mod install;
mod other_half;
mod saves;
mod settings;
mod talk;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use engine::{Engine, Event, Host, Limits, Loaded, NotSaved, Saved, Stage, Status, Timing};
use model::{Front, Os};
use serde_json::{Value, json};
use sim::{Bench, Place, Times, made_up};
use wire::files::Change;
use wire::packet::crc32;
use wire::signals::Time;

const FAST: u32 = 50;

/// A computer that boards can be plugged into, with the engine on it.
struct Machine {
    engine: Engine,
    /// for [`Bench::plug`]
    number: usize,
    host: Arc<Ears>,
    folder: PathBuf,
}

/// Remembers what the engine says.
#[derive(Default)]
struct Ears(Mutex<Vec<Event>>);

impl Host for Ears {
    fn time(&self) -> Time {
        Time { year: 2026, month: 12, day: 25, weekday: 5, hour: 9, minute: 30, second: 15 }
    }

    fn os(&self) -> Os {
        Os::MacOs
    }

    fn name(&self) -> String {
        "testmac".into()
    }

    fn hear(&self, event: Event) {
        self.0.lock().unwrap().push(event);
    }
}

/// Waits for something that has to happen soon. It takes far less than this, but the computer can be busy.
#[track_caller]
fn wait_until(what: &str, mut is_so: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(8);
    while !is_so() {
        assert!(Instant::now() < until, "this never happened: {what}");
        sleep(Duration::from_millis(1));
    }
}

impl Machine {
    fn new(bench: &Bench) -> Machine {
        Machine::with(bench, Timing::faster(FAST), Limits::default())
    }

    fn with(bench: &Bench, timing: Timing, limits: Limits) -> Machine {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("arc-host-engine-{}-{number}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        let (computer, host) = (bench.add_computer(), Arc::new(Ears::default()));
        let number = computer.number();
        let engine = Engine::start(computer, host.clone(), timing, folder.clone(), limits);
        Machine { engine, number, host, folder }
    }

    fn status(&self, id: &str) -> Option<Status> {
        self.engine.boards().into_iter().find(|status| status.id.as_deref() == Some(id))
    }

    /// Plugs a keyboard in and waits until its setup is there.
    #[track_caller]
    fn plug(&self, bench: &Bench, keyboard: Place) -> String {
        bench.plug(keyboard, self.number);
        self.wait_for(bench, keyboard)
    }

    #[track_caller]
    fn wait_for(&self, bench: &Bench, keyboard: Place) -> String {
        let id = bench.keyboard(keyboard, |keyboard| keyboard.id());
        wait_until("the keyboard is ready", || self.status(&id).is_some_and(|status| status.stage == Stage::Ready));
        id
    }

    #[track_caller]
    fn wait_until_gone(&self) {
        wait_until("the computer sees that nothing's plugged in", || self.engine.boards().is_empty());
    }

    fn setup(&self, id: &str) -> Arc<Loaded> {
        self.engine.setup(id).expect("the keyboard is there")
    }

    fn save(&self, id: &str, changes: &[Value]) -> Result<Saved, NotSaved> {
        self.engine.save(id, changes.iter().map(|change| Change::read(change).unwrap()).collect())
    }

    /// What a part's key does, as the app would show it.
    fn key(&self, id: &str, layer: &str, part: &str) -> Value {
        let setup = self.setup(id).json(None);
        let layer = setup["layers"].as_array().unwrap().iter().find(|other| other["name"] == layer).unwrap();
        layer["parts"][part]["key"].clone()
    }

    /// A change to that, as the app sends it.
    fn change(&self, id: &str, layer: &str, part: &str, now: &str) -> Value {
        json!({"layer": layer, "part": part, "field": "key", "was": self.key(id, layer, part), "now": now})
    }

    /// Something else comes to be in front.
    fn front(&self, bundle_id: &str, site: Option<&str>) {
        let front = Front { bundle_id: Some(bundle_id.into()), name: None, site: site.map(String::from) };
        self.engine.set_front(front, Instant::now());
    }

    fn events(&self) -> Vec<Event> {
        self.host.0.lock().unwrap().clone()
    }

    fn logged(&self) -> Vec<String> {
        let text = |event: Event| if let Event::Log { text, .. } = event { Some(text) } else { None };
        self.events().into_iter().filter_map(text).collect()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        self.engine.stop();
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn times() -> Times {
    Times::faster(FAST)
}

/// A bench with one keyboard on it that isn't plugged in.
fn bench() -> (Bench, Place) {
    let bench = Bench::default();
    let keyboard = bench.add_keyboard(made_up::keyboard(1, times()));
    (bench, keyboard)
}

/// What a keyboard has in its files, without `layers.bin`.
type Texts = BTreeMap<&'static str, String>;

fn texts(bench: &Bench, keyboard: Place) -> Texts {
    bench.keyboard(keyboard, |keyboard| {
        let text = |name| keyboard.storage().text(name).map(|text| (name, text.to_string()));
        ["layers.json", "profiles.json"].into_iter().filter_map(text).collect()
    })
}

/// Waits until a keyboard shows what its files say, on both halves and with nothing left over from a save.
#[track_caller]
fn wait_until_settled(bench: &Bench, keyboard: Place) {
    wait_until("the keyboard has everything from its files", || {
        bench.keyboard(keyboard, |keyboard| {
            let crc = keyboard.storage().text("layers.json").map(|text| crc32(text.as_bytes()));
            keyboard.live_edits() == 0 && keyboard.in_use() == crc && keyboard.storage().get("arc-save.json").is_none()
        })
    });
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.shown().clone()), saves::by_files(bench, keyboard));
}
