//! Whether macOS starts the service at login. The app that this program is in has to have it in
//! `Contents/Library/LaunchAgents`.
#![allow(unsafe_code)]

use std::env;
use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

use objc2::rc::Retained;
use objc2_foundation::NSString;
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::Login;

/// The service's name for macOS, which its file in the app has too.
pub const NAME: &str = "local.arc-host.service";

fn service() -> Retained<SMAppService> {
    // SAFETY: it only takes the name
    unsafe { SMAppService::agentServiceWithPlistName(&NSString::from_str(&format!("{NAME}.plist"))) }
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

/// Starts it now and at every login, or stops it.
pub fn set(is_on: bool) -> Result<(), String> {
    let service = service();
    // SAFETY: neither takes anything
    let done = unsafe { if is_on { service.registerAndReturnError() } else { service.unregisterAndReturnError() } };
    done.map_err(|why| why.localizedDescription().to_string())
}
