//! Whether macOS starts the service at login, and with it the app's icon in the menu bar. The app that this program is in has to have it in
//! `Contents/Library/LaunchAgents`.
//!
//! Taking the service out of the login items also ends it. So to have it run now but not at login, it stays in them, and a
//! file says in which login it may run. In any other it ends as soon as macOS has started it.
#![allow(unsafe_code)]

use std::env;
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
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

/// In the service's folder. While it's there, the service isn't started at login.
const NOT_AT_LOGIN: &str = "not-at-login";

fn not_at_login() -> PathBuf {
    super::folders().data.join(NOT_AT_LOGIN)
}

/// What's another one after each login and each start of the computer.
fn this_login() -> String {
    /// `getaudit_addr`'s answer, as `bsm/audit.h` has it.
    #[repr(C)]
    #[derive(Default)]
    struct About {
        user: u32,
        masks: [u32; 2],
        port: i32,
        address_kind: u32,
        address: [u32; 4],
        session: i32,
        flags: u64,
    }
    unsafe extern "C" {
        fn getaudit_addr(about: *mut About, size: libc::c_int) -> libc::c_int;
    }
    let mut about = About::default();
    // SAFETY: it writes no more than the size that it's given
    unsafe { getaudit_addr(&mut about, size_of::<About>() as libc::c_int) };
    let start = Command::new("/usr/sbin/sysctl").args(["-n", "kern.bootsessionuuid"]).output();
    let start = start.map(|start| String::from_utf8_lossy(&start.stdout).trim().to_owned()).unwrap_or_default();
    format!("{start} {}", about.session)
}

/// Whether the service, or the icon, may run in this login.
pub fn may_run() -> bool {
    may_run_in(&not_at_login(), &this_login())
}

fn may_run_in(file: &Path, login: &str) -> bool {
    fs::read_to_string(file).map_or(true, |allowed| allowed.trim() == login)
}

/// The user starts it, so it may run until they log out.
fn let_run(file: &Path, login: &str) -> io::Result<()> {
    if file.exists() { fs::write(file, login) } else { Ok(()) }
}

/// Whether it's started at the next login. That changes nothing now.
pub fn set_at_login(is_at_login: bool) -> Result<(), String> {
    let file = not_at_login();
    let done = if is_at_login {
        fs::remove_file(&file).or_else(|why| if why.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(why) })
    } else {
        fs::create_dir_all(super::folders().data).and_then(|()| fs::write(&file, this_login()))
    };
    done.map_err(|why| format!("couldn't change it: {why}"))
}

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
        if is_registered() && icon.status() != SMAppServiceStatus::Enabled {
            _ = icon.registerAndReturnError();
        }
    }
}

/// Starts it again if it's on, as after an update.
pub fn restart() -> Result<(), String> {
    /// far longer than it takes
    const MOST: Duration = Duration::from_secs(10);
    if !is_registered() {
        return Ok(());
    }
    let_run(&not_at_login(), &this_login()).map_err(|why| why.to_string())?;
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

fn is_registered() -> bool {
    matches!(status(), Login::On | Login::NotAtLogin)
}

pub fn status() -> Login {
    // SAFETY: it only asks
    match unsafe { service().status() } {
        SMAppServiceStatus::Enabled if not_at_login().exists() => Login::NotAtLogin,
        SMAppServiceStatus::Enabled => Login::On,
        SMAppServiceStatus::NotRegistered => Login::Off,
        SMAppServiceStatus::RequiresApproval => Login::NeedsUser,
        // that's also what it says of a service that has never been on
        _ if is_in_app() => Login::Off,
        _ => Login::NotFound,
    }
}

/// Starts it if it doesn't run. It's also started at every login then, unless the user doesn't want that. If only the user
/// can start it, this shows them where.
pub fn start() -> Result<(), String> {
    if update::is_unmoved() {
        return Err("Move Arc Host to the Applications folder first, and open it from there".into());
    }
    let_run(&not_at_login(), &this_login()).map_err(|why| why.to_string())?;
    if status() == Login::Off {
        // SAFETY: it takes nothing
        unsafe { service().registerAndReturnError() }.map_err(|why| why.localizedDescription().to_string())?;
    }
    match status() {
        // it was on before, and has ended
        Login::On | Login::NotAtLogin => {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_login_it_runs_only_where_its_started() {
        let login = this_login();
        assert!(login.len() > 30 && login == this_login(), "{login}");
        let file = env::temp_dir().join(format!("arc-host-login-{}", std::process::id()));
        let_run(&file, "one").unwrap();
        assert!(!file.exists() && may_run_in(&file, "one"), "nobody has turned it off");
        fs::write(&file, "one").unwrap();
        assert!(may_run_in(&file, "one") && !may_run_in(&file, "two"));
        let_run(&file, "two").unwrap();
        assert!(may_run_in(&file, "two"));
        fs::remove_file(file).unwrap();
    }
}
