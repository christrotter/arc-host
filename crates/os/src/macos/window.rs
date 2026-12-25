//! What the app's window needs that Tauri doesn't have.
#![allow(unsafe_code)]

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::NSString;

/// Has macOS keep where the window with this title is and how big, and puts it there now if it has been open before. It
/// has to be called on the main thread.
pub fn keep_frame(title: &str) {
    let Some(main) = MainThreadMarker::new() else { return };
    let name = NSString::from_str(title);
    if let Some(window) = NSApplication::sharedApplication(main).windows().iter().find(|window| window.title() == name)
    {
        window.setFrameUsingName(&name);
        window.setFrameAutosaveName(&name);
    }
}
