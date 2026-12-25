//! `qmk-hid-host.json`, which the old host keeps on the keyboard for itself. Only where WLED is counts here. The old host
//! still reads the file until phase 6, so everything else stays in it.

use serde_json::{Value, json};

use super::Fields;
use super::json::{Style, pretty};

const WLED: &str = "apiEndpoint";
const HTTP: &str = "http://";
/// Where WLED has what it shows.
const STATE: &str = "/json/state";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OldHostFile {
    document: Fields,
}

impl OldHostFile {
    /// There may be no such file, and then there's nothing in it.
    pub fn read(text: &[u8]) -> OldHostFile {
        match serde_json::from_slice(text) {
            Ok(Value::Object(document)) => OldHostFile { document },
            _ => OldHostFile::default(),
        }
    }

    /// As [`wled_address`] has it.
    pub fn wled(&self) -> Option<String> {
        let address = self.document.get(WLED)?.as_str()?.trim().trim_end_matches('/');
        wled_address(address.strip_prefix(HTTP)?.strip_suffix(STATE)?).ok()
    }

    /// The file with another address in it.
    pub fn with_wled(&self, address: Option<&str>) -> String {
        let mut document = self.document.clone();
        match address {
            Some(address) => _ = document.insert(WLED.into(), json!(format!("{HTTP}{address}{STATE}"))),
            // the old host has an address of its own then
            None => _ = document.remove(WLED),
        }
        // the old host doesn't start without these two
        document.entry("layouts").or_insert_with(|| json!(["en"]));
        document.entry("devices").or_insert_with(|| {
            json!([
                {"name": "arcboard_mk22", "productId": "0xF022"},
                {"name": "arcpedals_mk2", "productId": "0xF001"},
            ])
        });
        pretty(&document.into(), Style::Swift)
    }
}

/// Where WLED is on the network, from what somebody typed: `192.0.2.7`, `strip.local:8080`, or the address of its page.
pub fn wled_address(typed: &str) -> Result<String, String> {
    let address = typed.trim();
    let address = address.strip_prefix(HTTP).unwrap_or(address).trim_end_matches('/');
    let address = address.strip_suffix(STATE).or(address.strip_suffix("/json")).unwrap_or(address);
    let is_host = |host: &str| {
        let (name, port) = host.split_once(':').unwrap_or((host, "80"));
        let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
        !name.is_empty() && name.chars().all(is_name) && port.parse::<u16>().is_ok_and(|port| port != 0)
    };
    let is_path = |c: char| c.is_ascii_graphic() && !matches!(c, '"' | '\\' | '?' | '#');
    let (host, path) = address.split_once('/').unwrap_or((address, ""));
    match is_host(host) && path.chars().all(is_path) {
        true => Ok(address.into()),
        false => Err("WLED's address is one like 192.168.1.20 or wled-desk.local".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        for (typed, is) in [
            ("192.0.2.7", "192.0.2.7"),
            (" http://192.0.2.7/json/state ", "192.0.2.7"),
            ("http://strip.local:8080/", "strip.local:8080"),
            ("strip.local/desk/json", "strip.local/desk"),
        ] {
            assert_eq!(wled_address(typed).as_deref(), Ok(is));
        }
        for wrong in ["", " ", "https://192.0.2.7", "/json", "strip local", ":80", "strip:0", "strip:http"] {
            wled_address(wrong).unwrap_err();
        }
    }

    #[test]
    fn only_the_address_changes() {
        let text = r#"{"devices": [{"productId": "0xF022", "serial": "A"}], "layouts": [], "reconnectDelay": 5000,
            "apiEndpoint": "http://192.0.2.7/json/state"}"#;
        let file = OldHostFile::read(text.as_bytes());
        assert_eq!(file.wled().as_deref(), Some("192.0.2.7"));
        let new = OldHostFile::read(file.with_wled(Some("strip.local:8080")).as_bytes());
        assert_eq!(new.wled().as_deref(), Some("strip.local:8080"));
        assert_eq!(new.document[WLED], "http://strip.local:8080/json/state");
        assert_eq!(OldHostFile::read(new.with_wled(Some("192.0.2.7")).as_bytes()), file);
        let without = OldHostFile::read(file.with_wled(None).as_bytes());
        assert_eq!((without.wled(), without.document.len()), (None, 3));
    }

    #[test]
    fn what_isnt_an_address_of_wleds_is_left_alone() {
        for text in ["", "[]", "{}", r#"{"apiEndpoint": null}"#, r#"{"apiEndpoint": "http://192.0.2.7/api"}"#] {
            assert_eq!(OldHostFile::read(text.as_bytes()).wled(), None, "{text}");
        }
    }

    /// As its `config.rs` reads it.
    #[test]
    fn the_old_host_can_start_with_a_new_file() {
        let new: Value = serde_json::from_str(&OldHostFile::default().with_wled(Some("192.0.2.7"))).unwrap();
        assert_eq!(new["apiEndpoint"], "http://192.0.2.7/json/state");
        assert!(new["layouts"].is_array());
        for device in new["devices"].as_array().unwrap() {
            u16::from_str_radix(device["productId"].as_str().unwrap().trim_start_matches("0x"), 16).unwrap();
        }
    }
}
