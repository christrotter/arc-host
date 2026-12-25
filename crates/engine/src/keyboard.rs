//! A keyboard's files: what its setup is, that its `layers.bin` is made from it, and saving. One thread for each
//! keyboard does all of it, so no two things are done with its files at once.
//!
//! A save that needs both of the setup's files leaves a note on the keyboard until it's done. If the cable is pulled
//! before that, the next computer that it's plugged into, whichever it is, finds the note and puts the old files back.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use model::{Board, Place, Problem};
use serde_json::{Value, json};
use wire::files::{Change, Refused, apply};
use wire::gaps::MAX_LIVE_CELLS;
use wire::layers::{LiveEdit, LiveTaken, ask_info, ask_name, read_info, read_live_taken, read_name};
use wire::packet::{Status, crc32};
use wire::push::ask_keycode;

use crate::desk::{Event, Level, Shared, Stage};
use crate::files::Files;
use crate::line::{Line, seed};
use crate::loaded::{Loaded, Texts};
use crate::start::{Again, Trouble, halves, need, own_keycodes, too_old, while_it};

pub const LAYERS: &str = "layers.json";
pub const APPS: &str = "profiles.json";
const FACTORY: &str = "layers-factory.json";
const NAMES: &str = "layer-names.json";
const LAYERS_BIN: &str = "layers.bin";
/// The old host's settings, for where WLED is.
const SETTINGS: &str = "qmk-hid-host.json";
/// The note that a save is under way: the crcs of both files, before and after.
const NOTE: &str = "arc-save.json";
/// How often the keyboard is asked whether its storage is there yet.
const WHILE_STARTING: Duration = Duration::from_millis(250);

type Files2 = BTreeMap<String, Vec<u8>>;

/// Something to do with a keyboard's files, and who wants to hear how it went.
pub enum Job {
    Save(Vec<Change>, Sender<Result<Saved, NotSaved>>),
    Restore(Files2, Sender<Result<Saved, NotSaved>>),
}

/// The keyboard has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    /// what's in it that the boards can't use
    pub problems: Vec<Problem>,
}

/// The keyboard has what it had before.
#[derive(Clone, Debug, PartialEq)]
pub enum NotSaved {
    /// what can't go in: another computer changed it since the edit began, or it's wrong
    Refused(Vec<(Place, Refused)>),
    Failed(String),
}

pub struct Keeper<'a> {
    shared: &'a Shared,
    key: u64,
    line: &'a Line,
    files: Files<'a>,
    jobs: Receiver<Job>,
    /// when the last one was begun
    asked: Instant,
    /// the last live edit's number
    live: u8,
    /// the last one whose files are on the keyboard
    finished: Option<u8>,
    /// a live edit that isn't, and since when
    left_behind: Option<(u8, Instant)>,
    /// `layers.bin` has been sent again as the keyboard didn't use it
    is_sent_again: bool,
}

/// How a save went. A failure of the thread's own work is a [`Trouble`].
type Outcome = Result<Result<(), String>, Trouble>;

impl<'a> Keeper<'a> {
    pub fn new(shared: &'a Shared, key: u64, line: &'a Line, jobs: Receiver<Job>) -> Keeper<'a> {
        let files = Files::new(line, &shared.timing, shared.host.name());
        let (asked, live, finished, left_behind) = (Instant::now(), seed() as u8, None, None);
        Keeper { shared, key, line, files, jobs, asked, live, finished, left_behind, is_sent_again: false }
    }

    /// Until the keyboard's gone or the engine stops.
    pub fn run(mut self) {
        let mut again = Again::new(&self.shared.timing);
        while let Err(Trouble::Failed(why)) = self.work() {
            again.failed(self.shared, self.key, &why);
            // no more of them come in now
            for Job::Save(_, reply) | Job::Restore(_, reply) in self.jobs.try_iter() {
                _ = reply.send(Err(NotSaved::Failed(why.clone())));
            }
            if again.wait(self.shared, self.key, self.line).is_err() {
                return;
            }
        }
    }

    fn id(&self) -> Option<String> {
        self.shared.desk().seat(self.key)?.id().map(String::from)
    }

    fn log(&self, level: Level, text: &str) {
        self.shared.log(self.id().as_deref(), level, text);
    }

    fn work(&mut self) -> Result<(), Trouble> {
        let ident = self.shared.greet(self.key, self.line)?;
        if ident.is_too_old() {
            return Err(too_old(&ident));
        }
        self.ask_halves()?;
        let board = self.ask_board()?;
        self.wait_for_storage()?;
        let has_note = self.undo_half_a_save()?;
        let mut loaded = self.load(board)?;
        self.publish(&loaded);
        self.send_layers_bin(&loaded, false)?;
        if has_note && self.info()?.live > 0 {
            loaded = self.drop_live_edits(&loaded)?;
        }
        self.back_up(&loaded);

        let mut next_check = Instant::now() + self.shared.timing.check;
        loop {
            self.line.works();
            match self.jobs.recv_timeout(next_check.saturating_duration_since(Instant::now())) {
                Ok(job) => self.start_job(job, &mut loaded)?,
                Err(RecvTimeoutError::Timeout) => {
                    self.check(&mut loaded)?;
                    next_check = Instant::now() + self.shared.timing.check;
                }
                Err(RecvTimeoutError::Disconnected) => return Err(Trouble::Gone),
            }
        }
    }

    fn ask_halves(&self) -> Result<(), Trouble> {
        let seat = |desk: &mut crate::desk::Desk| {
            let seat = desk.seat(self.key)?;
            Some((seat.found.serial.clone(), seat.ident.as_ref()?.is_left))
        };
        let (serial, is_left) = seat(&mut self.shared.desk()).ok_or(Trouble::Gone)?;
        let halves = halves(self.line, self.shared.timing.answer, &serial, is_left)?;
        self.shared.change(|desk| {
            if let Some(seat) = desk.seat(self.key) {
                seat.halves = Some(halves);
            }
        });
        Ok(())
    }

    fn info(&self) -> Result<wire::layers::Info, Trouble> {
        need(self.line, self.shared.timing.answer, ask_info(self.line.number())).map(|reply| read_info(&reply))
    }

    fn ask_board(&self) -> Result<Board, Trouble> {
        let wait = self.shared.timing.answer;
        let keycodes = while_it("ask for its keycodes", own_keycodes(self.line, wait, ask_keycode))?;
        let info = self.info()?;
        let name = |number| need(self.line, wait, ask_name(number, self.line.number())).map(|reply| read_name(&reply));
        let layers = (0..info.layers).map(name).collect::<Result<_, _>>()?;
        Ok(Board { layout_id: info.layout_id, layers, keycodes, pedals: None })
    }

    fn wait_for_storage(&self) -> Result<(), Trouble> {
        loop {
            let info = self.files.info()?;
            if info.has_failed {
                return Err(Trouble::Failed("its storage doesn't work, so it only has what's built in".into()));
            }
            if info.is_ready {
                return Ok(());
            }
            self.shared.pause(self.key, self.line, WHILE_STARTING.min(self.shared.timing.check))?;
        }
    }

    /// Reads some files, or takes this computer's copies of the ones that it has already. Some can be missing.
    fn fetch<const N: usize>(&self, names: [&str; N]) -> Result<[Vec<u8>; N], Trouble> {
        let mut metas = Vec::new();
        for name in names {
            let meta = while_it(&format!("read {name}"), self.files.meta(name, 0))?;
            let copy = meta.as_ref().and_then(|meta| self.shared.store.copy(name, meta));
            metas.push((name, meta, copy));
        }
        let missing = |(_, meta, copy): &(_, Option<wire::storage::Meta>, Option<Vec<u8>>)| match (meta, copy) {
            (Some(meta), None) => meta.size as usize,
            _ => 0,
        };
        let of: usize = metas.iter().map(missing).sum();
        let progress = Progress::new(self.shared, self.id(), of);
        if of > 0 {
            self.files.show_bar(0, of)?;
        }
        let mut out = [const { Vec::new() }; N];
        for ((name, meta, copy), out) in metas.into_iter().zip(&mut out) {
            *out = match (meta, copy) {
                (_, Some(copy)) => copy,
                (Some(meta), None) => {
                    let read = self.files.read(name, 0, &meta, &|bytes| progress.moved(bytes));
                    let bytes = while_it(&format!("read {name}"), read)?;
                    self.shared.keep(self.shared.store.keep_copy(name, &bytes));
                    bytes
                }
                (None, None) if [APPS, SETTINGS].contains(&name) => continue,
                (None, None) => return Err(Trouble::Failed(format!("it has no {name}"))),
            };
        }
        if of > 0 {
            self.files.end_bar(true)?;
        }
        Ok(out)
    }

    fn load(&self, board: Board) -> Result<Arc<Loaded>, Trouble> {
        let [names, factory, layers, apps, settings] = self.fetch([NAMES, FACTORY, LAYERS, APPS, SETTINGS])?;
        let loaded = Loaded::read(&names, &factory, Texts { layers, apps }, &settings, board, self.shared.host.os());
        loaded.map(Arc::new).map_err(Trouble::Failed)
    }

    /// From now on this is the keyboard's setup, for everyone.
    fn publish(&self, loaded: &Arc<Loaded>) {
        let id = self.shared.change(|desk| {
            let seat = desk.seat(self.key)?;
            seat.loaded = Some(loaded.clone());
            seat.stage = Stage::Ready;
            seat.id().map(String::from)
        });
        if let Some(board) = id {
            self.shared.host.hear(Event::Setup { board });
        }
    }

    fn back_up(&self, loaded: &Loaded) {
        let Texts { layers, apps } = &loaded.texts;
        let mut files = Files2::from([(LAYERS.into(), layers.clone())]);
        files.extend((!apps.is_empty()).then(|| (APPS.into(), apps.clone())));
        if let Some(id) = self.id() {
            self.shared.keep(self.shared.store.back_up(&id, &files));
        }
    }

    /// `layers.bin` as this setup makes it, if the keyboard doesn't have that.
    fn send_layers_bin(&self, loaded: &Loaded, is_again: bool) -> Result<(), Trouble> {
        let bytes = loaded.layers_bin();
        let has = self.files.meta(LAYERS_BIN, 0)?.map(|meta| (meta.size as usize, meta.crc));
        if is_again || has != Some((bytes.len(), crc32(&bytes))) {
            while_it("write layers.bin", self.files.write(LAYERS_BIN, &bytes, &|_| {}))?;
        }
        Ok(())
    }

    fn start_job(&mut self, job: Job, loaded: &mut Arc<Loaded>) -> Result<(), Trouble> {
        self.asked = Instant::now();
        let (reply, result) = match job {
            Job::Save(changes, reply) => (reply, self.save(&changes, loaded)),
            Job::Restore(files, reply) => (reply, self.restore(files, loaded)),
        };
        _ = reply.send(match &result {
            Ok(done) => done.clone(),
            Err(why) => Err(NotSaved::Failed(why.to_string())),
        });
        result.map(|_| ())
    }

    fn save(&mut self, changes: &[Change], loaded: &mut Arc<Loaded>) -> Result<Result<Saved, NotSaved>, Trouble> {
        self.reload_if_changed(loaded)?;
        let pedals = self.shared.pedals();
        let new = match loaded.look(pedals.as_ref(), |look| apply(look, changes)) {
            Ok(setup) => loaded.with_setup(&setup).map_err(Trouble::Failed)?,
            Err(refused) => return Ok(Err(NotSaved::Refused(refused))),
        };
        self.put(new, loaded)
    }

    fn restore(&mut self, mut files: Files2, loaded: &mut Arc<Loaded>) -> Result<Result<Saved, NotSaved>, Trouble> {
        self.reload_if_changed(loaded)?;
        let mut take = |name: &str, old: &Vec<u8>| files.remove(name).unwrap_or_else(|| old.clone());
        let texts = Texts { layers: take(LAYERS, &loaded.texts.layers), apps: take(APPS, &loaded.texts.apps) };
        match loaded.with_texts(texts) {
            Ok(new) => self.put(new, loaded),
            Err(why) => Ok(Err(NotSaved::Failed(why))),
        }
    }

    fn put(&mut self, new: Loaded, loaded: &mut Arc<Loaded>) -> Result<Result<Saved, NotSaved>, Trouble> {
        if new.locks_out() {
            let why = "no key would lead to the bootloader or to _MGMT any more, and the keyboard doesn't take that";
            return Ok(Err(NotSaved::Failed(why.into())));
        }
        let new = Arc::new(new);
        if new.texts != loaded.texts
            && let Err(why) = self.write(&new, loaded)?
        {
            return Ok(Err(NotSaved::Failed(why)));
        }
        Ok(Ok(Saved { problems: new.problems(self.shared.pedals().as_ref()) }))
    }

    /// Shows a new setup and writes its files. If that fails, everything's as it was.
    fn write(&mut self, new: &Arc<Loaded>, loaded: &mut Arc<Loaded>) -> Outcome {
        let old = std::mem::replace(loaded, new.clone());
        let is_shown = self.show(&old, new, new.crc())?;
        let shown = is_shown.then(|| self.ms());
        self.publish(new);
        let written = self.write_files(&old, new);
        match written {
            Ok(()) => {}
            Err(Trouble::Gone) => return Err(Trouble::Gone),
            Err(Trouble::Failed(why)) => {
                self.log(Level::Warning, &format!("a save failed: {why}"));
                self.undo_half_a_save()?;
                let now = self.load(old.board.clone())?;
                if now.texts != new.texts {
                    if is_shown {
                        // for a file that there won't be, as the other half takes no edit for the one that it has
                        self.show(new, &now, u32::from(seed()) << 16 | u32::from(seed()))?;
                    }
                    *loaded = now;
                    self.publish(loaded);
                    return Ok(Err(why));
                }
            }
        }
        self.finished = Some(self.live);
        self.is_sent_again = false;
        self.back_up(new);
        if let Some(board) = self.id() {
            self.shared.host.hear(Event::Saved { board, shown, ms: self.ms() });
        }
        Ok(Ok(()))
    }

    fn ms(&self) -> f32 {
        self.asked.elapsed().as_secs_f32() * 1000.0
    }

    /// Shows the difference between two setups at once, long before the files are there. If there's too much of it, or the
    /// keyboard won't have it, only the files bring it.
    fn show(&mut self, old: &Loaded, new: &Loaded, to: u32) -> Result<bool, Trouble> {
        let cells = old.cells_to(new);
        if cells.is_empty() || cells.len() > MAX_LIVE_CELLS {
            return Ok(false);
        }
        self.live = self.live.wrapping_add(1).max(1);
        let edit = LiveEdit { number: self.live, to, from: old.crc(), cells };
        let wait = self.shared.timing.answer;
        let mut taken = None;
        // a packet can get lost, and then the end of it isn't taken
        for _ in 0..3 {
            let id = self.line.number();
            let begun = self.line.request(&[edit.begin(new.board.layout_id, id)], wait)?;
            taken = begun.and_then(|reply| read_live_taken(&reply));
            if taken == Some(LiveTaken::Yes) {
                let done = self.line.request(&edit.rest(self.line.number()), wait)?;
                taken = done.and_then(|reply| read_live_taken(&reply));
            }
            if !matches!(taken, None | Some(LiveTaken::Bad)) {
                break;
            }
        }
        if taken != Some(LiveTaken::Yes) {
            let why = taken.map_or("no answer".into(), |taken| format!("{taken:?}"));
            self.log(Level::Info, &format!("an edit shows once its files are saved, not before ({why})"));
        }
        Ok(taken == Some(LiveTaken::Yes))
    }

    /// `layers.bin` follows `layers.json` at once: without it the keyboard would start with only what's built in.
    fn write_files(&self, old: &Loaded, new: &Loaded) -> Result<(), Trouble> {
        let bin = new.layers_bin();
        let mut all: Vec<(&str, &[u8])> = Vec::new();
        if old.texts.layers != new.texts.layers {
            all.extend([(LAYERS, new.texts.layers.as_slice()), (LAYERS_BIN, &bin)]);
        }
        if old.texts.apps != new.texts.apps {
            all.push((APPS, &new.texts.apps));
        }
        let note = json!({
            "layers": [crc32(&old.texts.layers), crc32(&new.texts.layers)],
            "apps": [crc32(&old.texts.apps), crc32(&new.texts.apps)],
        });
        let of = all.iter().map(|(_, bytes)| bytes.len()).sum();
        let progress = Progress::new(self.shared, self.id(), of);
        let is_both = all.len() == 3;
        let write = || -> Result<(), Trouble> {
            self.files.show_bar(of, 0)?;
            if is_both {
                while_it("start the save", self.files.write(NOTE, note.to_string().as_bytes(), &|_| {}))?;
            }
            for (name, bytes) in all {
                let written = self.files.write(name, bytes, &|bytes| progress.moved(bytes));
                while_it(&format!("write {name}"), written)?;
                self.shared.keep(self.shared.store.keep_copy(name, bytes));
            }
            if is_both {
                while_it("finish the save", self.files.delete(NOTE))?;
            }
            Ok(())
        };
        let result = write();
        if !matches!(result, Err(Trouble::Gone)) {
            self.files.end_bar(result.is_ok())?;
        }
        result
    }

    /// Puts the old files back if a save was cut off after one of its two. Says whether one was cut off at all.
    fn undo_half_a_save(&self) -> Result<bool, Trouble> {
        let Some(meta) = self.files.meta(NOTE, 0)? else { return Ok(false) };
        let note = self.files.read(NOTE, 0, &meta, &|_| {})?;
        let note: Value = serde_json::from_slice(&note).unwrap_or_default();
        let crc = |file: &str, at: usize| note[file][at].as_u64().and_then(|crc| u32::try_from(crc).ok());
        let has = |name: &str| -> Result<Option<u32>, Trouble> {
            Ok(Some(self.files.meta(name, 0)?.map_or(crc32(b""), |meta| meta.crc)))
        };
        let is_half = has(LAYERS)? == crc("layers", 1) && has(APPS)? == crc("apps", 0);
        if is_half && crc("layers", 0) != crc("layers", 1) {
            self.log(Level::Warning, "a save was cut off halfway, so the setup before it is put back");
            let old = self.version_of(LAYERS, crc("layers", 0))?;
            while_it("put layers.json back", self.files.write(LAYERS, &old, &|_| {}))?;
        }
        while_it("take the note away", self.files.delete(NOTE))?;
        Ok(true)
    }

    /// An earlier version of a file, which the keyboard keeps itself.
    fn version_of(&self, name: &str, crc: Option<u32>) -> Result<Vec<u8>, Trouble> {
        for version in 1..=5 {
            let Some(meta) = self.files.meta(name, version)? else { break };
            if Some(meta.crc) == crc {
                return match self.shared.store.copy(name, &meta) {
                    Some(copy) => Ok(copy),
                    None => while_it(&format!("read {name}"), self.files.read(name, version, &meta, &|_| {})),
                };
            }
        }
        Err(Trouble::Failed(format!("a save was cut off halfway, and the {name} before it isn't there any more")))
    }

    /// Makes the keyboard forget the live edits whose files never came. It keeps them until it gets a `layers.json` that
    /// none of them is about, so it gets the same one with another end.
    fn drop_live_edits(&mut self, loaded: &Arc<Loaded>) -> Result<Arc<Loaded>, Trouble> {
        self.log(Level::Info, "the keyboard shows an edit that was never saved, so that's taken back");
        let mut texts = loaded.texts.clone();
        match texts.layers.ends_with(b"\n\n") {
            true => _ = texts.layers.pop(),
            false => texts.layers.push(b'\n'),
        }
        let new = Arc::new(loaded.with_texts(texts).map_err(Trouble::Failed)?);
        self.publish(&new);
        self.write_files(loaded, &new)?;
        self.left_behind = None;
        Ok(new)
    }

    fn reload_if_changed(&self, loaded: &mut Arc<Loaded>) -> Result<(), Trouble> {
        let has = |name: &str| self.files.meta(name, 0).map(|meta| meta.map(|meta| (meta.size as usize, meta.crc)));
        let is = |text: &Vec<u8>| (!text.is_empty()).then(|| (text.len(), crc32(text)));
        if (has(LAYERS)?, has(APPS)?) == (is(&loaded.texts.layers), is(&loaded.texts.apps)) {
            return Ok(());
        }
        self.log(Level::Info, "its files changed, so they're read again");
        *loaded = self.load(loaded.board.clone())?;
        self.publish(loaded);
        self.send_layers_bin(loaded, false)?;
        self.back_up(loaded);
        Ok(())
    }

    /// Whether the keyboard still has what it should.
    fn check(&mut self, loaded: &mut Arc<Loaded>) -> Result<(), Trouble> {
        let info = self.info()?;
        if info.layout_id != loaded.board.layout_id {
            return Err(Trouble::Failed("it has other firmware now".into()));
        }
        let storage = self.files.info()?;
        if !storage.is_ready {
            return Err(Trouble::Failed("its storage isn't there any more".into()));
        }
        if self.shared.desk().seat(self.key).is_some_and(|seat| seat.halves.as_ref().is_some_and(|h| h.other.is_none()))
        {
            self.ask_halves()?;
        }
        self.reload_if_changed(loaded)?;

        let mut warning = match info.status {
            Some(Status::SafeStart) => Some("it was started without its layers, with the safe start key"),
            Some(Status::Refused) => Some("it doesn't take its layers: no key leads to its bootloader"),
            _ => None,
        };
        // it has them when they're from the same layers.json, or are about to be
        let is_in_use = info.from == loaded.crc() || info.status == Some(Status::Pending);
        if is_in_use {
            self.is_sent_again = false;
        } else if warning.is_none() && !self.is_sent_again {
            self.log(
                Level::Info,
                &format!("the keyboard doesn't use its layers ({:?}), so it gets them again", info.status),
            );
            self.is_sent_again = true;
            self.send_layers_bin(loaded, true)?;
        } else if warning.is_none() {
            warning = Some("it doesn't use its layers, though they're there");
        }
        self.shared.change(|desk| {
            if let Some(seat) = desk.seat(self.key) {
                seat.storage = Some((storage.used_kb, storage.total_kb));
                seat.warning = warning.map(String::from);
            }
        });

        if info.live == 0 || Some(info.last_live) == self.finished {
            self.left_behind = None;
            return Ok(());
        }
        let (number, since) = *self.left_behind.get_or_insert((info.last_live, Instant::now()));
        if number != info.last_live {
            self.left_behind = None;
        } else if since.elapsed() > self.shared.timing.left_behind {
            *loaded = self.drop_live_edits(loaded)?;
        }
        Ok(())
    }
}

/// Tells how far a transfer is, a few times a second.
struct Progress<'a> {
    shared: &'a Shared,
    board: Option<String>,
    of: usize,
    done: std::cell::Cell<(usize, Option<Instant>)>,
}

impl<'a> Progress<'a> {
    fn new(shared: &'a Shared, board: Option<String>, of: usize) -> Progress<'a> {
        Progress { shared, board, of, done: Default::default() }
    }

    fn moved(&self, bytes: usize) {
        const EVERY: Duration = Duration::from_millis(100);
        let (done, told) = self.done.get();
        let done = (done + bytes).min(self.of);
        let is_due = done == self.of || told.is_none_or(|told| told.elapsed() >= EVERY);
        self.done.set((done, if is_due { Some(Instant::now()) } else { told }));
        if let Some(board) = self.board.clone().filter(|_| is_due) {
            self.shared.host.hear(Event::Moved { board, done, of: self.of });
        }
    }
}
