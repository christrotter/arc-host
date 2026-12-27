//! What the user sets on this computer: a folder for copies of the setup, whether the meeting keys work, and what's logged.
//! Everything else is on the keyboard.

use std::fs;
use std::ops::RangeInclusive;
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
const LOG_FILES: &str = "logFiles";
const LOG_MEGABYTES: &str = "logMegabytes";
const DEBUG: &str = "debug";
const TRACKBALL_DAYS: &str = "trackballDays";
/// How the user wants the app itself: its theme and such. It's the app's business what's in there.
const APP: &str = "app";

/// How much of each log is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Logs {
    /// how many files, with the one that's written to
    pub files: u32,
    /// how big each gets
    pub megabytes: u32,
}

impl Default for Logs {
    fn default() -> Logs {
        Logs { files: 10, megabytes: 5 }
    }
}

const FILES: RangeInclusive<u32> = 2..=100;
/// The app reads no more than that of a file.
const MEGABYTES: RangeInclusive<u32> = 1..=8;

/// Whose every step is logged too, not only what comes of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Debug {
    #[default]
    Off,
    Service,
    Keyboard,
    All,
}

impl Debug {
    const ALL: [(&str, Debug); 4] =
        [("off", Debug::Off), ("service", Debug::Service), ("keyboard", Debug::Keyboard), ("all", Debug::All)];

    pub fn is_for_service(self) -> bool {
        matches!(self, Debug::Service | Debug::All)
    }

    pub fn is_for_keyboard(self) -> bool {
        matches!(self, Debug::Keyboard | Debug::All)
    }

    fn read(value: &Value) -> Option<Debug> {
        Self::ALL.into_iter().find_map(|(name, debug)| (value == name).then_some(debug))
    }

    fn name(self) -> &'static str {
        Self::ALL.into_iter().find_map(|(name, debug)| (debug == self).then_some(name)).expect("all are listed")
    }
}

/// After how many days a trackball should be cleaned again, unless the user says otherwise.
const USUAL_DAYS: u32 = 45;
const DAYS: RangeInclusive<u32> = 7..=365;

/// A number, if it's one of these.
fn within(value: &Value, range: &RangeInclusive<u32>) -> Option<u32> {
    value.as_u64().and_then(|value| u32::try_from(value).ok()).filter(|value| range.contains(value))
}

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

    pub fn logs(&self) -> Logs {
        let (all, usual) = (lock(&self.all), Logs::default());
        let number = |name: &str, range| all.get(name).and_then(|value| within(value, range));
        Logs {
            files: number(LOG_FILES, &FILES).unwrap_or(usual.files),
            megabytes: number(LOG_MEGABYTES, &MEGABYTES).unwrap_or(usual.megabytes),
        }
    }

    pub fn debug(&self) -> Debug {
        lock(&self.all).get(DEBUG).and_then(Debug::read).unwrap_or_default()
    }

    /// After how many days a trackball should be cleaned again. `None` without a reminder.
    pub fn trackball_days(&self) -> Option<u32> {
        match lock(&self.all).get(TRACKBALL_DAYS) {
            Some(Value::Null) => None,
            days => Some(days.and_then(|days| within(days, &DAYS)).unwrap_or(USUAL_DAYS)),
        }
    }

    pub fn json(&self) -> Value {
        let logs = self.logs();
        let app = lock(&self.all).get(APP).cloned().unwrap_or_else(|| json!({}));
        json!({
            FOLDER: self.folder(),
            FIRMWARE: self.firmware(),
            MEETING_KEYS: self.has_meeting_keys(),
            LOG_FILES: logs.files,
            LOG_MEGABYTES: logs.megabytes,
            DEBUG: self.debug().name(),
            TRACKBALL_DAYS: self.trackball_days(),
            APP: app,
        })
    }

    /// Changes the ones that are given. If one can't be, none are.
    pub fn change(&self, changes: &Map<String, Value>) -> Result<(), String> {
        for (name, value) in changes {
            let is_right = match (name.as_str(), value) {
                (FOLDER | FIRMWARE | TRACKBALL_DAYS, Value::Null) => true,
                (FOLDER, Value::String(folder)) => Path::new(folder).is_absolute(),
                (FIRMWARE, Value::String(folder)) => {
                    check_folder(Path::new(folder))?;
                    true
                }
                (MEETING_KEYS, value) => value.is_boolean(),
                (LOG_FILES, value) => within(value, &FILES).is_some(),
                (LOG_MEGABYTES, value) => within(value, &MEGABYTES).is_some(),
                (TRACKBALL_DAYS, value) => within(value, &DAYS).is_some(),
                (DEBUG, value) => Debug::read(value).is_some(),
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
        assert_eq!(
            settings.json(),
            json!({"folder": null, "firmware": null, "meetingKeys": true, "logFiles": 10, "logMegabytes": 5, "debug": "off", "trackballDays": 45, "app": {}})
        );
        let change = |changes: Value| settings.change(changes.as_object().unwrap());
        change(json!({"folder": "/some/where", "meetingKeys": false, "app": {"theme": "8-bit"}})).unwrap();
        change(json!({"trackballDays": 60})).unwrap();
        assert_eq!(settings.trackball_days(), Some(60));
        change(json!({"trackballDays": null, "logFiles": 2, "logMegabytes": 8, "debug": "keyboard"})).unwrap();
        for wrong in [
            json!({"folder": "some/where"}),
            json!({"meetingKeys": 1}),
            json!({"firmware": "/some/where"}),
            json!({"app": 1}),
            json!({"logFiles": 1}),
            json!({"trackballDays": 0}),
            json!({"logMegabytes": 9}),
            json!({"debug": true}),
            json!({"folder": null, "colour": 1}),
        ] {
            change(wrong).unwrap_err();
        }
        let again = Settings::open(path.clone());
        let kept = json!({"folder": "/some/where", "firmware": null, "meetingKeys": false, "logFiles": 2, "logMegabytes": 8, "debug": "keyboard", "trackballDays": null, "app": {"theme": "8-bit"}});
        assert_eq!(again.json(), kept);
        assert_eq!(lock(&again.all)["later"], json!([1]));
        fs::remove_file(path).unwrap();
    }
}
