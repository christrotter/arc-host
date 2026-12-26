//! What the user sets on this computer: a folder for copies of the setup, and whether the meeting keys work. Everything
//! else is on the keyboard.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use engine::write_whole;
use serde_json::{Map, Value, json};

use crate::firmware::check_folder;
use crate::worker::lock;

const FOLDER: &str = "folder";
/// The keyboard's firmware, on a computer where it's built.
const FIRMWARE: &str = "firmware";
const MEETING_KEYS: &str = "meetingKeys";
/// How the user wants the app itself: its theme and such. It's the app's business what's in there.
const APP: &str = "app";

/// What this version doesn't know stays as it is, for a newer one.
pub struct Settings {
    path: PathBuf,
    all: Mutex<Map<String, Value>>,
}

impl Settings {
    pub fn open(path: PathBuf) -> Settings {
        let read = fs::read(&path).ok().and_then(|text| serde_json::from_slice(&text).ok());
        Settings { path, all: Mutex::new(read.unwrap_or_default()) }
    }

    pub fn folder(&self) -> Option<PathBuf> {
        lock(&self.all).get(FOLDER).and_then(Value::as_str).map(PathBuf::from)
    }

    pub fn firmware(&self) -> Option<PathBuf> {
        lock(&self.all).get(FIRMWARE).and_then(Value::as_str).map(PathBuf::from)
    }

    pub fn has_meeting_keys(&self) -> bool {
        lock(&self.all).get(MEETING_KEYS).and_then(Value::as_bool).unwrap_or(true)
    }

    pub fn json(&self) -> Value {
        let app = lock(&self.all).get(APP).cloned().unwrap_or_else(|| json!({}));
        json!({FOLDER: self.folder(), FIRMWARE: self.firmware(), MEETING_KEYS: self.has_meeting_keys(), APP: app})
    }

    /// Changes the ones that are given. If one can't be, none are.
    pub fn change(&self, changes: &Map<String, Value>) -> Result<(), String> {
        for (name, value) in changes {
            let is_right = match (name.as_str(), value) {
                (FOLDER | FIRMWARE, Value::Null) => true,
                (FOLDER, Value::String(folder)) => Path::new(folder).is_absolute(),
                (FIRMWARE, Value::String(folder)) => {
                    check_folder(Path::new(folder))?;
                    true
                }
                (MEETING_KEYS, value) => value.is_boolean(),
                (APP, value) => value.is_object(),
                _ => return Err(format!("there's no setting {name}")),
            };
            if !is_right {
                return Err(format!("{name} can't be {value}"));
            }
        }
        let mut all = lock(&self.all);
        let mut new = all.clone();
        new.extend(changes.clone());
        write_whole(&self.path, format!("{:#}\n", json!(new)).as_bytes())
            .map_err(|why| format!("couldn't write the settings: {why}"))?;
        *all = new;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept() {
        let path = std::env::temp_dir().join(format!("arc-host-settings-{}.json", std::process::id()));
        fs::write(&path, r#"{"later": [1]}"#).unwrap();
        let settings = Settings::open(path.clone());
        assert_eq!(settings.json(), json!({"folder": null, "firmware": null, "meetingKeys": true, "app": {}}));
        let change = |changes: Value| settings.change(changes.as_object().unwrap());
        change(json!({"folder": "/some/where", "meetingKeys": false, "app": {"theme": "8-bit"}})).unwrap();
        for wrong in [
            json!({"folder": "some/where"}),
            json!({"meetingKeys": 1}),
            json!({"firmware": "/some/where"}),
            json!({"app": 1}),
            json!({"folder": null, "colour": 1}),
        ] {
            change(wrong).unwrap_err();
        }
        let again = Settings::open(path.clone());
        let kept = json!({"folder": "/some/where", "firmware": null, "meetingKeys": false, "app": {"theme": "8-bit"}});
        assert_eq!(again.json(), kept);
        assert_eq!(lock(&again.all)["later"], json!([1]));
        fs::remove_file(path).unwrap();
    }
}
