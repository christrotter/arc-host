//! A pretend WLED: it answers over HTTP as a real one does, and keeps what its segments show.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use serde_json::{Value, json};

#[derive(Clone)]
pub struct Wled {
    state: Arc<Mutex<State>>,
    port: u16,
}

pub struct State {
    pub segments: Vec<Value>,
    /// each one's body
    pub posts: Vec<Value>,
    pub uptime: u64,
    /// it takes connections and doesn't answer
    pub is_stuck: bool,
}

/// What it shows as it starts: the layer's segment in one colour, and those of the mouse and drag scroll off.
fn boot() -> Vec<Value> {
    let segment = |id: u8| {
        json!({"id": id, "on": ![2, 5].contains(&id), "bri": 128, "col": [[id, 1, 1], [0, 0, 0], [0, 0, 0]], "fx": 0,
            "sx": 128, "ix": 128, "pal": 0, "o1": false, "start": 10 * id})
    };
    (0..6).map(segment).collect()
}

impl Wled {
    pub fn start() -> Wled {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let state = State { segments: boot(), posts: Vec::new(), uptime: 1000, is_stuck: false };
        let wled = Wled { state: Arc::new(Mutex::new(state)), port };
        let ours = wled.clone();
        // it goes on until the tests end
        thread::spawn(move || listener.incoming().for_each(|stream| _ = ours.serve(stream.unwrap())));
        wled
    }

    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}/json/state", self.port)
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// What a segment shows now.
    pub fn segment(&self, id: usize) -> Value {
        self.state().segments[id].clone()
    }

    pub fn set(&self, id: usize, name: &str, value: Value) {
        self.state().segments[id][name] = value;
    }

    /// Its power goes and comes back.
    pub fn restart(&self) {
        let mut state = self.state();
        (state.segments, state.uptime) = (boot(), 3);
    }

    /// The number of its effect in all of its segments.
    pub fn effects(&self) -> Vec<u64> {
        self.state().segments.iter().map(|segment| segment["fx"].as_u64().unwrap()).collect()
    }

    fn serve(&self, stream: TcpStream) -> std::io::Result<()> {
        let mut lines = BufReader::new(stream.try_clone()?);
        let (mut first, mut length) = (String::new(), 0);
        lines.read_line(&mut first)?;
        loop {
            let mut line = String::new();
            lines.read_line(&mut line)?;
            if line.trim().is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("Content-Length: ") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        lines.read_exact(&mut body)?;
        let answer = {
            let mut state = self.state();
            if state.is_stuck {
                return Ok(());
            }
            state.answer(first.trim(), &body).to_string()
        };
        let mut out = stream;
        write!(out, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len())
    }
}

impl State {
    fn answer(&mut self, request: &str, body: &[u8]) -> Value {
        match request.strip_suffix(" HTTP/1.0").expect("that's what the service speaks") {
            "GET /json/state" => json!({"on": true, "seg": self.segments}),
            "GET /json/si" => {
                let info = json!({"uptime": self.uptime, "ver": "0.15.0", "name": "Desk"});
                json!({"state": {"on": true, "seg": self.segments}, "info": info})
            }
            "GET /json/cfg" => json!({"def": {"ps": 2}}),
            "POST /json/state" => {
                self.post(serde_json::from_slice(body).unwrap());
                json!({"success": true})
            }
            other => panic!("there's no {other}"),
        }
    }

    fn post(&mut self, body: Value) {
        if body["ps"] == 2 {
            self.segments = boot();
        }
        for segment in body["seg"].as_array().into_iter().flatten() {
            let id = segment["id"].as_u64().unwrap() as usize;
            for (name, value) in segment.as_object().unwrap() {
                // the colours that aren't given stay
                let colours = value.as_array().filter(|_| name == "col");
                match colours {
                    Some(colours) => {
                        colours
                            .iter()
                            .enumerate()
                            .for_each(|(at, colour)| self.segments[id]["col"][at] = colour.clone());
                    }
                    None => self.segments[id][name] = value.clone(),
                }
            }
        }
        self.posts.push(body);
    }
}
