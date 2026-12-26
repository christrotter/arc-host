//! A newer app in this one's place, and a service that's from the same build as the app.

use std::path::Path;
use std::sync::Once;
use std::thread;

use serde_json::{Value, json};

use crate::service;

/// Why the service can't be started again now, by its status.
fn is_busy(status: &Value) -> bool {
    !status["install"]["now"].is_null() || status["building"]["isRunning"] == true || status["bare"]["isOver"] == false
}

pub fn install(file: &Path) -> Result<(), String> {
    // one that doesn't answer isn't doing anything either
    if service::ask(json!({"do": "status"})).is_ok_and(|status| is_busy(&status)) {
        return Err("Firmware is being installed or built. Update once that's done".into());
    }
    let build = os::update::install(file)?;
    service::note(format!("updated to the build of {build}"));
    Ok(())
}

/// The last thing that this app does after an update.
pub fn start_again() {
    if let Err(why) = os::login::restart().and_then(|()| os::update::open_again()) {
        service::note(format!("it couldn't start again: {why}"));
    }
}

/// Starts the service again if it's from another build: somebody has put a new app in the old one's place by hand. It's
/// tried once, or a service from elsewhere would never get to work.
pub fn hear(event: &Value) {
    static ONCE: Once = Once::new();
    if event["event"] != "here" || is_busy(&event["status"]) {
        return;
    }
    let theirs = event["status"]["build"].as_str().map(String::from);
    ONCE.call_once(|| {
        thread::spawn(move || {
            if os::update::build().is_some_and(|own| theirs.as_ref() != Some(&own)) {
                _ = os::login::restart();
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_keeps_the_service_busy() {
        let idle = json!({"install": {"now": null, "ended": null}, "building": {"isRunning": false}, "bare": null});
        assert!(!is_busy(&idle));
        for (part, value) in [
            ("install", json!({"now": {"words": "x"}})),
            ("building", json!({"isRunning": true})),
            ("bare", json!({"isOver": false})),
        ] {
            let mut busy = idle.clone();
            busy[part] = value;
            assert!(is_busy(&busy), "{part}");
        }
        assert!(!is_busy(&json!({"install": {"now": null}, "bare": {"isOver": true}})));
    }
}
