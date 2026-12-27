//! Small things from the C library.
#![allow(unsafe_code)]

use std::ffi::CStr;
use std::mem::MaybeUninit;

use wire::signals::Time;

/// A wait for the OS, or the user in a terminal, to ask the program to stop.
pub struct Stop(libc::sigset_t);

impl Stop {
    /// Has to come before the program starts any thread: those that are there already would still be ended at once.
    pub fn catch() -> Stop {
        let mut signals = MaybeUninit::uninit();
        // SAFETY: the set is made by the first call, and the others only read or change it
        unsafe {
            libc::sigemptyset(signals.as_mut_ptr());
            for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
                libc::sigaddset(signals.as_mut_ptr(), signal);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, signals.as_ptr(), std::ptr::null_mut());
            Stop(signals.assume_init())
        }
    }

    pub fn wait(&self) {
        let mut signal = 0;
        // SAFETY: both live until it returns
        while unsafe { libc::sigwait(&self.0, &mut signal) } != 0 {}
    }
}

/// Asks one of our programs to stop. It's false if it can't be asked.
pub fn ask_to_stop(process: u32) -> bool {
    // SAFETY: it only sends the signal
    unsafe { libc::kill(process as libc::pid_t, libc::SIGTERM) == 0 }
}

/// The local time.
pub fn time() -> Time {
    let mut out = MaybeUninit::zeroed();
    // SAFETY: a zeroed tm is a valid one, so it is even if the time can't be told
    let now = unsafe {
        let now = libc::time(std::ptr::null_mut());
        libc::localtime_r(&now, out.as_mut_ptr());
        out.assume_init()
    };
    Time {
        year: (now.tm_year + 1900) as u16,
        month: now.tm_mon as u8 + 1,
        day: now.tm_mday as u8,
        // here Sunday is 0
        weekday: if now.tm_wday == 0 { 7 } else { now.tm_wday as u8 },
        hour: now.tm_hour as u8,
        minute: now.tm_min as u8,
        second: now.tm_sec as u8,
    }
}

/// Whether this is the only one of the app that runs. macOS doesn't start a second one.
pub fn is_first() -> bool {
    true
}

/// Tells when the user has opened the app while it runs. macOS tells the app itself.
pub fn when_opened_again(_: impl Fn() + Send + 'static) {}

/// Whether a program with this file name runs.
pub fn is_running(program: &str) -> bool {
    // SAFETY: each call gets a buffer and its size
    unsafe {
        let mut processes =
            vec![0 as libc::pid_t; libc::proc_listallpids(std::ptr::null_mut(), 0).max(0) as usize + 64];
        let size = std::mem::size_of_val(&processes[..]) as i32;
        let count = libc::proc_listallpids(processes.as_mut_ptr().cast(), size).max(0) as usize;
        processes.truncate(count);
        processes.into_iter().any(|process| {
            let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
            let is_there = libc::proc_pidpath(process, path.as_mut_ptr().cast(), path.len() as u32) > 0;
            let path = CStr::from_bytes_until_nul(&path).ok().and_then(|path| path.to_str().ok());
            is_there && path.and_then(|path| path.rsplit('/').next()) == Some(program)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_this_program() {
        let this = std::env::current_exe().unwrap();
        assert!(is_running(this.file_name().unwrap().to_str().unwrap()));
        assert!(!is_running("no-program-has-this-name"));
    }

    #[test]
    fn the_time_makes_sense() {
        let Time { year, month, day, weekday, hour, minute, second } = time();
        assert!(year >= 2026 && (1..=12).contains(&month) && (1..=31).contains(&day) && (1..=7).contains(&weekday));
        assert!(hour < 24 && minute < 60 && second <= 60);
        // Sakamoto's method, with Sunday as 7
        let of_month = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][month as usize - 1];
        let y = u32::from(year) - u32::from(month < 3);
        let expected = (y + y / 4 - y / 100 + y / 400 + of_month + u32::from(day)) % 7;
        assert_eq!(u32::from(weekday) % 7, expected);
    }
}
