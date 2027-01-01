//! What the app and the command line ask for, over a socket that only this user can open. A request is a JSON object on a
//! line, and so is its answer. `docs/service.md` lists them.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::{fs, mem};

use engine::{APPS, Backup, LAYERS, Level, SETTINGS, Tag, WHOLE};
use model::Recorded;
use os::{Connection, Listener};
use serde_json::{Value, json};
use wire::files::Change;
use wire::ident::Product;
use wire::signals::Demo;

use crate::computer::May;
use crate::days::{Days, date_of};
use crate::scans::FLOOR;
use crate::worker::lock;
use crate::{Parts, as_json, lights, trackball};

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

fn talk(parts: &Arc<Parts>, connection: Connection) -> io::Result<()> {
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
        let since = Instant::now();
        let mut answer = match answer(parts, &request) {
            Ok(ok) => json!({"ok": ok}),
            Err(error) => error,
        };
        if parts.settings.debug().is_for_service() {
            // not what's in it, which can be the user's own
            let text = format!("asked for {}", request["do"].as_str().unwrap_or("nothing"));
            let more =
                [("ms", as_json::ms(Some(since.elapsed().as_secs_f32() * 1000.0))), ("error", answer["error"].clone())];
            parts.log.write(Level::Debug, &[Tag::Service], None, &text, &more);
        }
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

fn answer(parts: &Arc<Parts>, request: &Value) -> Result<Value, Value> {
    let engine = &parts.engine;
    let board = || text(request, "board");
    let saved = |result: Result<engine::Saved, engine::NotSaved>| match result {
        Ok(saved) => Ok(as_json::saved(&saved)),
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
        "find" => parts.find(board()?, request).map_err(error),
        "keycode" => parts.keycode(board()?, request).map_err(error),
        "play" => parts.play(board()?, request).map_err(error),
        "demo" => {
            let is_on = request["on"].as_bool().ok_or_else(|| error("it doesn't say whether it's on"))?;
            let demo = match request["which"].as_str() {
                _ if !is_on => None,
                None | Some("animations") => Some((Demo::Animations, "animations")),
                Some("wave") => Some((Demo::Wave, "wave")),
                Some(_) => return Err(error("there's no such demo")),
            };
            if let Some((_, which)) = demo {
                // before it says that it does, as that's what the app shows
                lock(&parts.now).demos_asked.insert(board()?.into(), which);
            }
            engine.demo(board()?, demo.map(|(demo, _)| demo)).map(|()| Value::Null).map_err(error)
        }
        "wled" => {
            let tested = lights::test(text(request, "address")?).map_err(error)?;
            let mut out = as_json::wled(&tested.health);
            out["words"] = json!(tested.words);
            Ok(out)
        }
        "findWled" => {
            let found = parts.computer.find_wled();
            found.map(|all| json!(all)).map_err(|why| error(format!("couldn't look for it: {why}")))
        }
        "recent" => Ok(parts.recent()),
        "note" => {
            let level = match request["level"].as_str() {
                Some("info") => Level::Info,
                // also an app from before there was a level
                _ => Level::Error,
            };
            parts.log.write(level, &[Tag::App], None, &format!("the app: {}", text(request, "text")?), &[]);
            Ok(Value::Null)
        }
        "pick" => {
            engine.pick(if request["board"].is_null() { None } else { Some(board()?.into()) });
            Ok(parts.boards())
        }
        "backups" => {
            let setup = engine.last_setup(board()?);
            let one = |backup: Backup| {
                // one that can't be read has no number
                let changes = setup.as_ref().and_then(|setup| setup.changes_to(&backup.files).ok());
                let files: Vec<_> = backup.files.keys().collect();
                json!({"time": backup.time, "files": files, "changes": changes.map(|changes| changes.len())})
            };
            Ok(engine.backups(board()?).into_iter().map(one).collect())
        }
        "restore" => {
            let setup = engine.setup(board()?).ok_or_else(|| error("it isn't plugged in, or not read yet"))?;
            let files = parts.files_to_restore(board()?, request).map_err(error)?;
            saved(engine.save(board()?, setup.changes_to(&files).map_err(error)?))
        }
        "firmware" if request["board"].is_null() => Ok(parts.keyboard_firmware()),
        "firmware" => parts.firmware(board()?).map_err(error),
        "openFirmware" => parts.open_firmware(text(request, "text")?).map_err(error),
        "forgetFirmware" => parts.forget_firmware(text(request, "firmware")?).map(|()| Value::Null).map_err(error),
        "lookOver" => parts.look_over(board()?, text(request, "firmware")?).map_err(error),
        // only the app asks for it, after the user has pressed Install
        "install" => {
            let accepted: Vec<_> =
                request["accepted"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            parts.install(board()?, text(request, "firmware")?, &accepted).map(|()| Value::Null).map_err(error)
        }
        "stopInstall" => {
            parts.stop_install();
            Ok(Value::Null)
        }
        "build" => {
            let product = if request["pedals"] == true { Product::Pedals } else { Product::Keyboard };
            parts.build(product).map(|()| Value::Null).map_err(error)
        }
        "stopBuild" => {
            parts.stop_building();
            Ok(Value::Null)
        }
        // only the app asks for these too. The first one writes nothing
        "bare" => parts.begin_bare(text(request, "firmware")?).map(|()| Value::Null).map_err(error),
        "writeBare" => parts.write_bare().map(|()| Value::Null).map_err(error),
        "stopBare" => {
            parts.stop_bare();
            Ok(Value::Null)
        }
        "makeRelease" => parts.make_release(text(request, "firmware")?).map_err(error),
        "template" => parts.template().map_err(error),
        "releaseTemplate" => {
            parts.release_template(board()?, text(request, "kind")?, text(request, "note")?).map_err(error)
        }
        "settings" => {
            if let Some(changes) = request["change"].as_object() {
                parts.settings.change(changes).map_err(error)?;
                parts.use_settings();
            }
            Ok(parts.settings.json())
        }
        "trackball" => parts.trackball(board()?).map_err(error),
        "wear" => parts.trackballs.wear(board()?).map_err(error),
        "scans" => {
            let at = |name: &str| request[name].as_u64();
            parts.scans.json(board()?, at("from"), at("to")).map_err(error)
        }
        "marks" => Ok(json!({"marks": parts.log.marks(board()?)})),
        "days" => {
            let board = board()?;
            let (time, count) = (parts.computer.time(), request["days"].as_u64().unwrap_or(14).clamp(1, 366));
            let (ahead, now) =
                (trackball::ahead(time), SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default());
            let first = now.as_secs().saturating_sub((count - 1) * 86_400);
            let dates: Vec<_> = (0..count).map(|day| date_of(first + day * 86_400, ahead)).collect();
            let midnight = first - first.saturating_add_signed(ahead) % 86_400;
            let under = parts.scans.under(board, midnight, ahead).map_err(error)?;
            let today = trackball::date(time);
            let rolled = parts.trackballs.json(board, &today, None).map_err(error)?["days"].take();
            let (mut days, layers) = parts.log.days().expect("the service's log counts").json(board, &dates);
            for (day, date) in days.iter_mut().zip(&dates) {
                day["under"] = json!(under.get(date));
                let ball = rolled.as_array().into_iter().flatten().find(|one| one["date"] == **date);
                let mm = |ball: &Value| {
                    ball["right"]["mm"].as_f64().unwrap_or_default() + ball["left"]["mm"].as_f64().unwrap_or_default()
                };
                day["mm"] = json!(ball.map(|ball| mm(ball).round()));
                day["clicks"] = json!(ball.map(|ball| ball["clicks"].clone()));
            }
            Ok(json!({"floor": FLOOR, "days": days, "layers": layers}))
        }
        "exportScans" => {
            let today = trackball::date(parts.computer.time());
            let made = parts.scans.export(board()?, Path::new(text(request, "folder")?), &today).map_err(error)?;
            Ok(json!({"folder": made}))
        }
        "exportTrackball" => {
            let today = trackball::date(parts.computer.time());
            let has_recordings = request["recordings"] == true;
            let to = Path::new(text(request, "folder")?);
            let made = parts.trackballs.export(board()?, to, &today, has_recordings).map_err(error)?;
            Ok(json!({"folder": made}))
        }
        "mark" => {
            let balls: Vec<_> = request["balls"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let today = trackball::date(parts.computer.time());
            let date = request["date"].as_str().unwrap_or(&today);
            parts.trackballs.mark(board()?, text(request, "what")?, &balls, date, &today).map_err(error)?;
            parts.tell("boards", parts.boards());
            parts.trackball(board()?).map_err(error)
        }
        "unmark" => {
            parts.trackballs.unmark(board()?, &request["mark"]).map_err(error)?;
            parts.tell("boards", parts.boards());
            parts.trackball(board()?).map_err(error)
        }
        "deleteRecordings" => {
            let today = trackball::date(parts.computer.time());
            parts.trackballs.delete_recordings(board()?, &today).map_err(error)?;
            parts.trackball(board()?).map_err(error)
        }
        // in bytes
        "space" => Ok(
            json!({"logs": parts.log.size(), "metrics": parts.scans.size() + parts.log.days().map_or(0, Days::size)}),
        ),
        "clearLogs" => {
            parts.log.clear().map_err(|why| error(format!("couldn't delete all of the logs: {why}")))?;
            parts.log.write(Level::Info, &[Tag::Service], None, "the logs before this were deleted", &[]);
            Ok(Value::Null)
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

impl Parts {
    /// What's known of a keyboard's trackballs, and whether it records now: `null` while it isn't here.
    fn trackball(&self, board: &str) -> Result<Value, String> {
        let today = trackball::date(self.computer.time());
        let mut out = self.trackballs.json(board, &today, self.settings.trackball_days())?;
        let records = self.engine.setup(board).map(|setup| match setup.setup.keyboard.record_motion {
            Some(Recorded { right: true, left: true }) => ("on", "Recording both trackballs while they move"),
            Some(Recorded { right: true, .. }) => ("on", "Recording the right trackball while it moves"),
            Some(Recorded { left: true, .. }) => ("on", "Recording the left trackball while it moves"),
            Some(_) => ("off", "Not recording"),
            None => ("cannot", "Its firmware can't record. It can from 6.6 on, on both halves"),
        });
        out["records"] = json!(records.map(|(records, _)| records));
        out["words"] = json!(records.map_or("Not known until the keyboard is there and read", |(_, words)| words));
        let recorded = self.engine.last_setup(board).and_then(|setup| setup.setup.keyboard.record_motion);
        out["recorded"] = recorded.map_or(Value::Null, |balls| json!({"right": balls.right, "left": balls.left}));
        out["trouble"] = json!(lock(&self.now).trackball_trouble);
        Ok(out)
    }

    /// The files of a backup, by its `time`, or those in a `folder`, which can also be the one that has a folder for each
    /// board.
    pub fn files_to_restore(&self, board: &str, what: &Value) -> Result<BTreeMap<String, Vec<u8>>, String> {
        if let Some(time) = what["time"].as_u64() {
            let backup = self.engine.backups(board).into_iter().find(|backup| backup.time == time);
            return backup.map(|backup| backup.files).ok_or_else(|| "there's no such backup".into());
        }
        let folder = Path::new(what["folder"].as_str().ok_or("it says no time and no folder")?);
        for folder in [folder.into(), folder.join(board)] {
            let mut files = BTreeMap::new();
            for name in [WHOLE, LAYERS, APPS, SETTINGS] {
                match fs::read(folder.join(name)) {
                    Ok(bytes) => _ = files.insert(name.to_string(), bytes),
                    Err(why) if why.kind() == io::ErrorKind::NotFound => {}
                    Err(why) => return Err(format!("couldn't read {name}: {why}")),
                }
            }
            // a keyboard that got firmware 6.0 has its setup in another file from then on, and the last one counts
            let changed = |name: &str| fs::metadata(folder.join(name)).and_then(|file| file.modified()).ok();
            if files.contains_key(WHOLE) && files.contains_key(LAYERS) {
                match changed(WHOLE) >= changed(LAYERS) {
                    true => files.retain(|name, _| ![LAYERS, APPS].contains(&name.as_str())),
                    false => _ = files.remove(WHOLE),
                }
            }
            if !files.is_empty() {
                return Ok(files);
            }
        }
        Err(format!("there's no {WHOLE}, {LAYERS}, {APPS} or {SETTINGS} in there"))
    }
}
