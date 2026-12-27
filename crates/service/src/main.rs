//! `arc-service`, which the OS starts at login. macOS starts it again if it fails, and `--keep` does that elsewhere.

// or a black window comes with it
#![windows_subsystem = "windows"]

use std::path::Path;
use std::process::{Command, ExitCode, exit};
use std::sync::Arc;
use std::time::Duration;
use std::{env, fs, panic, thread};

use engine::Timing;
use os::Folders;
use service::{Config, Service, ThisComputer, log_failure, old_host};

const HELP: &str = "arc-service [--only SERIAL]...

The background program for the arcboard keyboard and the arcpedals. The computer starts it, and `arc` talks to it.

  --only SERIAL  use only the board with this USB serial, even while the old app has the others
  --keep         start it again whenever it fails, for an OS that doesn't do that
  --version      say which version this is";

/// The serials of the only boards to use, if it's told any.
fn only() -> Result<Option<Vec<String>>, String> {
    let (mut serials, mut arguments) = (Vec::new(), env::args().skip(1));
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--only" => serials.push(arguments.next().ok_or("--only needs a board's USB serial")?),
            other => return Err(format!("there's no {other}\n\n{HELP}")),
        }
    }
    Ok((!serials.is_empty()).then_some(serials))
}

/// Runs the service, and runs it again for as long as it ends with a failure.
fn keep() -> ExitCode {
    /// Between two starts, so one that always fails doesn't keep the computer busy.
    const PAUSE: Duration = Duration::from_secs(5);
    let rest: Vec<_> = env::args_os().skip(1).filter(|argument| argument != "--keep").collect();
    loop {
        let ended = env::current_exe().and_then(|own| Command::new(own).args(&rest).status());
        match ended {
            Ok(how) if how.success() => return ExitCode::SUCCESS,
            // it isn't used rightly, and won't be the next time
            Ok(how) if how.code() == Some(2) => return ExitCode::from(2),
            _ => thread::sleep(PAUSE),
        }
    }
}

/// Whether the old app leaves these boards to us.
fn are_free(serials: &[String], old_host: &Path) -> Result<(), String> {
    if serials.is_empty() || !os::is_running(old_host::PROGRAM) {
        return Ok(());
    }
    let unknown = |why: String| format!("the old app is running, and it can't be told which board it uses: {why}");
    let devices = fs::read(old_host.join("usb-devices.json")).map_err(|why| unknown(why.to_string()))?;
    for serial in serials {
        if old_host::uses(&devices, serial).map_err(unknown)? {
            return Err("the old app is using that board, so it's left alone".into());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    if env::args().any(|argument| argument == "--keep") {
        return keep();
    }
    // before there's any other thread
    let stop = os::Stop::catch();
    if let Some(argument) =
        env::args().nth(1).filter(|argument| ["--help", "-h", "--version"].contains(&argument.as_str()))
    {
        println!("{}", if argument == "--version" { env!("CARGO_PKG_VERSION") } else { HELP });
        return ExitCode::SUCCESS;
    }
    let only = match only() {
        Ok(only) => only,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(2);
        }
    };
    let Folders { data, logs, old_host } = os::folders();
    // a part that fails takes all of it down, and it's started again
    let for_failures = logs.clone();
    panic::set_hook(Box::new(move |failure| {
        eprintln!("{failure}");
        log_failure(&for_failures, &failure.to_string());
        exit(1);
    }));
    let start = || {
        are_free(only.as_deref().unwrap_or_default(), &old_host)?;
        let meeting_helper = env::current_exe().map_err(|why| why.to_string())?.with_file_name("arc-meeting");
        let dfu_util = os::installed("dfu-util");
        let config =
            Config { data, logs: logs.clone(), meeting_helper, dfu_util, only, timing: Timing::default(), faster: 1 };
        Service::start(os::Hid::default(), Arc::new(ThisComputer::new()), config)
    };
    let service = match start() {
        Ok(service) => Arc::new(service),
        Err(why) => {
            eprintln!("{why}");
            log_failure(&logs, &format!("couldn't start: {why}"));
            return ExitCode::FAILURE;
        }
    };
    let ours = service.clone();
    thread::spawn(move || {
        stop.wait();
        ours.stop();
        exit(0);
    });
    os::watch_front(move |app, since| service.front(app, since));
    ExitCode::SUCCESS
}
