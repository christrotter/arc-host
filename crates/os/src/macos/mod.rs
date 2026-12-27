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
mod window;

use std::io;
use std::path::PathBuf;
use std::process::Command;

pub use apps::{app_at, app_with_id, app_with_name, open_address, reveal, running_apps};
pub use crosshair::pick_app;
pub use drives::Bootloaders;
pub use events::{BROWSER, allow_control, allow_site, show_privacy, site};
pub use front::watch_front;
pub use process::{Stop, ask_to_stop, is_first, is_running, time, when_opened_again};
pub use shell::{end_group, in_shell, installed, python};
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

pub fn start_screensaver() -> io::Result<()> {
    let status = Command::new("/usr/bin/open").args(["-a", "ScreenSaverEngine"]).status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other("open didn't start it")) }
}
