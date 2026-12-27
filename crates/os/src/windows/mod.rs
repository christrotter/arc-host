//! Windows. Nothing here needs a permission. The browser's site and the meeting keys aren't built yet.

mod apps;
mod drives;
mod front;
pub mod login;
mod pointer;
mod process;
mod registry;
mod shell;
pub mod socket;
pub mod update;
mod window;

use std::io;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

pub use apps::{app_at, app_with_id, app_with_name, open_address, reveal, running_apps};
pub use drives::Bootloaders;
pub use front::watch_front;
pub use pointer::pick_app;
pub use process::{Stop, ask_to_stop, is_first, is_running, time, when_opened_again};
pub use shell::{end_group, in_shell, installed, python};
pub use window::{keep_frame, pick_file, pick_folder};

use crate::{Allowed, Folders, May, short_name};

pub const OS: model::Os = model::Os::Windows;

/// None: there's no way to read a site yet.
pub const BROWSER: &str = "";

/// For a program with text output that's started by one without a console: no black window comes up.
const NO_WINDOW: u32 = 0x0800_0000;

pub fn folders() -> Folders {
    let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("C:\\"));
    let of = |name: &str, usual: &str| std::env::var_os(name).map_or_else(|| home.join(usual), PathBuf::from);
    Folders {
        data: of("APPDATA", "AppData\\Roaming").join("arc-host"),
        logs: of("LOCALAPPDATA", "AppData\\Local").join("arc-host\\logs"),
        old_host: home.join("Documents\\qmk-hid-host"),
    }
}

/// The computer's name, short enough for a file on the keyboard.
pub fn computer_name() -> String {
    short_name(&std::env::var("COMPUTERNAME").unwrap_or_default())
}

/// Starts the one that the user has picked in the settings.
pub fn start_screensaver() -> io::Result<()> {
    let program = registry::text(registry::USER, "Control Panel\\Desktop", "SCRNSAVE.EXE");
    let program = program.filter(|program| !program.is_empty());
    let program = program.ok_or_else(|| io::Error::other("no screen saver is set in Windows's settings"))?;
    Command::new(program).arg("/s").creation_flags(NO_WINDOW).spawn().map(|_| ())
}

pub fn site() -> Option<String> {
    None
}

pub fn allow_site(_ask: bool) -> Allowed {
    Allowed::NotHere
}

pub fn allow_control(_ask: bool) -> Allowed {
    Allowed::NotHere
}

pub fn show_privacy(_what: May) -> Result<(), String> {
    Err("there's nothing to allow on Windows".into())
}

/// A text of Windows's, up to its zero.
fn text_of(wide: &[u16]) -> String {
    let end = wide.iter().position(|unit| *unit == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}
