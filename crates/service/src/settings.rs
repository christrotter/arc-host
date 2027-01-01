//! What the user sets on this computer: a folder for copies of the setup, what's logged, and how much is kept.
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
/// How much all logs may have together, and how much there may be of how the keyboards were. Both are in MB.
const LOG_SPACE: &str = "logSpace";
const METRICS_SPACE: &str = "metricsSpace";
const DEBUG: &str = "debug";
const TRACKBALL_DAYS: &str = "trackballDays";
/// How the user wants the app itself: its theme and such. It's the app's business what's in there.
const APP: &str = "app";

/// In MB. With less there'd be no room for more than what's written just now.
const SPACE: RangeInclusive<u32> = 20..=10_000;
const USUAL_SPACE: u32 = 250;
/// The same in bytes, for what has to write before there are settings.
pub const MOST_LOGS: u64 = USUAL_SPACE as u64 * 1_000_000;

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

    /// In MB.
    fn space(&self, name: &str) -> u32 {
        lock(&self.all).get(name).and_then(|value| within(value, &SPACE)).unwrap_or(USUAL_SPACE)
    }

    /// How much all logs may have together, in bytes.
    pub fn log_space(&self) -> u64 {
        u64::from(self.space(LOG_SPACE)) * 1_000_000
    }

    /// How much there may be of how the keyboards were, in bytes.
    pub fn metrics_space(&self) -> u64 {
        u64::from(self.space(METRICS_SPACE)) * 1_000_000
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
        let app = lock(&self.all).get(APP).cloned().unwrap_or_else(|| json!({}));
        json!({
            FOLDER: self.folder(),
            FIRMWARE: self.firmware(),
            LOG_SPACE: self.space(LOG_SPACE),
            METRICS_SPACE: self.space(METRICS_SPACE),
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
                (LOG_SPACE | METRICS_SPACE, value) => within(value, &SPACE).is_some(),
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
        fs::write(&path, r#"{"later": [1], "logSpace": 3}"#).unwrap();
        let settings = Settings::open(path.clone());
        assert_eq!(
            settings.json(),
            json!({"folder": null, "firmware": null, "logSpace": 250, "metricsSpace": 250, "debug": "off", "trackballDays": 45, "app": {}})
        );
        let change = |changes: Value| settings.change(changes.as_object().unwrap());
        change(json!({"folder": "/some/where", "app": {"theme": "8-bit"}})).unwrap();
        change(json!({"trackballDays": 60})).unwrap();
        assert_eq!(settings.trackball_days(), Some(60));
        change(json!({"trackballDays": null, "logSpace": 50, "metricsSpace": 100, "debug": "keyboard"})).unwrap();
        assert_eq!((settings.log_space(), settings.metrics_space()), (50_000_000, 100_000_000));
        for wrong in [
            json!({"folder": "some/where"}),
            json!({"firmware": "/some/where"}),
            json!({"app": 1}),
            json!({"logSpace": 1}),
            json!({"trackballDays": 0}),
            json!({"metricsSpace": "50"}),
            json!({"debug": true}),
            json!({"folder": null, "colour": 1}),
        ] {
            change(wrong).unwrap_err();
        }
        let again = Settings::open(path.clone());
        let kept = json!({"folder": "/some/where", "firmware": null, "logSpace": 50, "metricsSpace": 100, "debug": "keyboard", "trackballDays": null, "app": {"theme": "8-bit"}});
        assert_eq!(again.json(), kept);
        assert_eq!(lock(&again.all)["later"], json!([1]));
        fs::remove_file(path).unwrap();
    }
}
