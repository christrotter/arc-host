//! The service, over its socket. `docs/service.md` has what it can be asked.

use std::io::{self, BufRead, BufReader, Lines, Write};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Instant;
use std::{env, thread};

use os::Connection;
use serde_json::{Value, json};

/// Why something didn't work: the service's own answer, or one that looks like it.
pub fn error(why: impl ToString) -> Value {
    json!({"error": why.to_string()})
}

pub struct Client {
    out: Connection,
    lines: Lines<BufReader<Connection>>,
}

/// What a watched service says, and when.
pub enum Heard {
    Event(Value, Instant),
    /// it has closed the connection
    Closed,
}

impl Client {
    /// To the service on this computer, or to the one whose socket is in `ARC_HOST_SOCKET`.
    pub fn connect() -> io::Result<Client> {
        let other = env::var_os("ARC_HOST_SOCKET").map(PathBuf::from);
        let out = Connection::to(&other.unwrap_or_else(|| os::folders().data.join(os::SOCKET)))?;
        Ok(Client { lines: BufReader::new(out.try_clone()?).lines(), out })
    }

    /// What it answers.
    pub fn ask(&mut self, request: Value) -> Result<Value, Value> {
        let gone = |_| error("the service has stopped");
        self.out.write_all(format!("{request}\n").as_bytes()).map_err(gone)?;
        let line = self.lines.next().ok_or_else(|| error("the service has stopped"))?.map_err(gone)?;
        let mut answer: Value = serde_json::from_str(&line).map_err(error)?;
        match answer.get("error") {
            Some(_) => {
                answer.as_object_mut().expect("it has an error").remove("id");
                Err(answer)
            }
            None => Ok(answer["ok"].take()),
        }
    }

    /// Tells `to` everything that happens from now on, and gives how things are at the start.
    pub fn watch<T: Send + 'static>(
        mut self,
        to: Sender<T>,
        as_one: impl Fn(Heard) -> T + Send + 'static,
    ) -> Result<Value, Value> {
        let status = self.ask(json!({"do": "watch"}))?;
        thread::spawn(move || {
            for line in self.lines.by_ref().map_while(Result::ok) {
                let Ok(event) = serde_json::from_str(&line) else { continue };
                if to.send(as_one(Heard::Event(event, Instant::now()))).is_err() {
                    return;
                }
            }
            _ = to.send(as_one(Heard::Closed));
        });
        Ok(status)
    }
}
