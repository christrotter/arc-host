//! Lets the user click on an app's window to pick that app. The click goes nowhere else.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::thread;

use ::windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, KBDLLHOOKSTRUCT,
    MSG, MSLLHOOKSTRUCT, PostQuitMessage, SM_CXSCREEN, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINDOW_STYLE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WS_BORDER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};
use ::windows::core::{HSTRING, w};

use super::apps::app_at;
use crate::Known;

/// The hint's size. Its text is in the middle.
const HINT: (i32, i32) = (360, 28);
/// `SS_CENTER | SS_CENTERIMAGE`
const CENTRED: u32 = 0x1 | 0x200;

thread_local! {
    static AT: Cell<Option<POINT>> = const { Cell::new(None) };
}

unsafe extern "system" fn on_mouse(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let what = what.0 as u32;
    if code >= 0 && [WM_LBUTTONDOWN, WM_LBUTTONUP].contains(&what) {
        // SAFETY: that's what Windows gives with these
        let point = unsafe { (*(about.0 as *const MSLLHOOKSTRUCT)).pt };
        if what == WM_LBUTTONDOWN {
            AT.set(Some(point));
        } else if AT.get().is_some() {
            // only now, or the app would get the button's way up
            // SAFETY: it takes only a number
            unsafe { PostQuitMessage(0) };
        }
        return LRESULT(1);
    }
    // SAFETY: it passes on what it was given
    unsafe { CallNextHookEx(None, code, WPARAM(what as usize), about) }
}

unsafe extern "system" fn on_key(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    // SAFETY: that's what Windows gives with a key, and the rest is passed on as it was given
    unsafe {
        if code >= 0
            && what.0 as u32 == WM_KEYDOWN
            && (*(about.0 as *const KBDLLHOOKSTRUCT)).vkCode == u32::from(VK_ESCAPE.0)
        {
            AT.set(None);
            PostQuitMessage(0);
            return LRESULT(1);
        }
        CallNextHookEx(None, code, what, about)
    }
}

/// Tells `done` the app whose window the user clicks on next, or `None` if they press Esc. It doesn't wait.
pub fn pick_app(hint: &str, done: impl FnOnce(Option<Known>) + Send + 'static) {
    let hint = HSTRING::from(hint);
    thread::spawn(move || done(wait(&hint).and_then(|at| app_at(at.x.into(), at.y.into()))));
}

fn wait(hint: &HSTRING) -> Option<POINT> {
    // SAFETY: the hooks only call the two functions above, on this thread while it gets messages, and end with it
    unsafe {
        let this = GetModuleHandleW(None).ok()?;
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(this.into()), 0).ok()?;
        let key = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), Some(this.into()), 0);
        // clicks go through it, and it never has the keys
        let look = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let style = WS_POPUP | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(CENTRED);
        let left = (GetSystemMetrics(SM_CXSCREEN) - HINT.0) / 2;
        let shown = CreateWindowExW(look, w!("STATIC"), hint, style, left, 24, HINT.0, HINT.1, None, None, None, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
        _ = UnhookWindowsHookEx(mouse);
        _ = key.map(|key| UnhookWindowsHookEx(key));
        _ = shown.map(|shown| DestroyWindow(shown));
    }
    AT.take()
}
