//! The meeting keys. A small program, the helper, finds the meeting that's on on this computer, says how its microphone
//! and camera are, and works them. It's started again if it ends, which it does by itself once it's allowed more.
//!
//! It says `state <app> <microphone> <camera>` in [`Meeting`]'s numbers and `log <text>`, and hears `mic` and `cam`.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use engine::{Level, Tag};
use wire::signals::{Meeting, MeetingKey, OnOff};

use crate::hub::Heard;
use crate::worker::{Worker, lock};

/// Before it's started again.
const PAUSE: Duration = Duration::from_secs(5);

pub struct Meetings {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    /// the keys are to work
    is_on: bool,
    is_over: bool,
    /// it never runs while the keys are off
    helper: Option<Child>,
}

struct Runner {
    path: PathBuf,
    hub: Arc<Worker<Heard>>,
    shared: Arc<Shared>,
    pause: Duration,
    said: Meeting,
}

impl Meetings {
    pub fn start(path: PathBuf, hub: Arc<Worker<Heard>>, faster: u32) -> Meetings {
        let shared = Arc::new(Shared::default());
        let runner = Runner { path, hub, shared: shared.clone(), pause: PAUSE / faster, said: Meeting::default() };
        let thread = thread::Builder::new().name("meetings".into()).spawn(move || runner.run());
        Meetings { shared, thread: Mutex::new(Some(thread.expect("the OS has room for a thread"))) }
    }

    pub fn set(&self, is_on: bool) {
        self.change(|state| state.is_on = is_on);
    }

    pub fn stop(&self) {
        self.change(|state| (state.is_on, state.is_over) = (false, true));
        if let Some(thread) = lock(&self.thread).take() {
            _ = thread.join();
        }
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        let mut state = lock(&self.shared.state);
        change(&mut state);
        if let State { is_on: false, helper: Some(helper), .. } = &mut *state {
            // it has nothing to finish
            _ = helper.kill();
        }
        self.shared.changed.notify_all();
    }

    pub fn press(&self, key: MeetingKey) {
        let word = match key {
            MeetingKey::Mic => "mic\n",
            MeetingKey::Camera => "cam\n",
        };
        let mut state = lock(&self.shared.state);
        if let Some(stdin) = state.helper.as_mut().and_then(|helper| helper.stdin.as_mut()) {
            // one that has just ended is started again
            _ = stdin.write_all(word.as_bytes());
        }
    }
}

impl Runner {
    fn run(mut self) {
        let mut last = None;
        while let Some(started) = self.start() {
            let level = if started.is_ok() { Level::Warning } else { Level::Error };
            let (has_said, how) = match started {
                Ok(stdout) => self.hear(stdout),
                Err(why) => (false, format!("couldn't be started: {why}")),
            };
            self.say(Meeting::default());
            let state = lock(&self.shared.state);
            // the same again and again is said once
            if state.is_on && (has_said || last.as_ref() != Some(&how)) {
                self.hub.tell(Heard::Log(level, &[Tag::Meetings], format!("the meeting helper {how}")));
                last = Some(how);
            }
            _ = self.shared.changed.wait_timeout_while(state, self.pause, |state| state.is_on);
        }
    }

    /// Starts it once the keys are to work. `None` if that's never.
    fn start(&self) -> Option<std::io::Result<ChildStdout>> {
        let mut state = lock(&self.shared.state);
        while !state.is_on && !state.is_over {
            state = self.shared.changed.wait(state).ok()?;
        }
        if state.is_over {
            return None;
        }
        let mut command = Command::new(&self.path);
        let started = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        Some(started.map(|mut helper| {
            let stdout = helper.stdout.take().expect("it was asked for");
            state.helper = Some(helper);
            stdout
        }))
    }

    /// Hears it until it ends. Says whether it said anything, and how it ended.
    fn hear(&mut self, stdout: ChildStdout) -> (bool, String) {
        let mut has_said = false;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(text) = line.strip_prefix("log ") {
                self.hub.tell(Heard::Log(Level::Info, &[Tag::Meetings], format!("meetings: {text}")));
            } else if let Some(meeting) = read(&line) {
                self.say(meeting);
            }
            has_said = true;
        }
        let helper = lock(&self.shared.state).helper.take();
        let status = helper.and_then(|mut helper| helper.wait().ok());
        (has_said, status.map_or("ended".into(), |status| format!("ended ({status})")))
    }

    fn say(&mut self, meeting: Meeting) {
        if self.said != meeting {
            self.said = meeting;
            self.hub.tell(Heard::Meeting(meeting));
        }
    }
}

/// `state 4 2 1` is a Meet with its microphone live and its camera off.
fn read(line: &str) -> Option<Meeting> {
    let numbers: Option<Vec<u8>> = line.strip_prefix("state ")?.split(' ').map(|number| number.parse().ok()).collect();
    let [app, mic, camera] = numbers?[..] else { return None };
    Some(Meeting { app, mic: OnOff::read(mic), camera: OnOff::read(camera) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states() {
        let meeting = Meeting { app: 4, mic: OnOff::Live, camera: OnOff::Off };
        assert_eq!(read("state 4 2 1"), Some(meeting));
        assert_eq!(read("state 0 0 0"), Some(Meeting::default()));
        for wrong in ["state 4 2", "state 4 2 x", "state", "log state 4 2 1", ""] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
