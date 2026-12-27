//! Newer apps, and how the app is opened. There's no installer for Windows yet, so there are no updates either.

use std::env;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use super::NO_WINDOW;

/// Whether there are updates for this OS, and this can install them.
pub const HAS_UPDATES: bool = false;
/// Given to the app when it's to have only its icon, and no window yet.
pub const QUIET: &str = "--quiet";

/// Gets what's at an address, into a file if there's one to put it in. It takes no longer than this many seconds.
pub fn fetch(address: &str, most: u32, to: Option<&Path>) -> Result<Vec<u8>, String> {
    // Windows's own, whatever else is on the path
    let root = env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut curl = Command::new(Path::new(&root).join("System32\\curl.exe"));
    // not what's in the user's own settings for it, and nothing about them or their computer
    curl.args(["--disable", "--silent", "--show-error", "--fail", "--location", "--user-agent", "arc-host"]);
    curl.args(["--max-time", &most.to_string()]).creation_flags(NO_WINDOW);
    if let Some(to) = to {
        curl.arg("--output").arg(to);
    }
    let done = curl.args(["--", address]).output().map_err(|why| why.to_string())?;
    if done.status.success() {
        return Ok(done.stdout);
    }
    let why = String::from_utf8_lossy(&done.stderr);
    // it begins with `curl: (6) `
    Err(why.trim().split_once(") ").map_or(why.trim(), |(_, why)| why).into())
}

/// None, as this isn't an installed app.
pub fn build() -> Option<String> {
    None
}

pub fn install(_file: &Path, _version: Option<&str>) -> Result<String, String> {
    Err("there are no updates for Windows yet".into())
}

/// Opens the app as soon as this program has ended.
pub fn open_again() -> Result<(), String> {
    Err("there are no updates for Windows yet".into())
}

/// Opens the app with only its icon. If it's open already, the new one ends by itself.
pub fn open_quietly() -> Result<(), String> {
    let app = env::current_exe().map_err(|why| why.to_string())?;
    Command::new(app).arg(QUIET).spawn().map(|_| ()).map_err(|why| why.to_string())
}
