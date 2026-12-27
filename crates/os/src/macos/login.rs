//! Whether macOS starts the service at login, and with it the app's icon in the menu bar. The app that this program is in has to have it in
//! `Contents/Library/LaunchAgents`.
#![allow(unsafe_code)]

use std::env;
use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use objc2::rc::Retained;
use objc2_foundation::NSString;
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use super::update;
use crate::Login;

/// The service's name for macOS, which its file in the app has too.
pub const NAME: &str = "local.arc-host.service";
/// What shows the app's icon after login. It's on whenever the service is.
const ICON: &str = "local.arc-host.icon";

fn agent(name: &str) -> Retained<SMAppService> {
    // SAFETY: it only takes the name
    unsafe { SMAppService::agentServiceWithPlistName(&NSString::from_str(&format!("{name}.plist"))) }
}

fn service() -> Retained<SMAppService> {
    agent(NAME)
}

/// Has the icon come at login if the service does. An app from before there was such a thing has only the service on.
pub fn keep_icon() {
    let icon = agent(ICON);
    // SAFETY: they take nothing. Without it everything else works, so it doesn't matter if it fails
    unsafe {
        if status() == Login::On && icon.status() != SMAppServiceStatus::Enabled {
            _ = icon.registerAndReturnError();
        }
    }
}

/// Starts it again if it's on, as after an update.
pub fn restart() -> Result<(), String> {
    /// far longer than it takes
    const MOST: Duration = Duration::from_secs(10);
    if status() != Login::On {
        return Ok(());
    }
    // launchctl waits for ever if macOS can't start it
    let (tell, told) = channel();
    thread::spawn(move || _ = tell.send(kickstart(&["-k"])));
    if let Ok(Ok(())) = told.recv_timeout(MOST) {
        return Ok(());
    }
    // macOS may look for it where the app was before. This tells it where that is now
    stop()?;
    // it isn't off at once
    thread::sleep(Duration::from_secs(1));
    start()
}

fn kickstart(how: &[&str]) -> Result<(), String> {
    launchctl("kickstart", how)
}

fn launchctl(what: &str, how: &[&str]) -> Result<(), String> {
    // SAFETY: it can't fail
    let service = format!("gui/{}/{NAME}", unsafe { libc::getuid() });
    let done = Command::new("/bin/launchctl").arg(what).args(how).arg(service).output();
    let done = done.map_err(|why| why.to_string())?;
    if done.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().into()) }
}

/// Asks it to end, and it's still started at the next login. It finishes a save first, so it may take a few seconds. It
/// ends without an error then, so macOS doesn't start it again.
pub fn end() -> Result<(), String> {
    launchctl("kill", &["SIGTERM"])
}

/// macOS only sees which app a program is in by the path that it was started with. So if that's a link, this starts the
/// program again by its own path, and doesn't return.
pub fn leave_link() -> io::Result<()> {
    let path = env::current_exe()?;
    let own = path.canonicalize()?;
    if own == path { Ok(()) } else { Err(Command::new(own).args(env::args_os().skip(1)).exec()) }
}

/// Whether the app that this program is in has the service.
fn is_in_app() -> bool {
    let program = env::current_exe().ok();
    let contents = program.as_deref().and_then(|program| program.parent()?.parent());
    contents.is_some_and(|contents| contents.join(format!("Library/LaunchAgents/{NAME}.plist")).exists())
}

pub fn status() -> Login {
    // SAFETY: it only asks
    match unsafe { service().status() } {
        SMAppServiceStatus::Enabled => Login::On,
        SMAppServiceStatus::NotRegistered => Login::Off,
        SMAppServiceStatus::RequiresApproval => Login::NeedsUser,
        // that's also what it says of a service that has never been on
        _ if is_in_app() => Login::Off,
        _ => Login::NotFound,
    }
}

/// Starts it if it doesn't run, now and at every login. If only the user can, this shows them where.
pub fn start() -> Result<(), String> {
    if update::is_unmoved() {
        return Err("Move Arc Host to the Applications folder first, and open it from there".into());
    }
    if status() == Login::Off {
        // SAFETY: it takes nothing
        unsafe { service().registerAndReturnError() }.map_err(|why| why.localizedDescription().to_string())?;
    }
    match status() {
        // it was on before, and has ended
        Login::On => {
            keep_icon();
            kickstart(&[])
        }
        Login::Off => Err("macOS didn't start it".into()),
        Login::NeedsUser => {
            // SAFETY: it only opens the settings
            unsafe { SMAppService::openSystemSettingsLoginItems() };
            Err("macOS has it turned off. Turn Arc Host on in the settings that have just opened".into())
        }
        Login::NotFound => Err("this app has no service in it".into()),
    }
}

/// Ends it, and it isn't started at login any more.
pub fn stop() -> Result<(), String> {
    // SAFETY: they take nothing. The icon's may not be on
    _ = unsafe { agent(ICON).unregisterAndReturnError() };
    unsafe { service().unregisterAndReturnError() }.map_err(|why| why.localizedDescription().to_string())
}
