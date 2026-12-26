//! One file with a release: the keyboard's build and the pedals', with what they're checked by. It's all that another
//! computer needs, and it can go there in any way. It's JSON, so what's in it can be seen.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::{Value, json};

use crate::image::{Chip, Image};
use crate::record::{Record, read_version};

/// What such a file's name ends with.
pub const ENDING: &str = "arcfirmware";
const FORMAT: &str = "arc-host firmware";
const VERSION: u64 = 1;

/// A build for the keyboard's halves, which have the same one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardBuild {
    pub name: String,
    /// the `.uf2`
    pub file: Vec<u8>,
    /// as it's kept beside the file. Without one it can't be flashed, but it can be looked at
    pub record: Option<Vec<u8>>,
}

/// A build for the pedals, where each has its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedalsBuild {
    pub name: String,
    pub version: [u8; 3],
    pub left: Vec<u8>,
    pub right: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Release {
    pub keyboard: Option<KeyboardBuild>,
    pub pedals: Option<PedalsBuild>,
}

impl KeyboardBuild {
    pub fn record(&self) -> Option<Record> {
        Record::read(self.record.as_deref()?)
    }
}

impl PedalsBuild {
    pub fn file(&self, is_left: bool) -> &[u8] {
        if is_left { &self.left } else { &self.right }
    }

    /// Whether a pedal that says this of its firmware has this build's.
    pub fn is_on(&self, is_left: bool, size: u32, crc: u32) -> bool {
        Image::read(self.file(is_left), Chip::Pedals).is_ok_and(|image| image.build(size, crc).is_some())
    }

    /// Why it can't go on the pedals.
    pub fn problem(&self) -> Option<String> {
        for (side, file) in [("left", &self.left), ("right", &self.right)] {
            if let Err(why) = Image::read(file, Chip::Pedals) {
                return Some(format!("the {side} pedal's file: {why}"));
            }
        }
        // each says in it which one it is
        (self.left == self.right).then(|| "both pedals' files are the same one".into())
    }
}

/// `5.48.1` from a build's name, as the firmware's `build.sh` makes it: `<time>_v5.48.1_<commit>`.
pub fn version_in(name: &str) -> Option<[u8; 3]> {
    name.split('_').find_map(|part| read_version(part.strip_prefix('v')?))
}

impl Release {
    pub fn write(&self) -> Vec<u8> {
        let base64 = |bytes: &[u8]| BASE64_STANDARD.encode(bytes);
        let mut all = json!({"format": FORMAT, "version": VERSION});
        if let Some(KeyboardBuild { name, file, record }) = &self.keyboard {
            let record: Value =
                record.as_deref().and_then(|text| serde_json::from_slice(text).ok()).unwrap_or_default();
            all["keyboard"] = json!({"name": name, "record": record, "uf2": base64(file)});
        }
        if let Some(PedalsBuild { name, version, left, right }) = &self.pedals {
            let version = version.map(|part| part.to_string()).join(".");
            all["pedals"] = json!({"name": name, "version": version, "left": base64(left), "right": base64(right)});
        }
        format!("{all:#}\n").into()
    }

    /// Both files are looked at too, so one that's damaged is known at once. Why not is for the user.
    pub fn read(text: &[u8]) -> Result<Release, String> {
        let all: Value = serde_json::from_slice(text).map_err(|_| "it isn't a firmware file, or not a whole one")?;
        if all["format"] != FORMAT {
            return Err("it isn't a firmware file".into());
        }
        if all["version"] != VERSION {
            return Err("it's from a newer version of this app".into());
        }
        let text = |value: &Value| value.as_str().map(String::from).ok_or("something in it is missing");
        let bytes = |value: &Value| {
            let text = value.as_str().ok_or("something in it is missing")?;
            BASE64_STANDARD.decode(text).map_err(|_| "it's damaged")
        };
        let mut release = Release::default();
        if let Some(keyboard) = all.get("keyboard") {
            let build = KeyboardBuild {
                name: text(&keyboard["name"])?,
                file: bytes(&keyboard["uf2"])?,
                record: (!keyboard["record"].is_null()).then(|| keyboard["record"].to_string().into()),
            };
            let image = Image::read(&build.file, Chip::Keyboard).map_err(|why| format!("the keyboard's: {why}"))?;
            if build.record().is_none_or(|record| image.build(record.size, record.crc).is_none()) {
                return Err("the keyboard's firmware isn't what its record says".into());
            }
            release.keyboard = Some(build);
        }
        if let Some(pedals) = all.get("pedals") {
            let version = read_version(&text(&pedals["version"])?).ok_or("its version can't be read")?;
            let [left, right] = [bytes(&pedals["left"])?, bytes(&pedals["right"])?];
            let build = PedalsBuild { name: text(&pedals["name"])?, version, left, right };
            if let Some(why) = build.problem() {
                return Err(why);
            }
            release.pedals = Some(build);
        }
        if release == Release::default() { Err("there's nothing in it".into()) } else { Ok(release) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::tests::{file, keyboard_file};

    fn release() -> Release {
        let uf2 = keyboard_file(3);
        let crc = wire::packet::crc32(&Image::read(&uf2, Chip::Keyboard).unwrap().bytes[..700]);
        let record = json!({
            "version": "5.49.0",
            "image": {"length": 700, "crc": format!("0x{crc:08x}")},
            "split_fingerprint": "0x1",
            "settings": {"fields": []},
            "checks": []
        });
        let pedal = |blocks| file(Chip::Pedals, 0x1000_0000, blocks);
        Release {
            keyboard: Some(KeyboardBuild {
                name: "one_v5.49.0_abc".into(),
                file: uf2,
                record: Some(record.to_string().into()),
            }),
            pedals: Some(PedalsBuild { name: "two".into(), version: [1, 8, 0], left: pedal(2), right: pedal(3) }),
        }
    }

    #[test]
    fn it_comes_back_as_it_went_in() {
        let all = release();
        let again = Release::read(&all.write()).unwrap();
        assert_eq!(again.pedals, all.pedals);
        let [one, two] = [&again, &all].map(|release| release.keyboard.as_ref().unwrap());
        assert_eq!((&one.name, &one.file, one.record()), (&two.name, &two.file, two.record()));
        for part in [Release { pedals: None, ..all.clone() }, Release { keyboard: None, ..all }] {
            let again = Release::read(&part.write()).unwrap();
            assert_eq!(
                (again.keyboard.is_some(), again.pedals.is_some()),
                (part.keyboard.is_some(), part.pedals.is_some())
            );
        }
    }

    #[test]
    fn a_damaged_one_is_turned_down() {
        let good = release();
        let read = |release: &Release| Release::read(&release.write()).unwrap_err();
        let mut one = good.clone();
        one.keyboard.as_mut().unwrap().file[40] ^= 1;
        assert!(read(&one).contains("record"));
        let mut one = good.clone();
        one.keyboard.as_mut().unwrap().record = None;
        assert!(read(&one).contains("record"));
        let mut one = good.clone();
        let pedals = one.pedals.as_mut().unwrap();
        pedals.right = pedals.left.clone();
        assert!(read(&one).contains("same"));
        let text = good.write();
        assert!(Release::read(&text[..text.len() / 2]).is_err());
        assert!(Release::read(b"{}").is_err());
        assert!(read(&Release::default()).contains("nothing"));
        let newer = String::from_utf8(text).unwrap().replace("\"version\": 1", "\"version\": 2");
        assert!(Release::read(newer.as_bytes()).unwrap_err().contains("newer"));
    }

    #[test]
    fn a_pedal_says_what_its_on() {
        let pedals = release().pedals.unwrap();
        let bytes = Image::read(&pedals.left, Chip::Pedals).unwrap().bytes;
        let crc = wire::packet::crc32(&bytes[..500]);
        assert!(pedals.is_on(true, 500, crc));
        assert!(!pedals.is_on(false, 500, crc));
        assert_eq!(version_in("20261224-103559_v1.8.0_e5c0f6f77f+dirty"), Some([1, 8, 0]));
        assert_eq!(version_in("20261224_found"), None);
    }
}
