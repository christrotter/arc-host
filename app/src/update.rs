//! Newer apps: whether there's one in the releases on GitHub, and one in this one's place. And a service that's from the
//! same build as the app. `docs/releases.md` has how one is made.

use std::path::Path;
use std::sync::{Mutex, Once, PoisonError};
use std::{env, fs, process, thread};

use serde::Serialize;
use serde_json::{Value, json};

use crate::service;

/// This one's.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Another address to look for releases at, to try it out. What comes from there is checked like any other.
const ELSEWHERE: &str = "ARC_HOST_RELEASES";

/// A newer app than this one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Newer {
    pub version: String,
    /// what's new in it, as the release says
    pub notes: String,
    #[serde(skip)]
    address: String,
}

/// The one that was found last.
static FOUND: Mutex<Option<Newer>> = Mutex::new(None);

fn number(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<_> = version.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// The newest of GitHub's list of releases, if it's newer than this version and there's a file for this kind of processor.
fn newest(releases: &Value, own: &str, processor: &str) -> Option<Newer> {
    let is_out = |release: &&Value| release["draft"] == false && release["prerelease"] == false;
    let all = releases.as_array()?.iter().filter(is_out).filter_map(|release| {
        let version = release["tag_name"].as_str()?.strip_prefix('v')?;
        let name = format!("Arc-Host-{version}-{processor}.zip");
        let file = release["assets"].as_array()?.iter().find(|file| file["name"] == *name)?;
        let address = file["browser_download_url"].as_str()?.into();
        let notes = release["body"].as_str().unwrap_or_default().trim().into();
        Some((number(version)?, Newer { version: version.into(), notes, address }))
    });
    let (version, newer) = all.max_by_key(|(version, _)| *version)?;
    (Some(version) > number(own)).then_some(newer)
}

/// Looks for a newer app.
pub fn look() -> Result<Option<Newer>, String> {
    if !os::update::HAS_UPDATES {
        return Err("there are no updates for this computer's system yet".into());
    }
    let repo = env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/");
    let address = env::var(ELSEWHERE).unwrap_or(format!("https://api.github.com/repos/{repo}/releases?per_page=20"));
    let failed = |why| format!("couldn't look for updates: {why}");
    let text = os::update::fetch(&address, 20, None).map_err(failed)?;
    let releases: Value = serde_json::from_slice(&text).map_err(|why| failed(why.to_string()))?;
    let processor = if env::consts::ARCH == "aarch64" { "arm64" } else { env::consts::ARCH };
    let found = newest(&releases, VERSION, processor);
    FOUND.lock().unwrap_or_else(PoisonError::into_inner).clone_from(&found);
    Ok(found)
}

/// Gets the one that was found, and puts it in this one's place.
pub fn install_found() -> Result<(), String> {
    let found = FOUND.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Newer { version, address, .. } = found.ok_or("there's no update")?;
    refuse_while_busy("Update")?;
    let file = env::temp_dir().join(format!("arc-host-{version}-{}.zip", process::id()));
    let done = os::update::fetch(&address, 600, Some(&file))
        .map_err(|why| format!("couldn't download it: {why}"))
        .and_then(|_| install(&file, Some(&version)));
    _ = fs::remove_file(&file);
    done
}

/// `what` is what the user can do later.
pub fn refuse_while_busy(what: &str) -> Result<(), String> {
    // one that doesn't answer isn't doing anything either
    let is_free = !service::ask(json!({"do": "status"})).is_ok_and(|status| is_busy(&status));
    is_free.then_some(()).ok_or_else(|| format!("Firmware is being installed or built. {what} once that's done"))
}

/// Whether the service can't be stopped or started again now, by its status.
fn is_busy(status: &Value) -> bool {
    !status["install"]["now"].is_null() || status["building"]["isRunning"] == true || status["bare"]["isOver"] == false
}

/// Puts the app in this file in this one's place. With a version, it has to be that one.
pub fn install(file: &Path, version: Option<&str>) -> Result<(), String> {
    refuse_while_busy("Update")?;
    let build = os::update::install(file, version)?;
    service::note_info(format!("updated to the build of {build}"));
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
    fn which_release_is_newer() {
        let release = |version: &str, more: Value| {
            let files = ["arm64.zip", "arm64.dmg"].map(|end| {
                let name = format!("Arc-Host-{version}-{end}");
                json!({"browser_download_url": format!("https://example.com/{name}"), "name": name})
            });
            let mut all = json!({"tag_name": format!("v{version}"), "body": "- new\n", "draft": false,
                "prerelease": false, "assets": files});
            all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            all
        };
        let plain = |version| release(version, json!({}));
        let all = json!([
            plain("0.9.0"),
            plain("0.10.0"),
            release("0.11.0", json!({"draft": true})),
            release("0.12.0", json!({"prerelease": true})),
            release("0.13.0", json!({"assets": []})),
            release("0.14.0", json!({"tag_name": "0.14.0-odd"})),
        ]);
        let found = newest(&all, "0.9.1", "arm64").unwrap();
        assert_eq!((found.version.as_str(), found.notes.as_str()), ("0.10.0", "- new"));
        assert_eq!(found.address, "https://example.com/Arc-Host-0.10.0-arm64.zip");
        assert_eq!(newest(&all, "0.10.0", "arm64"), None, "it's this one");
        assert_eq!(newest(&all, "1.0.0", "arm64"), None, "this one is newer");
        assert_eq!(newest(&all, "0.1.0", "x86_64"), None, "there's none for this computer");
        assert_eq!(newest(&json!([]), "0.1.0", "arm64"), None);
        assert_eq!(newest(&json!({"message": "no"}), "0.1.0", "arm64"), None);
    }

    /// `ARC_HOST_RELEASES` is the address of a list with a newer one in it.
    #[test]
    #[ignore = "it needs a list of releases"]
    fn a_list_from_elsewhere() {
        let found = look().unwrap().unwrap();
        let file = env::temp_dir().join(format!("arc-host-test-{}.zip", process::id()));
        os::update::fetch(&found.address, 60, Some(&file)).unwrap();
        assert!(fs::read(&file).unwrap().starts_with(b"PK"));
        fs::remove_file(file).unwrap();
    }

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
