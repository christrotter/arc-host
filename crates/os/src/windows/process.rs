//! Which programs run, and asking one to stop.
#![allow(unsafe_code)]

use std::path::PathBuf;
use std::sync::OnceLock;
use std::{process, thread};

use ::windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use ::windows::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use ::windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use ::windows::Win32::System::SystemInformation::GetLocalTime;
use ::windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, SetEvent, TerminateProcess,
    WaitForSingleObject,
};
use ::windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use ::windows::core::{BOOL, HSTRING, PWSTR};
use wire::signals::Time;

use super::text_of;

/// Something of Windows's that's given back when it's dropped.
pub struct Handle(pub HANDLE);

// SAFETY: Windows lets every thread of the program use one
unsafe impl Send for Handle {}
// SAFETY: as above
unsafe impl Sync for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: it's ours, and nobody has it after this
        _ = unsafe { CloseHandle(self.0) };
    }
}

/// What a program that's asked to stop listens to.
fn stop_name(process: u32) -> HSTRING {
    format!("Local\\arc-host-stop-{process}").into()
}

/// The one that this program waits for, once it does.
static STOP: OnceLock<Handle> = OnceLock::new();

/// A wait for another program of ours, or the user in a terminal, to ask the program to stop.
pub struct Stop(());

/// Windows calls it on a thread of its own.
unsafe extern "system" fn on_console(what: u32) -> BOOL {
    if let Some(stop) = STOP.get() {
        // SAFETY: it's open for as long as the program runs
        _ = unsafe { SetEvent(stop.0) };
    }
    if ![CTRL_C_EVENT, CTRL_BREAK_EVENT].contains(&what) {
        // the terminal is closed, and Windows ends the program as soon as this returns
        thread::sleep(std::time::Duration::from_secs(5));
    }
    true.into()
}

impl Stop {
    pub fn catch() -> Stop {
        STOP.get_or_init(|| {
            // SAFETY: the name lives until it returns, and so does the function for as long as the program
            unsafe {
                _ = SetConsoleCtrlHandler(Some(on_console), true);
                let event = CreateEventW(None, true, false, &stop_name(process::id()));
                Handle(event.expect("Windows has room for an event"))
            }
        });
        Stop(())
    }

    pub fn wait(&self) {
        let stop = STOP.get().expect("it's made before there's a Stop");
        // SAFETY: it's open for as long as the program runs
        unsafe { WaitForSingleObject(stop.0, INFINITE) };
    }
}

/// Asks one of our programs to stop. It's false if that one doesn't listen.
pub fn ask_to_stop(process: u32) -> bool {
    // SAFETY: it only opens and sets it
    unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &stop_name(process)).map(Handle).and_then(|stop| SetEvent(stop.0)) }
        .is_ok()
}

/// Ends one at once.
pub fn kill(process: u32) {
    // SAFETY: as above
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, process).map(Handle) {
            _ = TerminateProcess(process.0, 1);
        }
    }
}

/// The local time.
pub fn time() -> Time {
    // SAFETY: it takes nothing
    let now = unsafe { GetLocalTime() };
    Time {
        year: now.wYear,
        month: now.wMonth as u8,
        day: now.wDay as u8,
        // here Sunday is 0
        weekday: if now.wDayOfWeek == 0 { 7 } else { now.wDayOfWeek as u8 },
        hour: now.wHour as u8,
        minute: now.wMinute as u8,
        second: now.wSecond as u8,
    }
}

/// Every program that runs: its number and its file's name.
pub fn all() -> Vec<(u32, String)> {
    let mut found = vec![];
    // SAFETY: the entry says how big it is, and lives longer than the calls
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Handle) else { return found };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut is_there = Process32FirstW(list.0, &mut entry).is_ok();
        while is_there {
            found.push((entry.th32ProcessID, text_of(&entry.szExeFile)));
            is_there = Process32NextW(list.0, &mut entry).is_ok();
        }
    }
    found
}

/// Where a program that runs is.
pub fn path_of(process: u32) -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    let mut size = path.len() as u32;
    // SAFETY: the buffer and its size belong together
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).map(Handle).ok()?;
        QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut size).ok()?;
    }
    Some(text_of(&path[..size as usize]).into())
}

/// Whether a program with this file name runs, with or without its `.exe`.
pub fn is_running(program: &str) -> bool {
    let name = |file: &str| file.to_lowercase().trim_end_matches(".exe").to_string();
    all().iter().any(|(_, file)| name(file) == name(program))
}

const APP: &str = "Local\\arc-host-app";
const OPENED: &str = "Local\\arc-host-opened";

/// Whether this is the only one of the app that runs. If it isn't, the other one hears that the user has opened it again.
pub fn is_first() -> bool {
    static FIRST: OnceLock<Option<Handle>> = OnceLock::new();
    let is_it = |app: &Option<Handle>| app.is_some();
    is_it(FIRST.get_or_init(|| {
        // SAFETY: the names live until these return. What went wrong is asked for right after the call
        unsafe {
            let app = CreateMutexW(None, false, &HSTRING::from(APP));
            let is_second = GetLastError() == ERROR_ALREADY_EXISTS;
            let app = app.map(Handle).ok()?;
            if !is_second {
                return Some(app);
            }
            // only the program that the user has just started may bring a window to the front, or let another one
            _ = AllowSetForegroundWindow(ASFW_ANY);
            if let Ok(opened) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(OPENED)).map(Handle) {
                _ = SetEvent(opened.0);
            }
        }
        None
    }))
}

/// Tells when the user has opened the app while it runs.
pub fn when_opened_again(tell: impl Fn() + Send + 'static) {
    // SAFETY: the name lives until it returns
    let Ok(opened) = unsafe { CreateEventW(None, false, false, &HSTRING::from(OPENED)) }.map(Handle) else { return };
    thread::spawn(move || {
        let opened = opened;
        loop {
            // SAFETY: this thread has it for as long as it runs
            unsafe { WaitForSingleObject(opened.0, INFINITE) };
            tell();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_this_program() {
        let this = std::env::current_exe().unwrap();
        let name = this.file_name().unwrap().to_str().unwrap();
        assert!(is_running(name));
        assert!(is_running(name.trim_end_matches(".exe")));
        assert!(!is_running("no-program-has-this-name"));
        assert_eq!(path_of(process::id()).unwrap().file_name(), this.file_name());
    }

    #[test]
    fn it_can_be_asked_to_stop() {
        assert!(!ask_to_stop(process::id()), "it doesn't listen yet");
        let stop = Stop::catch();
        let waits = thread::spawn(move || stop.wait());
        assert!(ask_to_stop(process::id()));
        waits.join().unwrap();
    }

    #[test]
    fn the_time_makes_sense() {
        let Time { year, month, day, weekday, hour, minute, second } = time();
        assert!(year >= 2026 && (1..=12).contains(&month) && (1..=31).contains(&day) && (1..=7).contains(&weekday));
        assert!(hour < 24 && minute < 60 && second <= 60);
    }
}
