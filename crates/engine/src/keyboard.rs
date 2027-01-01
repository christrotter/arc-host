//! A keyboard's files: what its setup is, that its `layers.bin` is made from it, and saving. One thread for each
//! keyboard does all of it, so no two things are done with its files at once.
//!
//! A save that needs more than one of the setup's files leaves a note on the keyboard until it's done. If the cable is pulled
//! before that, the next computer that it's plugged into, whichever it is, finds the note and puts the old files back.
//!
//! That's for firmware before 6.0. From then on each layer has a file, and [`crate::whole_layers`] does what's different.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use model::{Board, KeyboardSettings, Place, Problem};
use serde_json::{Value, json};
use wire::files::{Change, Refused, apply};
use wire::firmware::{
    Field, MOST_READ, MOST_WRITTEN, ask_field, ask_memory, is_written, read_field, read_memory, restart, restarts,
    start_bootloader, write_memory,
};
use wire::gaps::MAX_LIVE_CELLS;
use wire::ident::Feature;
use wire::layers::{self, LiveEdit, LiveTaken, ask_info, ask_name, read_info, read_live_taken, read_name};
use wire::packet::{Status, crc32};
use wire::push;
use wire::settings::{FIELDS, Memory, NEWER, memory, read_settings};
use wire::storage::{self, Meta};

use crate::desk::{Event, Level, Shared, Stage, Tag, Tags};
use crate::files::{self, Files};
use crate::line::{Line, seed};
use crate::loaded::{LOCKS_OUT, Loaded, Texts};
use crate::other_half::{NotWritten, OtherHalf};
use crate::start::{Again, Trouble, ask_builds, halves, need, own_keycodes, too_old, while_it};

pub const LAYERS: &str = "layers.json";
pub const APPS: &str = "profiles.json";
pub const FACTORY: &str = "layers-factory.json";
pub const NAMES: &str = "layer-names.json";
const LAYERS_BIN: &str = "layers.bin";
/// The old host's settings, for where WLED is.
pub const OLD_HOST: &str = "qmk-hid-host.json";
/// In a backup: what the keyboard's set to, which it doesn't have in a file.
pub const SETTINGS: &str = "keyboard.json";
/// The note that a save is under way: each file's crc, before and after.
const NOTE: &str = "arc-save.json";
/// The first version of the firmware's layers with a file for each.
pub const LAYER_FILES: u8 = 14;
/// The version from which an encoder can show the computer's volume.
pub const VOLUME: u8 = 16;
/// And from which the leds after the volume can be one colour.
const VOLUME_REST: u8 = 17;
/// And from which a ball has a speed of its own for scrolling.
const SCROLL_SPEED: u8 = 18;
/// The version of `Haptic` from which an LRA's timing can be set.
const MOTOR_TIMING: u8 = 3;
/// How often the keyboard is asked whether its storage is there yet.
const WHILE_STARTING: Duration = Duration::from_millis(250);

/// The files that a setup is in, and what the note calls them.
const NOTED: [(&str, &str); 3] = [("layers", LAYERS), ("apps", APPS), ("oldHost", OLD_HOST)];

/// The versions of a file that the keyboard keeps besides the last one.
const VERSIONS: u8 = 5;

/// A file from the keyboard.
pub struct Fetched {
    pub bytes: Vec<u8>,
    /// it's the last version of it that the keyboard has
    pub is_last: bool,
}

type Work = Box<dyn FnOnce(&mut Keeper) -> Result<(), Trouble> + Send>;

/// What the thread for a keyboard's files is asked to do.
pub enum Job {
    Save(Save),
    WriteOther(OtherHalf),
    /// something for an install, which hears by itself how it went
    Do(Work),
}

/// Some changes to save, and who wants to hear how it went.
pub struct Save {
    pub changes: Vec<Change>,
    pub reply: Sender<Result<Saved, NotSaved>>,
}

/// The keyboard has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    /// what's in it that the boards can't use
    pub problems: Vec<Problem>,
    /// the keyboard starts again now, to go by its new settings
    pub restarts: bool,
}

/// The keyboard has what it had before, or the reason says what it has.
#[derive(Clone, Debug, PartialEq)]
pub enum NotSaved {
    /// what can't go in: another computer changed it since the edit began, or it's wrong
    Refused(Vec<(Place, Refused)>),
    Failed(String),
}

impl NotSaved {
    /// For what a board can't use, if there's any.
    pub fn broken(problems: Vec<Problem>) -> Option<NotSaved> {
        let refused: Vec<_> = problems.into_iter().map(|Problem { at, why }| (at, Refused::Wrong(why))).collect();
        (!refused.is_empty()).then_some(NotSaved::Refused(refused))
    }
}

pub struct Keeper<'a> {
    pub shared: &'a Shared,
    pub key: u64,
    pub line: &'a Line,
    pub files: Files<'a>,
    jobs: Receiver<Job>,
    /// when the last one was begun
    asked: Instant,
    /// the last live edit's number, or the last layer's that was sent by itself
    pub live: u8,
    /// the last one whose files are on the keyboard
    finished: Option<u8>,
    /// a live edit that isn't, and since when
    left_behind: Option<(u8, Instant)>,
    /// `layers.bin`, or whatever its layers are in, has been sent again as the keyboard didn't use it
    pub is_sent_again: bool,
    /// what was said last about the halves' switches
    same_side: Option<&'static str>,
    /// where its settings are in its memory. `None` until it's been asked, and empty if it has them in another way
    fields: Option<Vec<Field>>,
    /// with those that don't count here
    all_fields: Vec<Field>,
    /// it has new settings, but didn't start again when it was asked to
    is_behind: bool,
    /// when it first refused something about its files as if it had no storage
    refused: Option<Instant>,
}

/// How a save went, and after how many ms it showed. A failure of the thread's own work is a [`Trouble`].
pub type Outcome = Result<Result<Option<f32>, String>, Trouble>;

/// The halves' own switches say which is which, and the keys go by that. Only firmware from 6.1 says it for both.
fn both_set_to(is_left: bool) -> &'static str {
    match is_left {
        true => {
            "both halves are set to left. Move the left/right switch on the right one, then unplug the keyboard and plug it in"
        }
        false => {
            "both halves are set to right. Move the left/right switch on the left one, then unplug the keyboard and plug it in"
        }
    }
}

impl<'a> Keeper<'a> {
    pub fn new(shared: &'a Shared, key: u64, line: &'a Line, jobs: Receiver<Job>) -> Keeper<'a> {
        let files = Files::new(line, &shared.timing, shared.host.name());
        Keeper {
            shared,
            key,
            line,
            files,
            jobs,
            asked: Instant::now(),
            live: seed() as u8,
            finished: None,
            left_behind: None,
            is_sent_again: false,
            same_side: None,
            fields: None,
            all_fields: vec![],
            is_behind: false,
            refused: None,
        }
    }

    /// Until the keyboard's gone or the engine stops.
    pub fn run(mut self) {
        let mut again = Again::new(&self.shared.timing);
        while let Err(Trouble::Failed(why)) = self.work() {
            again.failed(self.shared, self.key, &why);
            // no more of them come in now
            for job in self.jobs.try_iter() {
                match job {
                    Job::Save(save) => _ = save.reply.send(Err(NotSaved::Failed(why.clone()))),
                    Job::WriteOther(other) => _ = other.reply.send(Err(NotWritten::NotBegun(why.clone()))),
                    // whoever waits for it hears that nothing comes
                    Job::Do(_) => {}
                }
            }
            if again.wait(self.shared, self.key, self.line).is_err() {
                return;
            }
        }
    }

    pub fn id(&self) -> Option<String> {
        self.shared.desk().seat(self.key)?.id().map(String::from)
    }

    pub fn log(&self, level: Level, tags: Tags, text: &str) {
        self.shared.log(self.id().as_deref(), level, tags, text);
    }

    fn work(&mut self) -> Result<(), Trouble> {
        let ident = self.shared.greet(self.key, self.line)?;
        if ident.is_too_old() {
            return Err(too_old(&ident));
        }
        self.ask_halves()?;
        self.do_installs()?;
        let board = self.ask_board()?;
        self.wait_for_storage()?;
        let mut loaded = if board.has_layer_files { self.open_each(board)? } else { self.open_older(board)? };
        self.back_up(&loaded);
        self.ask_builds()?;

        let mut next_check = Instant::now() + self.shared.timing.check;
        loop {
            self.line.works();
            match self.jobs.recv_timeout(next_check.saturating_duration_since(Instant::now())) {
                Ok(Job::Save(save)) => self.start_save(save, &mut loaded)?,
                Ok(Job::WriteOther(other)) => self.write_other(other)?,
                Ok(Job::Do(work)) => work(self)?,
                Err(RecvTimeoutError::Timeout) => {
                    self.check(&mut loaded)?;
                    next_check = Instant::now() + self.shared.timing.check;
                }
                Err(RecvTimeoutError::Disconnected) => return Err(Trouble::Gone),
            }
        }
    }

    /// Right after its flash, a half does what's left of the install before anything else. Its storage takes several
    /// seconds to be there, and nothing of an install needs it. Older firmware does: it sends the other half's from a file.
    fn do_installs(&mut self) -> Result<(), Trouble> {
        let sends_itself = self.shared.desk().seat(self.key).is_some_and(|seat| seat.sends_itself());
        if !sends_itself || !self.is_awaited() {
            return Ok(());
        }
        // with these it's known later where this firmware has its settings
        self.ask_fields()?;
        self.is_for_install(true);
        self.log(Level::Info, &[Tag::Firmware], "it's back, and the install goes on before its files are read");
        let mut said = String::new();
        let result = loop {
            if !self.is_awaited() {
                break Ok(());
            }
            self.line.works();
            let done = match self.jobs.recv_timeout(self.shared.timing.look / 5) {
                Ok(Job::Save(save)) => {
                    _ = save.reply.send(Err(NotSaved::Failed("it's getting its firmware".into())));
                    Ok(())
                }
                Ok(Job::WriteOther(other)) => self.write_other(other),
                Ok(Job::Do(work)) => work(self),
                Err(RecvTimeoutError::Timeout) => self.ask_who_is_there(),
                Err(RecvTimeoutError::Disconnected) => Err(Trouble::Gone),
            };
            match done {
                Ok(()) => {}
                Err(Trouble::Gone) => break done,
                // it has only just started, so the next one can work. The install itself doesn't wait forever
                Err(Trouble::Failed(why)) if why != said => {
                    self.log(Level::Warning, &[Tag::Firmware], &format!("asked again, as it has just started: {why}"));
                    said = why;
                }
                Err(Trouble::Failed(_)) => {}
            }
        };
        self.is_for_install(false);
        result
    }

    /// By an install.
    fn is_awaited(&self) -> bool {
        let mut desk = self.shared.desk();
        let serial = desk.seat(self.key).map(|seat| seat.found.serial.clone());
        !desk.is_closing && serial.is_some() && desk.awaited == serial
    }

    fn ask_who_is_there(&self) -> Result<(), Trouble> {
        if !self.has_heard_other() {
            self.ask_halves()?;
        }
        self.ask_builds()
    }

    fn is_for_install(&self, is_it: bool) {
        self.shared.change(|desk| {
            if let Some(seat) = desk.seat(self.key) {
                seat.is_for_install = is_it;
            }
        });
    }

    /// It's done with something that nothing else could go beside.
    pub fn goes_on(&self) {
        self.shared.change(|desk| {
            if let Some(seat) = desk.seat(self.key) {
                seat.stage = if seat.is_for_install { Stage::Loading } else { Stage::Ready };
            }
        });
    }

    fn open_older(&mut self, board: Board) -> Result<Arc<Loaded>, Trouble> {
        let has_note = self.undo_half_a_save()?;
        let loaded = self.load(board)?;
        self.publish(&loaded);
        self.send_layers_bin(&loaded, false)?;
        if has_note && self.info()?.live > 0 { self.drop_live_edits(&loaded) } else { Ok(loaded) }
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

    pub fn info(&self) -> Result<wire::layers::Info, Trouble> {
        need(self.line, self.shared.timing.answer, ask_info(self.line.number())).map(|reply| read_info(&reply))
    }

    fn ask_board(&self) -> Result<Board, Trouble> {
        let wait = self.shared.timing.answer;
        let ident = self.shared.desk().seat(self.key).and_then(|seat| seat.ident.clone());
        let version = |of| ident.as_ref().map_or(0, |ident| ident.feature(of));
        let [has_layer_files, shows_volume, has_volume_rest, has_scroll_speed] =
            [LAYER_FILES, VOLUME, VOLUME_REST, SCROLL_SPEED].map(|from| version(Feature::Layers) >= from);
        let ask = if has_layer_files { layers::ask_keycode } else { push::ask_keycode };
        let keycodes = while_it("ask for its keycodes", own_keycodes(self.line, wait, ask))?;
        let info = self.info()?;
        let name = |number| need(self.line, wait, ask_name(number, self.line.number())).map(|reply| read_name(&reply));
        let layers = (0..info.layers).map(name).collect::<Result<_, _>>()?;
        Ok(Board {
            layout_id: info.layout_id,
            layers,
            keycodes,
            has_layer_files,
            shows_volume,
            has_volume_rest,
            has_scroll_speed,
            has_motor_timing: version(Feature::Haptic) >= MOTOR_TIMING,
            pedals: None,
        })
    }

    /// Right after its start it refuses as if it had no storage, and one that has none does so for good. So that only
    /// counts after a while, which isn't waited for again when the work starts over.
    fn wait_for_storage(&mut self) -> Result<(), Trouble> {
        loop {
            match self.files.info() {
                Ok(info) if info.has_failed => {
                    return Err(Trouble::Failed("its storage doesn't work, so it only has what's built in".into()));
                }
                Ok(info) if info.is_ready => {
                    let storage = Some((info.used_kb, info.total_kb));
                    self.shared.change(|desk| desk.seat(self.key).map(|seat| seat.storage = storage));
                    return Ok(());
                }
                Ok(_) => {}
                Err(why @ files::Error::Refused(storage::Refused::NoStorage)) => {
                    if self.refused.get_or_insert_with(Instant::now).elapsed() > self.shared.timing.storage {
                        return Err(why.into());
                    }
                }
                Err(why) => return Err(why.into()),
            }
            self.shared.pause(self.key, self.line, WHILE_STARTING.min(self.shared.timing.check))?;
            // they meet about a second after the start. Until then the right half doesn't know which keyboard it's of
            if !self.has_heard_other() {
                self.ask_halves()?;
            }
        }
    }

    fn has_heard_other(&self) -> bool {
        let halves = |seat: &crate::desk::Seat| seat.halves.as_ref().is_some_and(|halves| halves.other.is_some());
        self.shared.desk().seat(self.key).is_some_and(|seat| halves(seat))
    }

    /// Reads some files, or takes this computer's copies of the ones that it has already. A file can have a crc that it
    /// has to have. Then it's an earlier version of it, if the last one is another.
    pub fn fetch(&self, wanted: &[(&str, Option<u32>)]) -> Result<Vec<Option<Fetched>>, Trouble> {
        let mut all = Vec::new();
        for (name, crc) in wanted {
            let ask = |version| while_it(&format!("read {name}"), self.files.meta(name, version));
            let last = ask(0)?;
            let is_it = |meta: &Meta| crc.is_none_or(|crc| crc == meta.crc);
            let mut found = last.clone().filter(is_it).map(|meta| (0, meta));
            let is_earlier = last.is_some() && found.is_none();
            for version in (1..=VERSIONS).filter(|_| is_earlier) {
                let Some(meta) = ask(version)? else { break };
                if is_it(&meta) {
                    found = Some((version, meta));
                    break;
                }
            }
            let copy = match (&found, crc) {
                (Some((_, meta)), _) => self.shared.store.copy(name, meta),
                (None, Some(crc)) => self.shared.store.copy_with(name, *crc),
                (None, None) => None,
            };
            // the wrong one is better than none
            let found = found.or(last.filter(|_| copy.is_none()).map(|meta| (0, meta)));
            all.push((*name, found, copy));
        }
        let missing = |(_, found, copy): &(_, Option<(u8, Meta)>, Option<Vec<u8>>)| match (found, copy) {
            (Some((_, meta)), None) => meta.size as usize,
            _ => 0,
        };
        let of: usize = all.iter().map(missing).sum();
        let progress = Progress::new(self.shared, self.id(), of);
        if of > 0 {
            self.files.show_bar(0, of)?;
        }
        let mut out = Vec::new();
        for (name, found, copy) in all {
            let is_last = found.as_ref().is_some_and(|(version, _)| *version == 0);
            let bytes = match (found, copy) {
                (_, Some(copy)) => copy,
                (Some((version, meta)), None) => {
                    let read = self.files.read(name, version, &meta, &|bytes| progress.moved(bytes));
                    let bytes = while_it(&format!("read {name}"), read)?;
                    self.shared.keep(self.shared.store.keep_copy(name, &bytes));
                    bytes
                }
                (None, None) => {
                    out.push(None);
                    continue;
                }
            };
            out.push(Some(Fetched { bytes, is_last }));
        }
        if of > 0 {
            self.files.end_bar(true)?;
        }
        Ok(out)
    }

    fn load(&mut self, board: Board) -> Result<Arc<Loaded>, Trouble> {
        let names = [LAYERS, APPS, OLD_HOST];
        let found = self.fetch(&names.map(|name| (name, None)))?;
        let there = names.into_iter().zip(found).filter_map(|(name, file)| Some((name.to_string(), file?.bytes)));
        let texts: Texts = there.collect();
        if !texts.contains_key(LAYERS) {
            return Err(Trouble::Failed(format!("it has no {LAYERS}")));
        }
        self.load_from(texts, board)
    }

    /// The setup that these files are, with what else the keyboard says about itself.
    pub fn load_from(&mut self, texts: Texts, board: Board) -> Result<Arc<Loaded>, Trouble> {
        let mut found = self.fetch(&[(NAMES, None), (FACTORY, None)])?.into_iter();
        let mut need = |name: &str| {
            let file = found.next().flatten().ok_or_else(|| Trouble::Failed(format!("it has no {name}")));
            file.map(|file| file.bytes)
        };
        let (names, factory, os) = (need(NAMES)?, need(FACTORY)?, self.shared.host.os());
        let store = &self.shared.store;
        let older = |loaded: &Loaded| Some(store.older_templates(loaded.factory().template.as_ref()?));
        let read = |older: &[Vec<u8>]| Loaded::read(&names, &factory, older, texts.clone(), board.clone(), os);
        let loaded = read(&[]).map_err(Trouble::Failed)?;
        if let Some(template) = &loaded.factory().template {
            self.shared.keep(store.keep_template(template, &factory));
        }
        let older = older(&loaded).unwrap_or_default();
        let loaded = if older.is_empty() { loaded } else { read(&older).map_err(Trouble::Failed)? };
        let settings = self.ask_settings()?;
        Ok(Arc::new(settings.map_or(loaded.clone(), |settings| loaded.with_settings(&settings))))
    }

    /// From now on this is the keyboard's setup, for everyone.
    pub fn publish(&self, loaded: &Arc<Loaded>) {
        let id = self.shared.change(|desk| {
            let seat = desk.seat(self.key)?;
            seat.loaded = Some(loaded.clone());
            seat.stage = Stage::Ready;
            let id = seat.id().map(String::from);
            desk.setups.extend(id.clone().map(|id| (id, loaded.clone())));
            id
        });
        if let Some(board) = id {
            self.shared.host.hear(Event::Setup { board });
        }
    }

    pub fn back_up(&self, loaded: &Loaded) {
        if let Some(id) = self.id() {
            self.shared.keep(self.shared.store.back_up(&id, &loaded.backup()));
        }
    }

    /// Asks for the halves' firmware.
    pub fn ask_builds(&self) -> Result<(), Trouble> {
        ask_builds(self.shared, self.key, self.line, &self.all_fields)
    }

    /// Where its settings are in its memory. Another firmware can have them elsewhere.
    fn ask_fields(&mut self) -> Result<Vec<Field>, Trouble> {
        if let Some(fields) = &self.fields {
            return Ok(fields.clone());
        }
        let mut all = Vec::new();
        for index in 0..=u8::MAX {
            let ask = ask_field(index, self.line.number());
            let (count, field) = read_field(&need(self.line, self.shared.timing.answer, ask)?);
            if index >= count {
                break;
            }
            all.push(field);
        }
        self.all_fields = all.clone();
        all.retain(|field| FIELDS.contains(&(&field.name, field.size)));
        all.sort_by_key(|field| field.at);
        let has = |name: &str| all.iter().any(|field| field.name == name);
        if !FIELDS.iter().all(|(name, _)| has(name) || NEWER.contains(name)) {
            self.log(Level::Warning, &[Tag::Boards], "it has its settings in a way that this version doesn't know");
            all.clear();
        }
        self.fields = Some(all.clone());
        Ok(all)
    }

    /// What the keyboard's set to. `None` if it has that in a way that's new.
    fn ask_settings(&mut self) -> Result<Option<KeyboardSettings>, Trouble> {
        let fields = self.ask_fields()?;
        let end = |field: &Field| field.at as usize + field.size as usize;
        let (mut memory, mut rest) = (Memory::new(), &fields[..]);
        // those that are near each other come in one go
        while let Some(first) = rest.first() {
            let count = rest.iter().take_while(|field| end(field) - first.at as usize <= MOST_READ).count();
            let (now, later) = rest.split_at(count);
            let size = now.iter().map(end).max().expect("there's at least one") - first.at as usize;
            let ask = ask_memory(first.at, size as u8, self.line.number());
            let bytes = read_memory(&need(self.line, self.shared.timing.answer, ask)?);
            let bytes = bytes.ok_or_else(|| Trouble::Failed("it doesn't say what it's set to".into()))?;
            for field in now {
                let (name, _) = FIELDS.into_iter().find(|(name, _)| *name == field.name).expect("only those are kept");
                let at = (field.at - first.at) as usize;
                memory.insert(name, bytes[at..at + field.size as usize].into());
            }
            rest = later;
        }
        Ok((!fields.is_empty()).then(|| read_settings(&memory)))
    }

    /// They can change on the keyboard's own screen too.
    fn look_at_settings(&mut self, loaded: &mut Arc<Loaded>) -> Result<(), Trouble> {
        let Some(settings) = self.ask_settings()? else { return Ok(()) };
        let new = loaded.with_settings(&settings);
        if (new.has_settings, &new.setup.keyboard) != (loaded.has_settings, &loaded.setup.keyboard) {
            *loaded = Arc::new(new);
            self.publish(loaded);
        }
        Ok(())
    }

    /// Writes what's new in the keyboard's settings. It goes by them once it starts again.
    fn write_settings(&mut self, from: &KeyboardSettings, to: &KeyboardSettings) -> Result<(), Trouble> {
        let fields = self.ask_fields()?;
        let (old, new) = (memory(from), memory(to));
        if fields.is_empty() {
            return Err(Trouble::Failed("this version doesn't know where they are in its memory".into()));
        }
        for field in fields {
            let name = field.name.as_str();
            if let Some(bytes) = new.get(name).filter(|bytes| old.get(name) != Some(bytes)) {
                let ask = write_memory(field.at, bytes, self.line.number());
                if !is_written(&need(self.line, self.shared.timing.answer, ask)?) {
                    return Err(Trouble::Failed("it doesn't take them".into()));
                }
            }
        }
        let has = self.ask_settings()?.as_ref().map(memory);
        if has == Some(new) { Ok(()) } else { Err(Trouble::Failed("it doesn't keep them".into())) }
    }

    /// Lets the keyboard start again, as it only reads its settings then. Says whether it does.
    fn restart(&mut self) -> bool {
        // before it's asked, as it can be gone as soon as that
        let until = Instant::now() + self.shared.timing.restart;
        self.shared.change(|desk| desk.restarts(self.key, until, Stage::Restarting));
        let asked = need(self.line, self.shared.timing.answer, restart(self.line.number()));
        let is_starting = match asked {
            Ok(reply) => restarts(&reply),
            // it was faster than its answer
            Err(Trouble::Gone) => true,
            Err(Trouble::Failed(_)) => false,
        };
        self.is_behind = !is_starting;
        if is_starting {
            self.log(Level::Info, &[Tag::Saving], "it starts again, to go by its new settings");
        } else {
            self.log(Level::Warning, &[Tag::Saving], "it has new settings, but doesn't start again to go by them");
            self.goes_on();
        }
        is_starting
    }

    /// All of the memory with this half's settings, and where each is in it.
    pub fn all_memory(&mut self) -> Result<(Vec<Field>, Vec<u8>), Trouble> {
        self.ask_fields()?;
        let end =
            self.all_fields.iter().map(|field| usize::from(field.at) + usize::from(field.size)).max().unwrap_or(0);
        let mut memory = Vec::with_capacity(end);
        while memory.len() < end {
            let size = MOST_READ.min(end - memory.len());
            let ask = ask_memory(memory.len() as u16, size as u8, self.line.number());
            let bytes = read_memory(&need(self.line, self.shared.timing.answer, ask)?);
            memory.extend(bytes.ok_or_else(|| Trouble::Failed("it doesn't say what it's set to".into()))?);
        }
        Ok((self.all_fields.clone(), memory))
    }

    /// Writes some of it, each at its place, and lets the half start again.
    pub fn write_memory(&mut self, writes: &[(u16, Vec<u8>)]) -> Result<(), Trouble> {
        for (at, bytes) in writes {
            for (piece, bytes) in bytes.chunks(MOST_WRITTEN).enumerate() {
                let ask = write_memory(at + (piece * MOST_WRITTEN) as u16, bytes, self.line.number());
                if !is_written(&need(self.line, self.shared.timing.answer, ask)?) {
                    return Err(Trouble::Failed("it doesn't take its settings".into()));
                }
            }
        }
        match self.restart() {
            true => Ok(()),
            false => Err(Trouble::Failed("it doesn't start again to go by its settings".into())),
        }
    }

    /// Only for an install, which the user has asked for.
    pub fn start_bootloader(&mut self) -> Result<(), Trouble> {
        let until = Instant::now() + self.shared.timing.flash_by_hand;
        self.shared.change(|desk| desk.restarts(self.key, until, Stage::Flashing));
        let refused = match need(self.line, self.shared.timing.answer, start_bootloader(self.line.number())) {
            // it was faster than its answer
            Err(Trouble::Gone) => return Ok(()),
            Ok(reply) if restarts(&reply) => return Ok(()),
            Ok(_) => Trouble::Failed("it refuses".into()),
            Err(why) => why,
        };
        self.shared.set_stage(self.key, Stage::Ready);
        Err(refused)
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

    fn start_save(&mut self, Save { changes, reply }: Save, loaded: &mut Arc<Loaded>) -> Result<(), Trouble> {
        self.asked = Instant::now();
        let result = self.save(&changes, loaded);
        _ = reply.send(match &result {
            Ok(done) => done.clone(),
            Err(why) => Err(NotSaved::Failed(why.to_string())),
        });
        if result?.is_ok_and(|saved| saved.restarts) {
            // it's gone in a moment, and this thread with it
            self.shared.pause(self.key, self.line, self.shared.timing.restart)?;
            self.log(Level::Warning, &[Tag::Saving], "it said that it starts again, but it's still there");
            self.is_behind = true;
            self.shared.set_stage(self.key, Stage::Ready);
        }
        Ok(())
    }

    fn save(&mut self, changes: &[Change], loaded: &mut Arc<Loaded>) -> Result<Result<Saved, NotSaved>, Trouble> {
        self.reload_if_changed(loaded)?;
        if changes.iter().any(|change| matches!(change.at, Place::Keyboard(_))) {
            self.look_at_settings(loaded)?;
        }
        let pedals = self.shared.pedals();
        let new = match loaded.look(pedals.as_ref(), |look| apply(look, changes)) {
            Ok(setup) => match loaded.with_setup(&setup) {
                Ok(new) => new,
                // nothing's wrong with the keyboard
                Err(why) => return Ok(Err(NotSaved::Failed(why))),
            },
            Err(refused) => return Ok(Err(NotSaved::Refused(refused))),
        };
        if new.locks_out() {
            return Ok(Err(NotSaved::Failed(LOCKS_OUT.into())));
        }
        if let Some(why) = NotSaved::broken(new.broken_since(loaded, pedals.as_ref())) {
            return Ok(Err(why));
        }
        self.put(new, loaded)
    }

    fn put(&mut self, new: Loaded, loaded: &mut Arc<Loaded>) -> Result<Result<Saved, NotSaved>, Trouble> {
        let (is, wanted) = (loaded.setup.keyboard.clone(), new.setup.keyboard.clone());
        let (is_new, needs_restart) = (new.texts != loaded.texts, is.needs_restart(&wanted));
        // the files come first, as they take a while. Its settings are there at once
        let mut shown = None;
        if is_new {
            let new = Arc::new(new.with_settings(&is));
            let written = match new.board.has_layer_files {
                true => self.write_each(&new, loaded),
                false => self.write(&new, loaded),
            };
            match written? {
                Ok(when) => shown = when,
                Err(why) => return Ok(Err(NotSaved::Failed(why))),
            }
        }
        if needs_restart {
            if let Err(why) = while_it("write its settings", self.write_settings(&is, &wanted)) {
                let Trouble::Failed(why) = why else { return Err(why) };
                let why = if is_new { format!("the rest is saved, but it {why}") } else { why };
                self.log(Level::Error, &[Tag::Saving], &format!("a save failed: {why}"));
                self.look_at_settings(loaded)?;
                return Ok(Err(NotSaved::Failed(why)));
            }
            *loaded = Arc::new(loaded.with_settings(&wanted));
            self.publish(loaded);
        }
        if is_new || needs_restart {
            self.back_up(loaded);
            if let Some(board) = self.id() {
                self.shared.host.hear(Event::Saved { board, shown, ms: self.ms() });
            }
        }
        let problems = loaded.problems(self.shared.pedals().as_ref());
        Ok(Ok(Saved { problems, restarts: needs_restart && self.restart() }))
    }

    /// Shows a new setup and writes its files. If that fails, everything's as it was. Says when it showed.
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
                self.log(Level::Error, &[Tag::Saving], &format!("a save failed: {why}"));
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
        Ok(Ok(shown))
    }

    pub fn ms(&self) -> f32 {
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
            self.log(
                Level::Info,
                &[Tag::Saving],
                &format!("an edit shows once its files are saved, not before ({why})"),
            );
        }
        Ok(taken == Some(LiveTaken::Yes))
    }

    /// `layers.bin` follows `layers.json` at once: without it the keyboard would start with only what's built in.
    fn write_files(&self, old: &Loaded, new: &Loaded) -> Result<(), Trouble> {
        let bin = new.layers_bin();
        let (mut all, mut note, mut count) = (Vec::<(&str, Vec<u8>)>::new(), json!({}), 0);
        for (key, name) in NOTED {
            let text = |of: &'_ Loaded| of.texts.get(name).cloned().unwrap_or_default();
            let (old, new) = (text(old), text(new));
            note[key] = json!([crc32(&old), crc32(&new)]);
            if old != new {
                count += 1;
                all.push((name, new));
                all.extend((name == LAYERS).then(|| (LAYERS_BIN, bin.clone())));
            }
        }
        self.with_bar(all.iter().map(|(_, bytes)| bytes.len()).sum(), |progress| {
            if count > 1 {
                while_it("start the save", self.files.write(NOTE, note.to_string().as_bytes(), &|_| {}))?;
            }
            all.iter().try_for_each(|(name, bytes)| self.write_file(name, bytes, progress))?;
            if count > 1 {
                while_it("finish the save", self.files.delete(NOTE))?;
            }
            Ok(())
        })
    }

    /// Writes some files with a bar on the keyboard and in the app, for this many bytes.
    pub fn with_bar(&self, of: usize, write: impl FnOnce(&Progress) -> Result<(), Trouble>) -> Result<(), Trouble> {
        let progress = Progress::new(self.shared, self.id(), of);
        let result = self.files.show_bar(of, 0).map_err(Trouble::from).and_then(|()| write(&progress));
        if !matches!(result, Err(Trouble::Gone)) {
            self.files.end_bar(result.is_ok())?;
        }
        result
    }

    pub fn write_file(&self, name: &str, bytes: &[u8], progress: &Progress) -> Result<(), Trouble> {
        let written = self.files.write(name, bytes, &|bytes| progress.moved(bytes));
        while_it(&format!("write {name}"), written)?;
        self.shared.keep(self.shared.store.keep_copy(name, bytes));
        Ok(())
    }

    /// Puts the old files back if a save was cut off between two of them. Says whether one was cut off at all.
    pub fn undo_half_a_save(&self) -> Result<bool, Trouble> {
        let Some(meta) = self.files.meta(NOTE, 0)? else { return Ok(false) };
        let note = self.files.read(NOTE, 0, &meta, &|_| {})?;
        let note: Value = serde_json::from_slice(&note).unwrap_or_default();
        let crc = |key: &str, at: usize| note[key][at].as_u64().and_then(|crc| u32::try_from(crc).ok());
        let (mut is_new, mut is_old) = (Vec::new(), false);
        for (key, name) in NOTED {
            // an earlier version of this app has only noted two of them
            let (Some(before), Some(after)) = (crc(key, 0), crc(key, 1)) else { continue };
            let has = self.files.meta(name, 0)?.map_or(crc32(b""), |meta| meta.crc);
            is_new.extend((before != after && has == after).then_some((name, before)));
            is_old |= before != after && has == before;
        }
        if is_old && !is_new.is_empty() {
            self.log(Level::Warning, &[Tag::Saving], "a save was cut off halfway, so the setup before it is put back");
            for (name, before) in is_new {
                let put_back = match before == crc32(b"") {
                    // it wasn't there
                    true => self.files.delete(name).map(|_| ()),
                    false => self.files.write(name, &self.version_of(name, before)?, &|_| {}),
                };
                while_it(&format!("put {name} back"), put_back)?;
            }
        }
        while_it("take the note away", self.files.delete(NOTE))?;
        Ok(true)
    }

    /// An earlier version of a file, which the keyboard keeps itself.
    fn version_of(&self, name: &str, crc: u32) -> Result<Vec<u8>, Trouble> {
        for version in 1..=VERSIONS {
            let Some(meta) = self.files.meta(name, version)? else { break };
            if meta.crc == crc {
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
        self.log(Level::Info, &[Tag::Saving], "the keyboard shows an edit that was never saved, so that's taken back");
        let mut texts = loaded.texts.clone();
        let layers = texts.entry(LAYERS.into()).or_default();
        match layers.ends_with(b"\n\n") {
            true => _ = layers.pop(),
            false => layers.push(b'\n'),
        }
        let new = Arc::new(loaded.with_texts(texts).map_err(Trouble::Failed)?);
        self.publish(&new);
        self.write_files(loaded, &new)?;
        self.left_behind = None;
        Ok(new)
    }

    /// Whether the keyboard has a file with these contents, or none if it's to have none.
    pub fn has_file(&self, name: &str, contents: Option<&Vec<u8>>) -> Result<bool, Trouble> {
        let has = self.files.meta(name, 0)?.map(|meta| (meta.size as usize, meta.crc));
        Ok(has == contents.map(|bytes| (bytes.len(), crc32(bytes))))
    }

    fn reload_if_changed(&mut self, loaded: &mut Arc<Loaded>) -> Result<(), Trouble> {
        if loaded.board.has_layer_files {
            return self.reopen_if_changed(loaded);
        }
        let mut is_same = true;
        for name in [LAYERS, APPS, OLD_HOST] {
            is_same &= self.has_file(name, loaded.texts.get(name))?;
        }
        if is_same {
            return Ok(());
        }
        self.log(Level::Info, &[Tag::Layers], "its files changed, so they're read again");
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
        self.look_at_settings(loaded)?;
        self.ask_builds()?;

        let same_side = self.shared.desk().seat(self.key).and_then(|seat| match &seat.builds {
            [Some(one), Some(other)] if one.is_left == other.is_left => Some(one.is_left),
            _ => None,
        });
        let same_side = same_side.map(both_set_to);
        if let Some(why) = same_side.filter(|_| self.same_side != same_side) {
            self.log(Level::Warning, &[Tag::Boards], why);
        }
        self.same_side = same_side;

        let mut warning = match info.status {
            Some(Status::SafeStart) => Some("it was started without its layers, with the safe start key"),
            Some(Status::Refused) => Some("it doesn't take its layers: no key leads to its bootloader"),
            _ => None,
        };
        // it has them when they're from the same layers.json, or are about to be
        let is_in_use = match loaded.board.has_layer_files {
            true => warning.is_some() || self.is_in_use(loaded)?,
            false => info.from == loaded.crc() || info.status == Some(Status::Pending),
        };
        if is_in_use {
            self.is_sent_again = false;
        } else if warning.is_none() && !self.is_sent_again {
            self.log(
                Level::Warning,
                &[Tag::Layers],
                &format!("the keyboard doesn't use its layers ({:?}), so it gets them again", info.status),
            );
            self.is_sent_again = true;
            match loaded.board.has_layer_files {
                true => self.send_again(loaded)?,
                false => self.send_layers_bin(loaded, true)?,
            }
        } else if warning.is_none() {
            warning = Some("it doesn't use its layers, though they're there");
        }
        if self.is_behind {
            warning = warning.or(Some("it goes by its new settings once it's been unplugged and plugged in again"));
        }
        // nothing about its layers says why a half's keys are wrong
        let warning = same_side.or(warning);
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
pub struct Progress<'a> {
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
