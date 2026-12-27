//! Which app is in front. Windows says so to a thread that waits for messages.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::time::Instant;

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use ::windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GetForegroundWindow, GetMessageW, KillTimer, MSG, SetTimer,
    WINEVENT_OUTOFCONTEXT, WM_TIMER,
};

use super::apps::{Owner, name_of, owner_of};
use crate::App;

/// A Store app's window comes before the app that's in it. This is between two looks for that one, and how many there are.
const LOOK: u32 = 50;
const LOOKS: u32 = 20;

type Hear = Box<dyn Fn(App, Instant)>;

thread_local! {
    static HEAR: RefCell<Option<Hear>> = const { RefCell::new(None) };
    /// how many looks are left
    static LEFT: Cell<u32> = const { Cell::new(0) };
}

/// Says what's in front now. It's false if that can't be told yet.
fn tell(since: Instant) -> bool {
    // SAFETY: it takes nothing
    let window = unsafe { GetForegroundWindow() };
    let app = match owner_of(window) {
        // between two windows there's none for a moment
        None => return true,
        Some(Owner::NotYet) => return false,
        Some(Owner::App(path)) => {
            let exe = path.file_name().map(|name| name.to_string_lossy().into_owned());
            App { bundle_id: None, exe, name: name_of(&path) }
        }
    };
    HEAR.with_borrow(|hear| {
        if let Some(hear) = hear {
            hear(app, since);
        }
    });
    true
}

unsafe extern "system" fn on_front(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    LEFT.set(if tell(Instant::now()) { 0 } else { LOOKS });
}

/// Says which app is in front, then each one that comes there, and when. It never ends. What it calls has to be quick, or
/// the next one waits.
pub fn watch_front(hear: impl Fn(App, Instant) + 'static) {
    HEAR.set(Some(Box::new(hear)));
    // SAFETY: the function is there for as long as the program, and is only called on this thread, while it gets messages
    unsafe {
        let front = EVENT_SYSTEM_FOREGROUND;
        _ = SetWinEventHook(front, front, None, Some(on_front), 0, 0, WINEVENT_OUTOFCONTEXT);
        if !tell(Instant::now()) {
            LEFT.set(LOOKS);
        }
        let mut message = MSG::default();
        let mut timer = 0;
        loop {
            if LEFT.get() > 0 && timer == 0 {
                timer = SetTimer(None, 0, LOOK, None);
            }
            if GetMessageW(&mut message, None, 0, 0).0 <= 0 {
                // nobody asks this thread to end, so it only goes on
                std::thread::sleep(std::time::Duration::from_millis(100));
                continue;
            }
            if message.message == WM_TIMER && timer != 0 {
                LEFT.set(if tell(Instant::now()) { 0 } else { LEFT.get().saturating_sub(1) });
                if LEFT.get() == 0 {
                    _ = KillTimer(None, timer);
                    timer = 0;
                }
            }
            DispatchMessageW(&message);
        }
    }
}
