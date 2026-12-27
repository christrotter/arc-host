use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use engine::{Engine, Event, Host, Limits, Loaded, NotSaved, Saved, Stage, Status, Timing};
use model::{Front, Os};
use serde_json::{Value, json};
use sim::{Bench, Keyboard, Pedals, Place, Times, made_up};
use wire::files::Change;
use wire::layer_cells::Cells;
use wire::layer_files::{FileKind, KEYCODES, SETUP, layer_file, listed, parts};
use wire::memory::Memory;
use wire::push::Push;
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
    let until = Instant::now() + Duration::from_secs(30);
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
        // the first time, its setup moves to other files
        let has_files = || bench.keyboard(keyboard, |keyboard| !keyboard.has_layer_files() || keyboard.in_use().is_some());
        wait_until("it has its files", || !bench.is_plugged_in(keyboard) || has_files());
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
        let front = Front { bundle_id: Some(bundle_id.into()), exe: None, name: None, site: site.map(String::from) };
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

/// A made-up keyboard with the firmware that these tests are for.
fn keyboard(number: u8) -> Keyboard {
    if HAS_LAYER_FILES { made_up::new_keyboard(number, times()) } else { made_up::keyboard(number, times()) }
}

/// The pedals that go with it: with firmware 2.0 for a keyboard with 6.0.
fn pedals() -> Pedals {
    if HAS_LAYER_FILES { made_up::new_pedals(times()) } else { made_up::pedals(times()) }
}

/// A bench with one keyboard on it that isn't plugged in.
fn bench() -> (Bench, Place) {
    let bench = Bench::default();
    let keyboard = bench.add_keyboard(keyboard(1));
    (bench, keyboard)
}

/// What a keyboard has in the files that its setup is in, without `layers.bin`.
type Texts = BTreeMap<String, String>;

fn texts(bench: &Bench, keyboard: Place) -> Texts {
    let is_one = |name: &str| match HAS_LAYER_FILES {
        true => name.starts_with("l-") || [SETUP, KEYCODES].contains(&name),
        false => ["layers.json", "profiles.json"].contains(&name),
    };
    bench.keyboard(keyboard, |keyboard| {
        let text = |name: &str| String::from_utf8_lossy(&keyboard.storage().get(name).unwrap().bytes).into_owned();
        keyboard.storage().names().filter(|name| is_one(name)).map(|name| (name.to_string(), text(name))).collect()
    })
}

/// The file that a layer is in.
fn file(layer: &str) -> String {
    match HAS_LAYER_FILES {
        true => layer_file(layer),
        false => if layer.starts_with('_') { "layers.json" } else { "profiles.json" }.into(),
    }
}

/// The first of a setup's files that says what counts.
fn first_file() -> &'static str {
    if HAS_LAYER_FILES { SETUP } else { "layers.json" }
}

/// What a keyboard shows of its own layers.
#[derive(Clone, Debug, PartialEq)]
enum Shown {
    Older(Memory),
    Each(Vec<Cells>),
}

fn shown(bench: &Bench, keyboard: Place) -> Shown {
    bench.keyboard(keyboard, |keyboard| {
        if !HAS_LAYER_FILES {
            return Shown::Older(keyboard.shown().clone());
        }
        let mut layers = keyboard.cells();
        layers.remove(keyboard.firmware.board.app_place().unwrap() as usize);
        Shown::Each(layers)
    })
}

/// The label of the app layer that a keyboard has, which is how these tests tell them apart. `None` without one.
fn app_label(bench: &Bench, keyboard: Place) -> Option<String> {
    let push = |push: &Push| (*push != Push::default()).then(|| push.label.to_vec());
    let label = bench.keyboard(keyboard, |keyboard| {
        if !HAS_LAYER_FILES {
            return push(keyboard.app_layer());
        }
        let cells = &keyboard.cells()[keyboard.firmware.board.app_place().unwrap() as usize];
        // 7 is a label's kind
        let label = cells.iter().filter(|cell| cell[1] == 7).flat_map(|cell| cell[4..].to_vec());
        (!cells.is_empty()).then(|| label.collect())
    });
    label.map(|label| String::from_utf8_lossy(&label).trim_end_matches('\0').to_string())
}

/// Waits until a keyboard shows what its files say, on both halves and with nothing left over from a save.
#[track_caller]
fn wait_until_settled(bench: &Bench, keyboard: Place) {
    let has_all = || {
        bench.keyboard(keyboard, |keyboard| {
            let crc = keyboard.storage().get(first_file()).map(|file| file.crc);
            let is_in_use = crc.is_some() && keyboard.in_use() == crc;
            // what's left of a save that was cut off is an earlier version of a file, or a later one
            let is_left = |name: &str| {
                let list = &keyboard.storage().get(SETUP).unwrap().bytes;
                let crc = listed(parts(FileKind::Setup, list).unwrap().1, name);
                name.starts_with("l-") && crc.is_some_and(|crc| crc != keyboard.storage().get(name).unwrap().crc)
            };
            let has_left = HAS_LAYER_FILES && is_in_use && keyboard.storage().names().any(is_left);
            let has_note = keyboard.storage().get("arc-save.json").is_some();
            is_in_use && keyboard.live_edits() == 0 && !has_note && !has_left
        })
    };
    // an edit that was never saved can be there for a moment more
    let is_right = || !HAS_LAYER_FILES || shown(bench, keyboard) == saves::by_files(bench, keyboard);
    wait_until("the keyboard has everything from its files", || has_all() && is_right());
    assert_eq!(shown(bench, keyboard), saves::by_files(bench, keyboard));
}
