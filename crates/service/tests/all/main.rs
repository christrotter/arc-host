//! The service on pretend boards, a pretend computer and a pretend WLED, 50 times as fast as for real. Each test asks it
//! over its socket, as the app does.

mod api;
mod computer;
mod devices;
mod firmware;
mod layer_files;
mod lights;
mod page;
mod trackball;
mod wled;

use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::sleep;
use std::time::{Duration, Instant};

use engine::Timing;
use model::Os;
use os::Connection;
use serde_json::{Value, json};
use service::{Allowed, App, Computer, Config, May, Service};
use sim::{Bench, Place, Times, made_up};
use wire::signals::Time;

use crate::wled::Wled;

const FAST: u32 = 50;
const BROWSER: &str = "com.example.browser";

/// What a test decides about the computer, and what the service did with it.
#[derive(Default)]
struct State {
    site: Option<String>,
    may_read: bool,
    /// how often the site was read
    reads: u32,
    is_old_host_running: bool,
    screensavers: u32,
}

#[derive(Clone, Default)]
struct Pretend(Arc<Mutex<State>>);

impl Pretend {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }
}

impl Computer for Pretend {
    fn os(&self) -> Os {
        Os::MacOs
    }

    fn name(&self) -> String {
        "testmac".into()
    }

    fn time(&self) -> Time {
        Time { year: 2026, month: 12, day: 25, weekday: 5, hour: 9, minute: 30, second: 15 }
    }

    fn browser(&self) -> &'static str {
        BROWSER
    }

    fn site(&self) -> Option<String> {
        let mut state = self.state();
        state.reads += 1;
        state.site.clone()
    }

    fn allows(&self, _: May) -> Allowed {
        if self.state().may_read { Allowed::Yes } else { Allowed::NotAsked }
    }

    fn ask(&self, what: May) -> Allowed {
        self.state().may_read = true;
        self.allows(what)
    }

    fn is_old_host_running(&self) -> bool {
        self.state().is_old_host_running
    }

    fn start_screensaver(&self) -> io::Result<()> {
        self.state().screensavers += 1;
        Ok(())
    }

    fn find_wled(&self) -> io::Result<Vec<String>> {
        Ok(vec!["wled-desk.local".into(), "wled-shelf.local".into()])
    }
}

/// A computer with the service on it.
struct Machine {
    service: Option<Service>,
    /// for [`Bench::plug`]
    number: usize,
    computer: Pretend,
    folder: PathBuf,
    client: Mutex<Client>,
}

/// An app's connection to the service.
struct Client {
    out: Connection,
    lines: BufReader<Connection>,
}

impl Client {
    fn new(socket: &Path) -> Client {
        let out = Connection::to(socket).unwrap();
        Client { lines: BufReader::new(out.try_clone().unwrap()), out }
    }

    fn send(&mut self, line: &str) {
        self.out.write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    /// `None` once the service has closed it.
    fn next(&mut self) -> Option<Value> {
        let mut line = String::new();
        self.lines.read_line(&mut line).ok().filter(|size| *size > 0)?;
        Some(serde_json::from_str(&line).unwrap())
    }

    fn ask(&mut self, request: Value) -> Value {
        self.send(&request.to_string());
        self.next().unwrap()
    }

    /// The next event of this kind.
    fn hear(&mut self, event: &str) -> Value {
        loop {
            let next = self.next().expect("the service still talks");
            if next["event"] == event {
                return next;
            }
        }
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

/// A folder of its own for each.
fn new_folder() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    // short, as a socket's path can't be long
    let folder = std::env::temp_dir().join(format!("arc-{}-{number}", std::process::id()));
    _ = std::fs::remove_dir_all(&folder);
    folder
}

impl Machine {
    fn new(bench: &Bench) -> Machine {
        Machine::with(bench, Pretend::default(), |_| {})
    }

    fn with(bench: &Bench, computer: Pretend, change: impl FnOnce(&mut Config)) -> Machine {
        let folder = new_folder();
        let mut config = Config {
            data: folder.join("data"),
            logs: folder.join("logs"),
            meeting_helper: folder.join("no-helper"),
            dfu_util: Some(folder.join("firmware/dfu-util")),
            only: None,
            timing: Timing::faster(FAST),
            faster: FAST,
        };
        change(&mut config);
        let socket = config.data.join(os::SOCKET);
        let usb = bench.add_computer();
        let number = usb.number();
        let service = Service::start(usb, Arc::new(computer.clone()), config).unwrap();
        let client = Mutex::new(Client::new(&socket));
        Machine { service: Some(service), number, computer, folder, client }
    }

    fn client(&self) -> Client {
        Client::new(&self.folder.join("data").join(os::SOCKET))
    }

    /// What the service answers.
    fn ask(&self, request: Value) -> Value {
        self.client.lock().unwrap().ask(request)
    }

    #[track_caller]
    fn ok(&self, request: Value) -> Value {
        let mut answer = self.ask(request);
        assert!(answer.get("error").is_none(), "{answer}");
        answer["ok"].take()
    }

    fn status(&self) -> Value {
        self.ok(json!({"do": "status"}))
    }

    /// The board with this id, as the service has it.
    fn board(&self, id: &str) -> Value {
        let boards = self.status()["boards"].take();
        boards.as_array().unwrap().iter().find(|board| board["id"] == id).cloned().unwrap_or_default()
    }

    /// Plugs a keyboard in and waits until its setup is there.
    #[track_caller]
    fn plug(&self, bench: &Bench, keyboard: Place) -> String {
        bench.plug(keyboard, self.number);
        let id = bench.keyboard(keyboard, |keyboard| keyboard.id());
        wait_until("the keyboard is ready", || self.board(&id)["stage"] == "ready");
        id
    }

    /// Something else comes to be in front.
    fn front(&self, bundle_id: &str) {
        let app = App { bundle_id: Some(bundle_id.into()), name: None };
        self.service.as_ref().unwrap().front(app, Instant::now());
    }

    fn log(&self) -> Vec<Value> {
        let text = std::fs::read_to_string(self.folder.join("logs/service.jsonl")).unwrap();
        text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }

    fn has_logged(&self, text: &str) -> usize {
        self.log().iter().filter(|line| line["text"].as_str().unwrap().contains(text)).count()
    }

    fn stop(&mut self) {
        if let Some(service) = self.service.take() {
            service.stop();
        }
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        self.stop();
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// A bench with one keyboard on it that isn't plugged in.
fn bench() -> (Bench, Place) {
    let bench = Bench::default();
    let keyboard = bench.add_keyboard(made_up::keyboard(1, Times::faster(FAST)));
    (bench, keyboard)
}

/// The same with a WLED that the keyboard knows of.
fn bench_with_wled() -> (Bench, Place, Wled) {
    let (bench, keyboard) = bench();
    let wled = Wled::start();
    let settings = json!({"apiEndpoint": wled.address()}).to_string();
    bench.keyboard(keyboard, |keyboard| {
        keyboard.storage_mut().put("qmk-hid-host.json", settings.into_bytes(), 1, b"madeup");
    });
    (bench, keyboard, wled)
}
