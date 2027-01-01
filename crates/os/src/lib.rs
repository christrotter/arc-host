//! What the service and the app need from the OS. Everything that's different on another OS is in this crate and nowhere
//! else. Each OS has a module with the same functions, and only macOS's is written.

#[cfg(target_os = "macos")]
mod macos;
mod socket;
mod usb;

use std::path::PathBuf;

#[cfg(target_os = "macos")]
use macos as this;
pub use socket::{Connection, Listener, SOCKET};
pub use this::{
    BROWSER, Bootloaders, OS, Stop, allow_control, allow_site, app_at, app_with_id, app_with_name, computer_name,
    end_group, find_on_network, folders, in_shell, installed, installed_apps, is_running, keep_frame, login,
    open_address, pick_app, pick_file, pick_folder, reveal, running_apps, show_privacy, site, start_screensaver, time,
    update, watch_front, watch_volume,
};
pub use usb::Hid;

/// The app in front.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct App {
    pub bundle_id: Option<String>,
    pub name: Option<String>,
}

/// An app on this computer, as people know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub bundle_id: String,
    pub name: String,
    /// a PNG
    pub picture: Option<Vec<u8>>,
}

/// Something that the user has to allow first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    /// read the browser's site
    ReadSite,
    /// control other apps, for the meeting keys in Zoom, Teams and Slack
    Control,
}

/// Whether the user lets this program do something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allowed {
    Yes,
    No,
    NotAsked,
    /// the other app isn't running, and the OS only says it while it is
    NotRunning,
}

/// Where the program's own files go. Each is made when something's first written to it.
#[derive(Clone, Debug)]
pub struct Folders {
    pub data: PathBuf,
    pub logs: PathBuf,
    /// the old host's, which this only reads
    pub old_host: PathBuf,
}

/// Whether the OS starts the service when the user logs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    On,
    /// it can run now, but the OS doesn't start it at the next login
    NotAtLogin,
    /// it isn't to run at all
    Off,
    /// the user has turned it off in the OS's settings, and only they can turn it on again
    NeedsUser,
    /// this program isn't in an app that has a service
    NotFound,
}

/// The site that an address is on: its host, without anything around it.
fn site_of(address: &str) -> Option<String> {
    let (_, rest) = address.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    let host = match host.strip_prefix('[') {
        Some(ipv6) => ipv6.split(']').next()?,
        None => host.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_lowercase())
}

/// Names a computer in up to eight ASCII letters and digits: the first five and the last three, so that two computers of
/// the same person come out different.
fn short_name(name: &str) -> String {
    let all: Vec<char> = name.chars().filter(char::is_ascii_alphanumeric).collect();
    match all.len() {
        0 => "computer".into(),
        1..=8 => all.into_iter().collect(),
        len => all[..5].iter().chain(&all[len - 3..]).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites() {
        let site = |address| site_of(address);
        assert_eq!(site("https://docs.example.com/a/b?c=1#d").as_deref(), Some("docs.example.com"));
        assert_eq!(site("https://Example.com").as_deref(), Some("example.com"));
        assert_eq!(site("http://localhost:8080/x").as_deref(), Some("localhost"));
        assert_eq!(site("https://user:word@example.com:444?x").as_deref(), Some("example.com"));
        assert_eq!(site("http://[::1]:8080/").as_deref(), Some("::1"));
        assert_eq!(site("chrome://newtab/").as_deref(), Some("newtab"));
        for none in ["about:blank", "file:///Users/someone/x.html", "", "https://"] {
            assert_eq!(site(none), None, "{none}");
        }
    }

    /// As the old host names them, so a file says the same computer whichever wrote it.
    #[test]
    fn names() {
        assert_eq!(short_name("Sam's MacBook Pro"), "SamsMPro");
        assert_eq!(short_name("Sam's Mac mini"), "SamsMini");
        assert_eq!(short_name("mini"), "mini");
        assert_eq!(short_name("Büro 12"), "Bro12");
        assert_eq!(short_name("日本"), "computer");
    }
}
