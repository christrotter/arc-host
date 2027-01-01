//! Which firmware there is to install, and installing it. It comes from release files that the user has opened, which are
//! kept in the app's folder, and from the archive of the firmware's `build.sh`, on a computer that has that.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use engine::{Firmware, Level, Order, Status, Stopped, Tag, write_whole};
use flash::{Chip, ENDING, Image, KeyboardBuild, PedalsBuild, Release, Remark, version_in};
use serde_json::{Value, json};
use wire::firmware::Build;
use wire::ident::Product;

use crate::log::INSTALLS;
use crate::worker::lock;
use crate::{Parts, as_json};

type Result<T> = std::result::Result<T, String>;

/// Where `build.sh` says which folder has its archive.
const ARCHIVE: &str = "USERSPACE_DIR=";
const KNOWN_GOOD: &str = "known-good";
/// The pedals' firmware, next to the keyboard's.
pub const PEDALS: &str = "arcpedals_mk2";

/// One that's there to be installed.
struct Listed {
    /// what the app calls it
    id: String,
    product: Product,
    name: String,
    version: Option<[u8; 3]>,
    from: From,
    is_known_good: bool,
}

enum From {
    Release(PathBuf),
    /// the `.uf2`, with its record beside it
    Keyboard(PathBuf),
    /// without `_left.uf2`
    Pedals(PathBuf),
}

/// An install that the user has asked for.
#[derive(Clone, Debug)]
pub struct Asked {
    board: String,
    product: Product,
    /// what the app calls the build
    firmware: String,
    /// what the user calls it
    title: String,
}

/// What the install that ran last came to.
#[derive(Clone, Debug)]
pub struct Ended {
    pub asked: Asked,
    pub words: String,
    /// all of it is as it was asked for
    pub is_done: bool,
    /// and not because the user has stopped it
    pub is_bad: bool,
}

pub fn version(version: [u8; 3]) -> String {
    version.map(|part| part.to_string()).join(".")
}

/// When it was built, by its name: `20261224-103559_v5.48.1_…`.
fn built(name: &str) -> Option<String> {
    let (day, time) = name.split('_').next()?.split_once('-')?;
    let is_right = |text: &str, size| text.len() == size && text.bytes().all(|byte| byte.is_ascii_digit());
    (is_right(day, 8) && is_right(time, 6))
        .then(|| format!("{}-{}-{}, {}:{}", &day[..4], &day[4..6], &day[6..], &time[..2], &time[2..4]))
}

/// The files in a folder whose names end like this, without that, the newest first.
fn names(folder: &Path, ending: &str) -> Vec<String> {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    let name = |entry: fs::DirEntry| Some(entry.file_name().to_str()?.strip_suffix(ending)?.to_string());
    let mut names: Vec<_> = all.filter_map(name).filter(|name| !name.starts_with('.')).collect();
    names.sort_by(|one, two| two.cmp(one));
    names
}

/// Where `build.sh` in this folder archives what it builds.
fn archive(folder: &Path) -> Result<PathBuf> {
    let script = fs::read_to_string(folder.join("build.sh")).map_err(|why| format!("couldn't read build.sh: {why}"))?;
    let line = script.lines().find_map(|line| line.strip_prefix(ARCHIVE)).ok_or("build.sh doesn't say where to")?;
    Ok(Path::new(line.trim().trim_matches(['"', '\''])).join("firmware-history"))
}

/// Whether this is the firmware folder of the keyboard. Why not is for the user.
pub fn check_folder(folder: &Path) -> Result<()> {
    if !folder.join("board-templates").is_dir() {
        return Err("that isn't the keyboard's firmware folder: it has no board-templates in it".into());
    }
    archive(folder).map(|_| ())
}

fn in_archive(folder: &Path, product: Product) -> Vec<Listed> {
    let Ok(archive) = archive(folder) else { return vec![] };
    let archive = if product == Product::Pedals { archive.join(PEDALS) } else { archive };
    let mut all = vec![];
    for (folder, is_known_good) in [(archive.clone(), false), (archive.join(KNOWN_GOOD), true)] {
        let ending = if product == Product::Pedals { "_left.uf2" } else { ".uf2" };
        for name in names(&folder, ending) {
            let path = folder.join(&name);
            all.push(Listed {
                id: format!("{}/{name}", if is_known_good { KNOWN_GOOD } else { "built" }),
                product,
                version: version_in(&name),
                from: match product {
                    // a dot in the name isn't where its ending starts
                    Product::Keyboard => From::Keyboard(folder.join(format!("{name}.uf2"))),
                    Product::Pedals => From::Pedals(path),
                },
                name,
                is_known_good,
            });
        }
    }
    all
}

fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|why| format!("couldn't read {}: {why}", path.display()))
}

impl Listed {
    fn keyboard(&self) -> Result<KeyboardBuild> {
        match &self.from {
            From::Release(path) => Release::read(&read(path)?)?.keyboard.ok_or_else(|| "it isn't in there".into()),
            From::Keyboard(path) => Ok(KeyboardBuild {
                name: self.name.clone(),
                file: read(path)?,
                record: fs::read(path.with_extension("json")).ok(),
            }),
            From::Pedals(_) => Err("that's the pedals' firmware".into()),
        }
    }

    fn pedals(&self) -> Result<PedalsBuild> {
        match &self.from {
            From::Release(path) => Release::read(&read(path)?)?.pedals.ok_or_else(|| "it isn't in there".into()),
            From::Pedals(path) => {
                let [left, right] =
                    ["left", "right"].map(|side| read(&path.with_file_name(format!("{}_{side}.uf2", self.name))));
                let version = self.version.ok_or("its name has no version")?;
                Ok(PedalsBuild { name: self.name.clone(), version, left: left?, right: right? })
            }
            From::Keyboard(_) => Err("that's the keyboard's firmware".into()),
        }
    }

    fn firmware(&self) -> Result<Firmware> {
        Ok(match self.product {
            Product::Keyboard => {
                let build = self.keyboard()?;
                Firmware::Keyboard { record: build.record(), file: build.file }
            }
            Product::Pedals => Firmware::Pedals(self.pedals()?),
        })
    }

    /// Whether a half has it.
    fn is_on(&self, half: &Build) -> bool {
        if Some(half.version) != self.version {
            return false;
        }
        match (half.crc, self.product) {
            (None, _) => true,
            (Some(crc), Product::Keyboard) => {
                self.keyboard().ok().and_then(|build| build.record()?.crc.eq(&crc).then_some(())).is_some()
            }
            (Some(crc), Product::Pedals) => self.pedals().is_ok_and(|build| build.is_on(half.is_left, half.size, crc)),
        }
    }

    fn title(&self) -> String {
        self.version.map_or_else(|| self.name.clone(), version)
    }

    /// `builds` are what the halves of the board that it's for have now.
    fn json(&self, builds: &[Option<Build>; 2]) -> Value {
        let mut words: Vec<_> = built(&self.name).map(|time| format!("Built {time}")).into_iter().collect();
        words.extend(self.is_known_good.then(|| "tested".into()));
        let is_opened = matches!(self.from, From::Release(_));
        words.extend(is_opened.then(|| "from a file".into()));
        let on: Vec<_> = builds.iter().flatten().filter(|half| self.is_on(half)).collect();
        let part = if self.product == Product::Keyboard { "half" } else { "pedal" };
        let is_on = match on[..] {
            [] => None,
            [_, _] => Some("Installed".into()),
            [one] if builds.iter().flatten().count() == 1 && !one.is_left => Some(format!("On the right {part}")),
            [one] => Some(format!("On the {} {part}", if one.is_left { "left" } else { "right" })),
            _ => unreachable!("there are two halves"),
        };
        json!({
            "id": self.id,
            "title": self.title(),
            "words": words.join(", "),
            "isOn": is_on,
            "isOlder": builds.iter().flatten().any(|half| self.version.is_some_and(|version| version < half.version)),
            "isOpened": is_opened,
        })
    }
}

impl Parts {
    fn opened(&self) -> PathBuf {
        self.data.join("firmware")
    }

    fn firmware_for(&self, product: Product) -> Vec<Listed> {
        let ending = format!(".{ENDING}");
        let release = |name: String| {
            let path = self.opened().join(format!("{name}{ending}"));
            let release = Release::read(&fs::read(&path).ok()?).ok()?;
            let (build, version) = match product {
                Product::Keyboard => {
                    release.keyboard.map(|build| (build.record().map(|record| record.version), build.name))
                }
                Product::Pedals => release.pedals.map(|build| (Some(build.version), build.name)),
            }
            .map(|(version, build)| (build, version))?;
            let (id, from) = (format!("file/{name}"), From::Release(path));
            Some(Listed { id, product, name: build, version, from, is_known_good: false })
        };
        let opened = names(&self.opened(), &ending).into_iter().filter_map(release);
        let built = self.settings.firmware().map(|folder| in_archive(&folder, product));
        opened.chain(built.into_iter().flatten()).collect()
    }

    /// What the firmware folder has made last.
    pub fn newest_built(&self, product: Product) -> Option<String> {
        let all = self.firmware_for(product);
        all.iter().find(|one| !matches!(one.from, From::Release(_)) && !one.is_known_good).map(Listed::title)
    }

    fn find_firmware(&self, product: Product, id: &str) -> Result<Listed> {
        // by its id in the list, so nothing else can be read
        self.firmware_for(product).into_iter().find(|one| one.id == id).ok_or_else(|| "it isn't there any more".into())
    }

    fn board(&self, id: &str) -> Result<Status> {
        let boards = self.engine.boards();
        boards.into_iter().find(|board| board.id.as_deref() == Some(id)).ok_or_else(|| "it isn't plugged in".into())
    }

    /// What there is for a board.
    pub fn firmware(&self, board: &str) -> Result<Value> {
        let board = self.board(board)?;
        Ok(self.firmware_for(board.product).iter().map(|one| one.json(&board.builds)).collect())
    }

    /// What there is for a keyboard that isn't one yet.
    pub fn keyboard_firmware(&self) -> Value {
        self.firmware_for(Product::Keyboard).iter().map(|one| one.json(&[None, None])).collect()
    }

    /// The start of a build and what's in it, for a half with nothing on it.
    pub fn image(&self, id: &str) -> Result<([u8; 3], u32, Vec<u8>)> {
        let build = self.find_firmware(Product::Keyboard, id)?.keyboard()?;
        let record = build.record().ok_or("the build has no record, so it can't be checked")?;
        let image = Image::read(&build.file, Chip::Keyboard).map_err(|why| why.to_string())?;
        let bytes = image.build(record.size, record.crc).ok_or("the file isn't the one that was built")?;
        Ok((record.version, image.start, bytes.to_vec()))
    }

    /// Where the firmware's tools keep the bootloaders that they build.
    pub fn bootloaders(folder: &Path) -> Result<PathBuf> {
        Ok(archive(folder)?.join("bootloader"))
    }

    /// Keeps a release file's text, so that it's there from now on. It gives the id that it has here.
    pub fn open_firmware(&self, text: &str) -> Result<Value> {
        let text = text.as_bytes();
        let release = Release::read(text)?;
        let keyboard = release.keyboard.as_ref().and_then(|build| build.record()).map(|record| record.version);
        let name = release_name(keyboard, release.pedals.as_ref().map(|build| build.version));
        write_whole(&self.opened().join(&name), text).map_err(|why| format!("couldn't keep it: {why}"))?;
        self.log.write(Level::Info, &[Tag::Firmware], None, &format!("opened {name}"), &[]);
        Ok(json!({"id": format!("file/{}", name.trim_end_matches(&format!(".{ENDING}")))}))
    }

    pub fn forget_firmware(&self, id: &str) -> Result<()> {
        let all = [Product::Keyboard, Product::Pedals].into_iter().flat_map(|product| self.firmware_for(product));
        match all.into_iter().find(|one| one.id == id).map(|one| one.from) {
            Some(From::Release(path)) => fs::remove_file(path).map_err(|why| format!("couldn't delete it: {why}")),
            _ => Err("only a file that was opened can go".into()),
        }
    }

    /// The keyboard's build and the newest one for the pedals, in one file: its name and its text.
    pub fn make_release(&self, id: &str) -> Result<Value> {
        let keyboard = self.find_firmware(Product::Keyboard, id)?.keyboard()?;
        let record = keyboard.record().ok_or("the build has no record, so nobody could check it")?;
        let pedals = self.firmware_for(Product::Pedals).into_iter().find(|one| matches!(one.from, From::Pedals(_)));
        let pedals = pedals.map(|one| one.pedals()).transpose()?;
        let name = release_name(Some(record.version), pedals.as_ref().map(|build| build.version));
        let text = Release { keyboard: Some(keyboard), pedals }.write();
        // what can't be opened on the other computer is better known here
        Release::read(&text)?;
        Ok(json!({"name": name, "text": String::from_utf8_lossy(&text)}))
    }

    /// What the user should know before it goes on a board.
    pub fn look_over(&self, board: &str, id: &str) -> Result<Value> {
        let firmware = self.find_firmware(self.product_of(board)?, id)?.firmware()?;
        let remarks = self.engine.look_over(board, &firmware)?;
        Ok(remarks
            .iter()
            .map(|one| json!({"words": one.to_string(), "stops": one.stops(), "isKnown": one.is_known()}))
            .collect())
    }

    fn asked_for(&self, board: &str) -> Option<Asked> {
        lock(&self.now).installs.iter().find(|asked| asked.board == board).cloned()
    }

    /// Of a board that may be in its bootloader, after an install that ended early.
    fn product_of(&self, board: &str) -> Result<Product> {
        let was = || self.asked_for(board).map(|asked| asked.product);
        self.board(board).map(|board| board.product).or_else(|why| was().ok_or(why))
    }

    /// Begins to put it on a board. `accepted` is what the user has been told, as [`Parts::look_over`] has it.
    pub fn install(&self, board: &str, id: &str, accepted: &[&str]) -> Result<()> {
        let product = self.product_of(board)?;
        let listed = self.find_firmware(product, id)?;
        let firmware = listed.firmware()?;
        let remarks: Vec<Remark> = self.engine.look_over(board, &firmware)?;
        let accepted = remarks.into_iter().filter(|remark| accepted.contains(&remark.to_string().as_str())).collect();
        {
            let mut now = lock(&self.now);
            now.install_ended = None;
            now.installs.retain(|asked| asked.board != board);
            now.installs.push(Asked { board: board.into(), product, firmware: id.into(), title: listed.title() });
        }
        self.log.write(Level::Info, &[Tag::Firmware], Some(board), &format!("{INSTALLS}{}", listed.name), &[]);
        self.installs.tell(Order { board: board.into(), firmware, accepted });
        Ok(())
    }

    /// How an install goes, and how the last one went.
    pub fn install_json(&self) -> Value {
        let now = self.engine.installing().map(|now| {
            let title = self.asked_for(&now.board).map(|asked| asked.title);
            as_json::installing(&now, title)
        });
        let ended = lock(&self.now).install_ended.clone().map(|Ended { asked, words, is_done, is_bad }| {
            json!({
                "board": asked.board,
                "product": as_json::product(asked.product),
                "name": view::names(asked.product).0,
                "firmware": asked.firmware,
                "title": asked.title,
                "words": words,
                "isDone": is_done,
                "isBad": is_bad,
            })
        });
        json!({"now": now, "ended": ended})
    }

    /// Ends the install that runs, if it can. If none does, the user has seen how the last one ended.
    pub fn stop_install(&self) {
        if self.engine.installing().is_some() {
            self.engine.cancel_install();
        } else if lock(&self.now).install_ended.take().is_some() {
            self.tell_install();
        }
    }

    pub fn tell_install(&self) {
        self.tell("install", json!({"install": self.install_json()}));
    }
}

/// On a thread of its own, as each takes minutes.
pub fn run(parts: &Arc<Parts>, orders: Receiver<Order>) {
    for order in orders {
        let result = parts.engine.install(&order);
        let words = match &result {
            Ok(()) => String::new(),
            Err(why) => why.to_string(),
        };
        let is_bad = !matches!(result, Ok(()) | Err(Stopped::Cancelled { .. }));
        let asked = parts.asked_for(&order.board);
        lock(&parts.now).install_ended = asked.map(|asked| Ended { asked, words, is_done: result.is_ok(), is_bad });
        parts.hub.tell(crate::hub::Heard::Installed);
    }
}

fn release_name(keyboard: Option<[u8; 3]>, pedals: Option<[u8; 3]>) -> String {
    let part = |what: &str, one: Option<[u8; 3]>| one.map(|one| format!("{what}-{}", version(one)));
    let parts: Vec<_> = [part("keyboard", keyboard), part("pedals", pedals)].into_iter().flatten().collect();
    format!("{}.{ENDING}", parts.join("-"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_name_says() {
        assert_eq!(built("20261224-103559_v1.8.0_e5c0f6f77f+dirty").as_deref(), Some("2026-12-24, 10:35"));
        assert_eq!(built("mine"), None);
        assert_eq!(release_name(Some([5, 48, 1]), Some([1, 8, 0])), "keyboard-5.48.1-pedals-1.8.0.arcfirmware");
    }
}
