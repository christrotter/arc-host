//! The service, for the page. What it says goes on to the page, and the connection for that is made again whenever it's
//! lost. Each question has a connection of its own, so a save doesn't keep the others waiting.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use client::{Client, Heard, error};
use serde_json::{Value, json};

/// Between two tries to reach the service.
const AGAIN: Duration = Duration::from_millis(300);

/// What couldn't be told the service yet.
static NOTES: Mutex<Vec<Value>> = Mutex::new(Vec::new());
const MOST_NOTES: usize = 50;

pub enum Told {
    Heard(Heard),
    /// a page has just been loaded, and has to hear how things are
    Again,
}

/// Follows what the service says, for as long as the app runs.
pub struct Follower(Mutex<Sender<Told>>);

impl Follower {
    pub fn again(&self) {
        _ = self.0.lock().unwrap_or_else(PoisonError::into_inner).send(Told::Again);
    }
}

/// How many questions haven't been answered yet.
static OPEN: AtomicUsize = AtomicUsize::new(0);

pub fn ask(request: Value) -> Result<Value, Value> {
    OPEN.fetch_add(1, Ordering::Relaxed);
    let service = Client::connect().map_err(|_| error("the service isn't running"));
    let answer = service.and_then(|mut service| service.ask(request));
    OPEN.fetch_sub(1, Ordering::Relaxed);
    answer
}

/// Waits until every question has its answer, but not for longer than this.
pub fn wait_for_answers(most: Duration) {
    let end = Instant::now() + most;
    while OPEN.load(Ordering::Relaxed) > 0 && Instant::now() < end {
        thread::sleep(Duration::from_millis(20));
    }
}

/// Waits until the service answers, or until it no longer does. A save that it finishes first takes a few seconds.
pub fn wait_until(is_running: bool) -> Result<(), String> {
    const MOST: Duration = Duration::from_secs(20);
    let end = Instant::now() + MOST;
    while Client::connect().is_ok() != is_running {
        if Instant::now() > end {
            return Err(if is_running { "the service didn't start" } else { "the service hasn't stopped yet" }.into());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Puts something that went wrong in the service's log, once it's there.
pub fn note(text: String) {
    send_note(json!({"do": "note", "level": "error", "text": text}));
}

/// The same for something that's as it should be.
pub fn note_info(text: String) {
    send_note(json!({"do": "note", "level": "info", "text": text}));
}

fn send_note(note: Value) {
    if ask(note.clone()).is_err() {
        let mut notes = NOTES.lock().unwrap_or_else(PoisonError::into_inner);
        if notes.len() < MOST_NOTES {
            notes.push(note);
        }
    }
}

/// Tells `say` everything that the service says, from `here` with how things are to `gone`.
pub fn follow(say: impl Fn(Value) + Send + 'static) -> Follower {
    let (tell, told) = channel();
    let follower = Follower(Mutex::new(tell.clone()));
    thread::spawn(move || {
        let mut is_told = false;
        loop {
            let watch = Client::connect().map_err(error).and_then(|service| service.watch(tell.clone(), Told::Heard));
            if let Ok(status) = watch {
                std::mem::take(&mut *NOTES.lock().unwrap_or_else(PoisonError::into_inner))
                    .into_iter()
                    .for_each(send_note);
                say(json!({"event": "here", "status": status}));
                pass_on(&told, &say);
                is_told = false;
            }
            if !is_told {
                say(json!({"event": "gone"}));
                is_told = true;
            }
            if let Ok(Told::Again) = told.recv_timeout(AGAIN) {
                is_told = false;
            }
        }
    });
    follower
}

/// Until the service is gone.
fn pass_on(told: &Receiver<Told>, say: &impl Fn(Value)) {
    for told in told {
        match told {
            // each second of the keyboard's, which the page has no use for yet
            Told::Heard(Heard::Event(event, _)) if event["event"] == "telemetry" => {}
            Told::Heard(Heard::Event(event, _)) => say(event),
            Told::Heard(Heard::Closed) => return,
            Told::Again => {
                if let Ok(status) = ask(json!({"do": "status"})) {
                    say(json!({"event": "here", "status": status}));
                }
            }
        }
    }
}
