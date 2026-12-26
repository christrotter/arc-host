//! The record that the firmware's `build.sh` keeps beside each of the keyboard's builds (`<name>.json`): its version, its
//! checksum, where it has a half's settings, and what its checks said.

use serde_json::Value;

use wire::firmware::Field;

/// A check that ran when it was built, and didn't just pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remark {
    pub check: String,
    pub words: String,
    /// the build shouldn't be used
    pub has_failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub version: [u8; 3],
    /// without what fills up the `.uf2`'s last block
    pub size: u32,
    pub crc: u32,
    /// what decides whether two halves can talk to each other
    pub link: u32,
    pub settings: Vec<Field>,
    pub remarks: Vec<Remark>,
}

/// `5.48.1` as three numbers.
pub fn read_version(text: &str) -> Option<[u8; 3]> {
    let numbers: Vec<u8> = text.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    numbers.try_into().ok()
}

fn hex(value: &Value) -> Option<u32> {
    u32::from_str_radix(value.as_str()?.strip_prefix("0x")?, 16).ok()
}

fn number<T: TryFrom<u64>>(value: &Value) -> Option<T> {
    value.as_u64()?.try_into().ok()
}

impl Record {
    /// `None` if it isn't one, or something in it is missing: then there's nothing to check the build with.
    pub fn read(text: &[u8]) -> Option<Record> {
        let all: Value = serde_json::from_slice(text).ok()?;
        let settings = all["settings"]["fields"].as_array()?.iter().map(|field| {
            Some(Field {
                name: field["name"].as_str()?.into(),
                at: number(&field["offset"])?,
                size: number(&field["size"])?,
                block: number(&field["block"])?,
                format: number(&field["format"])?,
            })
        });
        let remarks = all["checks"].as_array()?.iter().filter_map(|check| {
            let result = check["result"].as_str().unwrap_or_default();
            // a build that isn't committed is no reason to stop (the user, 2026-12-21)
            let is_fine = matches!(result, "PASS" | "INFO") || (result == "WARN" && check["check"] == "uncommitted");
            let text = |key: &str| check[key].as_str().unwrap_or_default().to_string();
            (!is_fine).then(|| Remark { check: text("check"), words: text("message"), has_failed: result != "WARN" })
        });
        Some(Record {
            version: read_version(all["version"].as_str()?)?,
            size: number(&all["image"]["length"])?,
            crc: hex(&all["image"]["crc"])?,
            link: hex(&all["split_fingerprint"])?,
            settings: settings.collect::<Option<_>>()?,
            remarks: remarks.collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn record() -> Value {
        json!({
            "version": "5.48.1",
            "image": {"base": 134283264, "length": 700, "crc": "0xd7e2ccdb"},
            "split_fingerprint": "0x287776d0",
            "settings": {"size": 2, "fields": [{"name": "magic", "offset": 0, "size": 2, "block": 0, "format": 65251}]},
            "checks": [
                {"check": "layers", "result": "PASS", "message": "fine"},
                {"check": "uncommitted", "result": "WARN", "message": "3 files"},
                {"check": "size", "result": "WARN", "message": "nearly full"},
                {"check": "lint", "result": "FAIL", "message": "no"}
            ]
        })
    }

    #[test]
    fn whats_in_it() {
        let read = Record::read(record().to_string().as_bytes()).unwrap();
        assert_eq!((read.version, read.size, read.crc, read.link), ([5, 48, 1], 700, 0xD7E2_CCDB, 0x2877_76D0));
        assert_eq!((read.settings[0].name.as_str(), read.settings[0].format), ("magic", 65251));
        let remarks: Vec<_> = read.remarks.iter().map(|one| (one.check.as_str(), one.has_failed)).collect();
        assert_eq!(remarks, [("size", false), ("lint", true)]);
    }

    #[test]
    fn one_that_isnt_whole_is_none() {
        for key in ["version", "image", "split_fingerprint", "settings", "checks"] {
            let mut without = record();
            without.as_object_mut().unwrap().remove(key);
            assert_eq!(Record::read(without.to_string().as_bytes()), None, "{key}");
        }
        assert_eq!(Record::read(b"{"), None);
        assert_eq!(read_version("5.48"), None);
        assert_eq!(read_version("5.48.x"), None);
    }
}
