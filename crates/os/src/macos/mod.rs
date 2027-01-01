//! macOS. What needs a permission, and how it's asked for, is in `docs/macos-permissions.md`.

mod apps;
mod crosshair;
mod drives;
mod events;
mod front;
pub mod login;
mod process;
mod shell;
pub mod update;
mod volume;
mod window;

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub use apps::{app_at, app_with_id, app_with_name, installed_apps, open_address, reveal, running_apps};
pub use crosshair::pick_app;
pub use drives::Bootloaders;
pub use events::{BROWSER, allow_control, allow_site, show_privacy, site};
pub use front::watch_front;
pub use process::{Stop, is_running, time};
pub use shell::{end_group, in_shell, installed};
pub use volume::watch_volume;
pub use window::{keep_frame, pick_file, pick_folder};

use crate::{Folders, short_name};

pub const OS: model::Os = model::Os::MacOs;

pub fn folders() -> Folders {
    let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    Folders {
        data: home.join("Library/Application Support/arc-host"),
        logs: home.join("Library/Logs/arc-host"),
        old_host: home.join("Documents/qmk-hid-host"),
    }
}

/// The computer's name, short enough for a file on the keyboard.
pub fn computer_name() -> String {
    let name = Command::new("/usr/sbin/scutil").args(["--get", "ComputerName"]).output();
    short_name(&name.map(|name| String::from_utf8_lossy(&name.stdout).into_owned()).unwrap_or_default())
}

/// What's on the local network with this kind of service, such as `_wled._tcp`, by its address. It looks for `wait`.
pub fn find_on_network(service: &str, wait: Duration) -> io::Result<Vec<String>> {
    // it goes on until it's stopped, and says each one as it's found
    let mut looking = Command::new("/usr/bin/dns-sd").args(["-B", service, "local."]).stdout(Stdio::piped()).spawn()?;
    std::thread::sleep(wait);
    looking.kill()?;
    Ok(found(&String::from_utf8_lossy(&looking.wait_with_output()?.stdout), service))
}

/// A line is "12:00:00.100  Add  2  14 local.  _wled._tcp.  wled-desk".
fn found(said: &str, service: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for line in said.lines() {
        let Some((before, name)) = line.split_once(&format!(" {service}.")) else { continue };
        let address = format!("{}.local", name.trim());
        match before.split_whitespace().nth(1) {
            Some("Add") if !all.contains(&address) => all.push(address),
            Some("Rmv") => all.retain(|one| *one != address),
            _ => {}
        }
    }
    all
}

pub fn start_screensaver() -> io::Result<()> {
    let status = Command::new("/usr/bin/open").args(["-a", "ScreenSaverEngine"]).status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other("open didn't start it")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_found_on_the_network() {
        let said = "Browsing for _wled._tcp.local.\nDATE: ---Thu 31 Dec 2026---\n12:00:00.000  ...STARTING...\n\
                    Timestamp     A/R    Flags  if Domain               Service Type         Instance Name\n\
                    12:00:00.100  Add        3  14 local.               _wled._tcp.          wled-desk\n\
                    12:00:00.100  Add        2  15 local.               _wled._tcp.          wled-desk\n\
                    12:00:00.200  Add        2  14 local.               _wled._tcp.          wled-shelf\n\
                    12:00:00.300  Add        2  14 local.               _wled._tcp.          gone\n\
                    12:00:00.400  Rmv        0  14 local.               _wled._tcp.          gone\n";
        assert_eq!(found(said, "_wled._tcp"), ["wled-desk.local", "wled-shelf.local"]);
        assert!(found("", "_wled._tcp").is_empty());
    }
}
