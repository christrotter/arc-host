//! What the app's window needs that Tauri doesn't have.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::{process, thread};

use ::windows::Win32::Foundation::{HWND, RECT};
use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use ::windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_MOVESIZEEND, FindWindowExW, GetWindowPlacement, GetWindowThreadProcessId, SW_HIDE, SetWindowPlacement,
    WINDOWPLACEMENT, WINEVENT_OUTOFCONTEXT,
};
use ::windows::core::HSTRING;

use super::folders;

/// This program's window with this title.
fn window(title: &str) -> Option<HWND> {
    let (title, mut last) = (HSTRING::from(title), None);
    loop {
        let mut owner = 0;
        // SAFETY: the title lives until it returns, and a window that's gone has no owner
        unsafe {
            let next = FindWindowExW(None, last, None, &title).ok().filter(|window| !window.is_invalid())?;
            GetWindowThreadProcessId(next, Some(&mut owner));
            if owner == process::id() {
                return Some(next);
            }
            last = Some(next);
        }
    }
}

thread_local! {
    /// the window whose place is kept, and where
    static KEPT: RefCell<Option<(isize, PathBuf)>> = const { RefCell::new(None) };
}

fn placement(window: HWND) -> Option<WINDOWPLACEMENT> {
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: it says how big it is
    unsafe { GetWindowPlacement(window, &mut place) }.ok().map(|()| place)
}

unsafe extern "system" fn on_moved(_: HWINEVENTHOOK, _: u32, window: HWND, _: i32, _: i32, _: u32, _: u32) {
    KEPT.with_borrow(|kept| {
        let Some((_, file)) = kept.as_ref().filter(|(ours, _)| *ours == window.0 as isize) else { return };
        if let Some(WINDOWPLACEMENT { rcNormalPosition: RECT { left, top, right, bottom }, .. }) = placement(window) {
            // it's only where the window was, so it doesn't matter if it fails
            _ = file.parent().map(fs::create_dir_all);
            _ = fs::write(file, format!("{left} {top} {right} {bottom}\n"));
        }
    });
}

fn read_place(text: &str) -> Option<RECT> {
    let all: Vec<i32> = text.split_whitespace().map(|number| number.parse().ok()).collect::<Option<_>>()?;
    let [left, top, right, bottom] = all.try_into().ok()?;
    (right > left && bottom > top).then_some(RECT { left, top, right, bottom })
}

/// Keeps where the window with this title is and how big, and puts it there now if it has been moved before. It has to be
/// called on the main thread, before the window is shown.
pub fn keep_frame(title: &str) {
    let Some(window) = window(title) else { return };
    let file = folders().data.join("window.txt");
    let place = fs::read_to_string(&file).ok().and_then(|text| read_place(&text));
    if let (Some(place), Some(now)) = (place, placement(window)) {
        let to = WINDOWPLACEMENT { rcNormalPosition: place, showCmd: SW_HIDE.0 as u32, ..now };
        // SAFETY: it's what was read from it, with another place. Windows moves it to a screen that's there
        _ = unsafe { SetWindowPlacement(window, &to) };
    }
    KEPT.set(Some((window.0 as isize, file)));
    // SAFETY: the function is there for as long as the program, and is only called on this thread, which gets messages
    unsafe {
        let moved = EVENT_SYSTEM_MOVESIZEEND;
        _ = SetWinEventHook(moved, moved, None, Some(on_moved), process::id(), 0, WINEVENT_OUTOFCONTEXT);
    }
}

/// Lets the user pick a folder in front of the window with this title, and tells `done` which one, or `None` if they
/// don't. `what` says what it's for. It doesn't wait.
pub fn pick_folder(title: &str, what: &str, done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    pick(title, what, FOS_PICKFOLDERS, done);
}

/// The same for a file.
pub fn pick_file(title: &str, what: &str, done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    pick(title, what, FILEOPENDIALOGOPTIONS(0), done);
}

fn pick(title: &str, what: &str, how: FILEOPENDIALOGOPTIONS, done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    let (over, what) = (window(title).map(|window| window.0 as isize), HSTRING::from(what));
    // it only returns once the user has picked, so it has a thread of its own
    thread::spawn(move || {
        // SAFETY: each thing is used on this thread only, and all of them are given back before it's done with COM
        let picked = unsafe {
            _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let picked = ask(over.map(|window| HWND(window as *mut _)), &what, how);
            CoUninitialize();
            picked
        };
        done(picked.ok());
    });
}

/// # Safety
/// COM has to be there on this thread.
unsafe fn ask(over: Option<HWND>, what: &HSTRING, how: FILEOPENDIALOGOPTIONS) -> ::windows::core::Result<PathBuf> {
    // SAFETY: the caller sees to COM, and the text that it gives is given back
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | how | FOS_FORCEFILESYSTEM)?;
        dialog.SetTitle(what)?;
        dialog.Show(over)?;
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(text?.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read() {
        assert_eq!(read_place("-10 20 1000 800\n"), Some(RECT { left: -10, top: 20, right: 1000, bottom: 800 }));
        for none in ["", "1 2 3", "1 2 3 x", "10 10 5 20", "1 2 3 4 5"] {
            assert_eq!(read_place(none), None, "{none}");
        }
    }
}
