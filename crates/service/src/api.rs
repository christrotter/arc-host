//! What the app and the command line ask for, over a socket that only this user can open. A request is a JSON object on a
//! line, and so is its answer. `docs/service.md` lists them.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::{fs, mem};

use engine::Level;
use os::{Connection, Listener};
use serde_json::{Value, json};
use wire::files::Change;

use crate::computer::May;
use crate::copies::{APPS, LAYERS};
use crate::worker::lock;
use crate::{Parts, as_json};

pub struct Api {
    path: PathBuf,
    shared: Arc<Shared>,
    listener: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Default)]
struct Shared {
    is_over: AtomicBool,
    /// the connections that are open, each with a thread
    open: Mutex<BTreeMap<u64, (Connection, JoinHandle<()>)>>,
}

impl Api {
    pub fn start(parts: Arc<Parts>, path: PathBuf) -> io::Result<Api> {
        let listener = Listener::at(&path)?;
        let shared = Arc::new(Shared::default());
        let run = {
            let shared = shared.clone();
            move || {
                for number in 0.. {
                    let Ok(connection) = listener.accept() else { break };
                    if shared.is_over.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(ours) = connection.try_clone() else { continue };
                    let (parts, ended) = (parts.clone(), shared.clone());
                    // held until it's in, so it can't be taken out before that
                    let mut open = lock(&shared.open);
                    let thread = thread::spawn(move || {
                        // one that breaks off is the client's to notice
                        _ = talk(&parts, connection);
                        lock(&ended.open).remove(&number);
                    });
                    open.insert(number, (ours, thread));
                }
            }
        };
        let thread = thread::Builder::new().name("api".into()).spawn(run)?;
        Ok(Api { path, shared, listener: Mutex::new(Some(thread)) })
    }

    pub fn stop(&self) {
        self.shared.is_over.store(true, Ordering::SeqCst);
        if let Some(listener) = lock(&self.listener).take() {
            // it's waiting for a connection
            _ = Connection::to(&self.path);
            _ = listener.join();
            _ = fs::remove_file(&self.path);
        }
        let open = mem::take(&mut *lock(&self.shared.open));
        for (connection, thread) in open.into_values() {
            connection.close();
            _ = thread.join();
        }
    }
}

fn talk(parts: &Parts, connection: Connection) -> io::Result<()> {
    let mut out = connection.try_clone()?;
    let mut send = |line: &str| out.write_all(format!("{line}\n").as_bytes());
    for line in BufReader::new(connection).lines() {
        let request: Value = match serde_json::from_str(&line?) {
            Ok(request) => request,
            Err(why) => {
                send(&json!({"error": format!("that isn't JSON: {why}")}).to_string())?;
                continue;
            }
        };
        if request["do"] == "watch" {
            // nothing falls between the two
            let events = parts.watch();
            send(&json!({"id": request["id"], "ok": parts.status()}).to_string())?;
            return events.iter().try_for_each(|event| send(&event));
        }
        let mut answer = match answer(parts, &request) {
            Ok(ok) => json!({"ok": ok}),
            Err(error) => error,
        };
        answer["id"] = request["id"].clone();
        send(&answer.to_string())?;
    }
    Ok(())
}

/// Something wrong with a request, or with doing it.
fn error(why: impl ToString) -> Value {
    json!({"error": why.to_string()})
}

fn text<'a>(request: &'a Value, name: &str) -> Result<&'a str, Value> {
    request[name].as_str().ok_or_else(|| error(format!("it doesn't say which {name}")))
}

fn changes(request: &Value) -> Result<Vec<Change>, Value> {
    let changes = request["changes"].as_array().ok_or_else(|| error("it has no changes"))?;
    changes.iter().map(|change| Change::read(change).map_err(error)).collect()
}

fn answer(parts: &Parts, request: &Value) -> Result<Value, Value> {
    let engine = &parts.engine;
    let board = || text(request, "board");
    let saved = |result: Result<engine::Saved, engine::NotSaved>| match result {
        Ok(saved) => Ok(json!({"problems": as_json::problems(&saved.problems)})),
        Err(why) => Err(as_json::not_saved(&why)),
    };
    match text(request, "do")? {
        "status" => Ok(parts.status()),
        "setup" => {
            let setup = engine.setup(board()?).ok_or_else(|| error("it isn't plugged in, or not read yet"))?;
            let pedals = engine.pedals();
            let problems = as_json::problems(&setup.problems(pedals.as_ref()));
            Ok(json!({"setup": setup.json(pedals.as_ref()), "problems": problems}))
        }
        "check" => saved(engine.check(board()?, &changes(request)?)),
        "save" => saved(engine.save(board()?, changes(request)?)),
        "look" => parts.look(board()?, request).map_err(error),
        "about" => parts.about(board()?, request).map_err(error),
        "keycode" => parts.keycode(board()?, request).map_err(error),
        "play" => parts.play(board()?, request).map_err(error),
        "recent" => Ok(parts.recent()),
        "note" => {
            parts.log.write(Level::Warning, None, &format!("the app: {}", text(request, "text")?), &[]);
            Ok(Value::Null)
        }
        "pick" => {
            engine.pick(if request["board"].is_null() { None } else { Some(board()?.into()) });
            Ok(parts.boards())
        }
        "backups" => {
            let backups = engine.backups(board()?).into_iter();
            Ok(backups
                .map(|backup| json!({"time": backup.time, "files": backup.files.keys().collect::<Vec<_>>()}))
                .collect())
        }
        "restore" => saved(engine.restore(board()?, files_to_restore(parts, request)?)),
        "settings" => {
            if let Some(changes) = request["change"].as_object() {
                parts.settings.change(changes).map_err(error)?;
                parts.use_settings();
            }
            Ok(parts.settings.json())
        }
        "allow" => {
            let what = match text(request, "what")? {
                "site" => May::ReadSite,
                "control" => May::Control,
                other => return Err(error(format!("there's nothing to allow for {other}"))),
            };
            Ok(as_json::allowed(parts.computer.ask(what)).into())
        }
        other => Err(error(format!("the service can't {other}"))),
    }
}

/// The files of a backup, by its time, or those in a folder.
fn files_to_restore(parts: &Parts, request: &Value) -> Result<BTreeMap<String, Vec<u8>>, Value> {
    if let Some(time) = request["time"].as_u64() {
        let backups = parts.engine.backups(text(request, "board")?);
        let backup = backups.into_iter().find(|backup| backup.time == time);
        return backup.map(|backup| backup.files).ok_or_else(|| error("there's no such backup"));
    }
    let folder = Path::new(text(request, "folder")?);
    let read = |name: &str| match fs::read(folder.join(name)) {
        Ok(bytes) => Ok(Some((name.to_string(), bytes))),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(error(format!("couldn't read {name}: {why}"))),
    };
    let files: BTreeMap<_, _> = [read(LAYERS)?, read(APPS)?].into_iter().flatten().collect();
    if files.is_empty() { Err(error(format!("there's no {LAYERS} or {APPS} in there"))) } else { Ok(files) }
}
