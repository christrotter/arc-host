//! What the service keeps on this computer: copies of the files that keyboards have, so that they don't have to be read
//! each time, the last versions of each keyboard's setup for Restore, the templates that their firmware was built with,
//! and which keyboard was in use.
//!
//! None of it is ever a source. A copy is used only when the keyboard says that it has exactly that file, a backup only
//! when the user restores it, and a template only to tell what's been changed since.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use model::{Pedals, Template};
use serde_json::{Value, json};
use wire::firmware::Field;
use wire::packet::crc32;
use wire::storage::Meta;

/// The copies of files that are kept, over all keyboards.
const COPIES: usize = 200;
const BACKUPS: usize = 25;

pub struct Store {
    folder: PathBuf,
    remembered: Mutex<Remembered>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Remembered {
    /// the keyboard that the user picked, and the one that was in use last, by their ids
    pub picked: Option<String>,
    pub last: Option<String>,
    /// what the pedals said about themselves, for while they're unplugged
    pub pedals: Option<Pedals>,
}

/// One version of a keyboard's setup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    /// in seconds since 1970
    pub time: u64,
    /// by name
    pub files: BTreeMap<String, Vec<u8>>,
}

/// What a half was set to before it got its firmware. It's kept until the half has that again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlashNote {
    pub time: SystemTime,
    /// the keyboard's id, and the half's serial
    pub board: String,
    pub serial: String,
    pub is_left: bool,
    /// of the firmware that it gets
    pub crc: u32,
    /// where the firmware that it had has its settings, and all of that memory
    pub fields: Vec<Field>,
    pub memory: Vec<u8>,
}

impl FlashNote {
    fn json(&self) -> Value {
        let seconds = self.time.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        let field = |field: &Field| json!([field.name, field.at, field.size, field.block, field.format]);
        json!({
            "time": seconds,
            "board": self.board,
            "serial": self.serial,
            "isLeft": self.is_left,
            "crc": self.crc,
            "fields": self.fields.iter().map(field).collect::<Vec<_>>(),
            "memory": self.memory,
        })
    }

    fn read(text: &[u8]) -> Option<FlashNote> {
        fn number<T: TryFrom<u64>>(value: &Value) -> Option<T> {
            value.as_u64()?.try_into().ok()
        }
        let all: Value = serde_json::from_slice(text).ok()?;
        let text = |value: &Value| value.as_str().map(String::from);
        let field = |field: &Value| {
            let (name, at, size) = (text(&field[0])?, number(&field[1])?, number(&field[2])?);
            Some(Field { name, at, size, block: number(&field[3])?, format: number(&field[4])? })
        };
        Some(FlashNote {
            time: UNIX_EPOCH + Duration::from_secs(all["time"].as_u64()?),
            board: text(&all["board"])?,
            serial: text(&all["serial"])?,
            is_left: all["isLeft"].as_bool()?,
            crc: number(&all["crc"])?,
            fields: all["fields"].as_array()?.iter().map(field).collect::<Option<_>>()?,
            memory: all["memory"].as_array()?.iter().map(number).collect::<Option<_>>()?,
        })
    }
}

/// Replaces a file at once, so nobody ever reads half of it.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    let new = path.with_added_extension("new");
    fs::write(&new, bytes)?;
    fs::rename(new, path)
}

/// A folder's entries, oldest first by the number that their names start with.
fn numbered(folder: &Path) -> Vec<(u64, PathBuf)> {
    let number = |path: &Path| path.file_name()?.to_str()?.split('-').next()?.parse().ok();
    let entries = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut all: Vec<_> = entries.filter_map(|path| Some((number(&path)?, path))).collect();
    all.sort();
    all
}

impl Remembered {
    fn read(value: &Value) -> Remembered {
        let text = |name: &str| value[name].as_str().map(String::from);
        let pedals = || {
            let keycodes = value["pedals"]["keycodes"].as_object()?;
            let keycodes = keycodes.iter().filter_map(|(name, n)| Some((name.clone(), n.as_u64()? as u16)));
            Some(Pedals {
                layout_id: value["pedals"]["layoutId"].as_u64()? as u32,
                keycodes: keycodes.collect(),
                takes_layers: value["pedals"]["takesLayers"] == true,
            })
        };
        Remembered { picked: text("picked"), last: text("last"), pedals: pedals() }
    }

    fn json(&self) -> Value {
        let pedals = |pedals: &Pedals| {
            let Pedals { layout_id, keycodes, takes_layers } = pedals;
            json!({"layoutId": layout_id, "keycodes": keycodes, "takesLayers": takes_layers})
        };
        let pedals = self.pedals.as_ref().map(pedals);
        json!({"picked": self.picked, "last": self.last, "pedals": pedals})
    }
}

impl Store {
    pub fn open(folder: PathBuf) -> Store {
        let text = fs::read(folder.join("boards.json")).unwrap_or_default();
        let remembered = serde_json::from_slice(&text).map_or_else(|_| Remembered::default(), |v| Remembered::read(&v));
        Store { folder, remembered: Mutex::new(remembered) }
    }

    pub fn remembered(&self) -> Remembered {
        self.remembered.lock().expect("nothing in here panics").clone()
    }

    pub fn remember(&self, change: impl FnOnce(&mut Remembered)) -> io::Result<()> {
        let mut remembered = self.remembered.lock().expect("nothing in here panics");
        let before = remembered.clone();
        change(&mut remembered);
        if *remembered == before {
            return Ok(());
        }
        write_whole(&self.folder.join("boards.json"), remembered.json().to_string().as_bytes())
    }

    fn copy_of(&self, name: &str, size: u32, crc: u32) -> PathBuf {
        self.folder.join("copies").join(format!("{crc:08x}-{size}-{name}"))
    }

    /// This computer's copy of a file that a keyboard has.
    pub fn copy(&self, name: &str, meta: &Meta) -> Option<Vec<u8>> {
        let bytes = fs::read(self.copy_of(name, meta.size, meta.crc)).ok()?;
        (bytes.len() == meta.size as usize && crc32(&bytes) == meta.crc).then_some(bytes)
    }

    /// The same for a file that the keyboard should have and hasn't, of which only the crc is known.
    pub fn copy_with(&self, name: &str, crc: u32) -> Option<Vec<u8>> {
        let all = fs::read_dir(self.folder.join("copies")).into_iter().flatten().flatten().map(|entry| entry.path());
        let size = |path: &Path| {
            let rest = path.file_name()?.to_str()?.strip_prefix(&format!("{crc:08x}-"))?;
            rest.strip_suffix(name)?.strip_suffix('-')?.parse::<u32>().ok()
        };
        let found = all.into_iter().find(|path| size(path).is_some())?;
        fs::read(found).ok().filter(|bytes| crc32(bytes) == crc)
    }

    pub fn keep_copy(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.copy_of(name, bytes.len() as u32, crc32(bytes));
        write_whole(&path, bytes)?;
        let modified = |path: &PathBuf| fs::metadata(path).and_then(|meta| meta.modified()).ok();
        let mut all: Vec<_> =
            fs::read_dir(path.parent().expect("it's in a folder"))?.flatten().map(|e| e.path()).collect();
        all.sort_by_key(modified);
        let too_many = all.len().saturating_sub(COPIES);
        all.iter().take(too_many).try_for_each(fs::remove_file)
    }

    /// Every version of a template that a keyboard's firmware has come with, apart from this one.
    pub fn older_templates(&self, than: &Template) -> Vec<Vec<u8>> {
        let is_one = |path: &PathBuf| {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            name.starts_with(&format!("{}-", than.id)) && *path != self.template(than)
        };
        let all = fs::read_dir(self.folder.join("templates")).into_iter().flatten().flatten().map(|entry| entry.path());
        all.filter(is_one).filter_map(|path| fs::read(path).ok()).collect()
    }

    fn template(&self, Template { id, version }: &Template) -> PathBuf {
        self.folder.join("templates").join(format!("{id}-{version}.json"))
    }

    /// The flash after this one takes it off the keyboard.
    pub fn keep_template(&self, template: &Template, bytes: &[u8]) -> io::Result<()> {
        let is_name = |text: &String| text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        let path = self.template(template);
        match is_name(&template.id) && is_name(&template.version) && fs::read(&path).ok().as_deref() != Some(bytes) {
            true => write_whole(&path, bytes),
            false => Ok(()),
        }
    }

    fn flash_note(&self, serial: &str) -> PathBuf {
        self.folder.join("flashes").join(format!("{serial}.json"))
    }

    pub fn keep_flash(&self, note: &FlashNote) -> io::Result<()> {
        write_whole(&self.flash_note(&note.serial), note.json().to_string().as_bytes())
    }

    pub fn forget_flash(&self, serial: &str) -> io::Result<()> {
        match fs::remove_file(self.flash_note(serial)) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
            _ => Ok(()),
        }
    }

    pub fn flash_notes(&self) -> Vec<FlashNote> {
        let all = fs::read_dir(self.folder.join("flashes")).into_iter().flatten().flatten();
        all.filter_map(|entry| FlashNote::read(&fs::read(entry.path()).ok()?)).collect()
    }

    /// A keyboard's last versions, the newest last.
    pub fn backups(&self, board: &str) -> Vec<Backup> {
        let read = |(time, folder): (u64, PathBuf)| {
            let files = fs::read_dir(folder)
                .ok()?
                .flatten()
                .filter_map(|entry| Some((entry.file_name().into_string().ok()?, fs::read(entry.path()).ok()?)));
            Some(Backup { time, files: files.collect() })
        };
        numbered(&self.folder.join("backups").join(board)).into_iter().filter_map(read).collect()
    }

    /// Keeps a version of a keyboard's setup, unless it's the last one.
    pub fn back_up(&self, board: &str, files: &BTreeMap<String, Vec<u8>>) -> io::Result<()> {
        let folder = self.folder.join("backups").join(board);
        let last = self.backups(board).pop();
        if last.as_ref().is_some_and(|last| last.files == *files) {
            return Ok(());
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        let time = now.max(last.map_or(0, |last| last.time + 1));
        // under another name until all of it is there
        let new = folder.join("new");
        if new.exists() {
            fs::remove_dir_all(&new)?;
        }
        files.iter().try_for_each(|(name, bytes)| write_whole(&new.join(name), bytes))?;
        fs::rename(new, folder.join(time.to_string()))?;
        let all = numbered(&folder);
        all.iter().rev().skip(BACKUPS).try_for_each(|(_, old)| fs::remove_dir_all(old))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> Store {
        let folder = std::env::temp_dir().join(format!("arc-host-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        Store::open(folder)
    }

    fn meta(bytes: &[u8]) -> Meta {
        Meta { size: bytes.len() as u32, crc: crc32(bytes), mtime: 0, generation: 1, writer: String::new() }
    }

    #[test]
    fn only_the_last_versions_are_kept() {
        let store = store("backups");
        let files = |text: &str| BTreeMap::from([("layers.json".to_string(), text.as_bytes().to_vec())]);
        let all_texts: Vec<_> = (1..=30).map(|number| number.to_string()).collect();
        for text in all_texts.iter().map(String::as_str).chain(["30", "29"]) {
            store.back_up("BOARD", &files(text)).unwrap();
        }
        let all = store.backups("BOARD");
        let texts: Vec<_> = all.iter().map(|backup| backup.files["layers.json"].clone()).collect();
        let last = all_texts[6..].iter().map(String::as_str).chain(["29"]);
        assert_eq!(texts, last.map(|text| text.as_bytes().to_vec()).collect::<Vec<_>>());
        assert!(all.is_sorted_by_key(|backup| backup.time));
        assert_eq!(store.backups("OTHER"), []);
        fs::remove_dir_all(&store.folder).unwrap();
    }

    #[test]
    fn a_copy_is_only_used_for_the_same_file() {
        let store = store("copies");
        store.keep_copy("layers.json", b"some layers").unwrap();
        assert_eq!(store.copy("layers.json", &meta(b"some layers")).unwrap(), b"some layers");
        assert_eq!(store.copy("layers.json", &meta(b"others")), None);
        assert_eq!(store.copy("profiles.json", &meta(b"some layers")), None);
        // one that was damaged on the disk isn't it any more
        fs::write(store.copy_of("layers.json", 11, crc32(b"some layers")), b"SOME layers").unwrap();
        assert_eq!(store.copy("layers.json", &meta(b"some layers")), None);
        for i in 0..COPIES as u32 + 5 {
            store.keep_copy("layers.json", &i.to_be_bytes()).unwrap();
        }
        assert_eq!(fs::read_dir(store.folder.join("copies")).unwrap().count(), COPIES);
        fs::remove_dir_all(&store.folder).unwrap();
    }

    #[test]
    fn earlier_templates_are_kept() {
        let store = store("templates");
        let version = |id: &str, version: &str| Template { id: id.into(), version: version.into() };
        for (id, number, text) in [("a", "1.0.0", "one"), ("a", "1.1.0", "two"), ("ab", "1.0.0", "another's")] {
            store.keep_template(&version(id, number), text.as_bytes()).unwrap();
        }
        store.keep_template(&version("../a", "1.0.0"), b"not a name").unwrap();
        assert_eq!(store.older_templates(&version("a", "1.1.0")), [b"one"]);
        assert_eq!(store.older_templates(&version("b", "1.1.0")), Vec::<Vec<u8>>::new());
        assert_eq!(store.older_templates(&version("a", "2.0.0")).len(), 2);
        fs::remove_dir_all(&store.folder).unwrap();
    }

    #[test]
    fn what_was_in_use_is_remembered() {
        let store = store("remembered");
        let keycodes = BTreeMap::from([("PD_NEXT".to_string(), 0x7E40)]);
        let pedals = Some(Pedals { layout_id: 7, keycodes, takes_layers: true });
        let all = Remembered { picked: Some("A".into()), last: Some("B".into()), pedals };
        store.remember(|remembered| *remembered = all.clone()).unwrap();
        assert_eq!(Store::open(store.folder.clone()).remembered(), all);
        fs::remove_dir_all(&store.folder).unwrap();
    }
}
