//! Whether Windows starts the service at sign-in, and with it the app's icon. It's the user's own list of programs in the
//! registry, which the settings show as "Startup". It isn't a "Windows service": those can't see which app is in front.

use std::env;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::{NO_WINDOW, apps, process, registry};
use crate::Login;

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Where the settings note what the user has turned off there.
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const SERVICE: &str = "Arc Host service";
/// What shows the app's icon after sign-in. It's on whenever the service is.
const ICON: &str = "Arc Host";

/// Has the service start itself again when it fails, as Windows doesn't.
const KEEP: &str = "--keep";
/// Its own process, so it stays when the app or a terminal ends.
const DETACHED: u32 = 0x0000_0200;

/// Next to this program.
fn program(name: &str) -> Option<PathBuf> {
    Some(env::current_exe().ok()?.with_file_name(name)).filter(|path| path.is_file())
}

fn service() -> Option<PathBuf> {
    program("arc-service.exe")
}

/// How the registry has it.
fn line(program: &Path, argument: &str) -> String {
    format!("\"{}\" {argument}", program.display())
}

/// The service's processes: itself, and the one that starts it again if it fails.
fn running() -> Vec<u32> {
    let Some(service) = service() else { return vec![] };
    let own = |process: &u32| process::path_of(*process).is_some_and(|path| path == service);
    let all = process::all().into_iter().filter(|(_, name)| name.eq_ignore_ascii_case("arc-service.exe"));
    all.map(|(process, _)| process).filter(own).collect()
}

pub fn status() -> Login {
    let Some(service) = service() else { return Login::NotFound };
    if registry::text(registry::USER, RUN, SERVICE) != Some(line(&service, KEEP)) {
        return Login::Off;
    }
    // it's odd if the user has turned it off
    let is_off = registry::first_byte(registry::USER, APPROVED, SERVICE).is_some_and(|byte| byte % 2 == 1);
    if is_off { Login::NeedsUser } else { Login::On }
}

/// Has the icon come at sign-in if the service does.
pub fn keep_icon() {
    if let Some(app) = program("arc-host.exe").filter(|_| status() == Login::On) {
        // without it everything else works
        _ = registry::set_text(registry::USER, RUN, ICON, &line(&app, "--at-login"));
    }
}

fn run() -> Result<(), String> {
    if !running().is_empty() {
        return Ok(());
    }
    let mut command = Command::new(service().ok_or("arc-service.exe isn't next to this program")?);
    command.arg(KEEP).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.creation_flags(NO_WINDOW | DETACHED).spawn().map(|_| ()).map_err(|why| why.to_string())
}

/// Starts it if it doesn't run, now and at every sign-in. If only the user can, this shows them where.
pub fn start() -> Result<(), String> {
    let service = service().ok_or("arc-service.exe isn't next to this program")?;
    registry::set_text(registry::USER, RUN, SERVICE, &line(&service, KEEP))?;
    if status() == Login::NeedsUser {
        _ = apps::open("ms-settings:startupapps");
        return Err("Windows has it turned off. Turn Arc Host service on in the settings that have just opened".into());
    }
    keep_icon();
    run()
}

/// Asks it to end, and it's still started at the next sign-in. It finishes a save first, so it may take a few seconds.
pub fn end() -> Result<(), String> {
    let (listen, others): (Vec<_>, Vec<_>) = running().into_iter().partition(|process| process::ask_to_stop(*process));
    // Only the one that would start it again doesn't listen. The service goes on without it, and then ends
    others.into_iter().for_each(process::kill);
    if listen.is_empty() { Err("the service doesn't run".into()) } else { Ok(()) }
}

/// Ends it, and it isn't started at sign-in any more.
pub fn stop() -> Result<(), String> {
    registry::remove(registry::USER, RUN, ICON)?;
    registry::remove(registry::USER, RUN, SERVICE)?;
    _ = end();
    Ok(())
}

/// Starts it again if it's on, as after an update.
pub fn restart() -> Result<(), String> {
    /// a save that it finishes first takes a few seconds
    const MOST: Duration = Duration::from_secs(20);
    if status() != Login::On {
        return Ok(());
    }
    _ = end();
    let until = Instant::now() + MOST;
    while !running().is_empty() {
        if Instant::now() > until {
            return Err("the service hasn't stopped yet".into());
        }
        thread::sleep(Duration::from_millis(50));
    }
    run()
}

/// Windows starts programs by their own path, so there's nothing to leave.
pub fn leave_link() -> io::Result<()> {
    Ok(())
}
