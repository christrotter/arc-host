//! What the app's window needs that Tauri doesn't have.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::path::PathBuf;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSWindow};
use objc2_foundation::NSString;

fn window(main: MainThreadMarker, title: &NSString) -> Option<Retained<NSWindow>> {
    NSApplication::sharedApplication(main).windows().iter().find(|window| *window.title() == *title)
}

/// Has macOS keep where the window with this title is and how big, and puts it there now if it has been open before. It
/// has to be called on the main thread.
pub fn keep_frame(title: &str) {
    let Some(main) = MainThreadMarker::new() else { return };
    let name = NSString::from_str(title);
    if let Some(window) = window(main, &name) {
        window.setFrameUsingName(&name);
        window.setFrameAutosaveName(&name);
    }
}

/// Lets the user pick a folder in front of the window with this title, and tells `done` which one, or `None` if they
/// don't. `what` says what it's for. It has to be called on the main thread, and doesn't wait there.
pub fn pick_folder(title: &str, what: &str, done: impl FnOnce(Option<PathBuf>) + 'static) {
    pick(title, what, false, done);
}

/// The same for a file.
pub fn pick_file(title: &str, what: &str, done: impl FnOnce(Option<PathBuf>) + 'static) {
    pick(title, what, true, done);
}

fn pick(title: &str, what: &str, is_file: bool, done: impl FnOnce(Option<PathBuf>) + 'static) {
    let main = MainThreadMarker::new();
    let Some((main, window)) = main.and_then(|main| Some((main, window(main, &NSString::from_str(title))?))) else {
        return done(None);
    };
    let panel = NSOpenPanel::openPanel(main);
    panel.setCanChooseFiles(is_file);
    panel.setCanChooseDirectories(!is_file);
    panel.setCanCreateDirectories(!is_file);
    panel.setMessage(Some(&NSString::from_str(what)));
    let (done, picked) = (Cell::new(Some(done)), panel.clone());
    let answered = RcBlock::new(move |answer: NSModalResponse| {
        let Some(done) = done.take() else { return };
        let path = picked.URLs().firstObject().and_then(|url| url.path());
        done(path.filter(|_| answer == NSModalResponseOK).map(|path| path.to_string().into()));
    });
    panel.beginSheetModalForWindow_completionHandler(&window, &answered);
}
