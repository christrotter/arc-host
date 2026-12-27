//! Which app is in front. macOS says so on the main thread, and it needs no permission.
#![allow(unsafe_code)]

use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Instant;

use block2::RcBlock;
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::NSNotification;

use crate::App;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRunLoopRun();
}

fn app(app: &NSRunningApplication) -> App {
    let text = |text: Option<objc2::rc::Retained<objc2_foundation::NSString>>| text.map(|text| text.to_string());
    App { bundle_id: text(app.bundleIdentifier()), exe: None, name: text(app.localizedName()) }
}

/// Says which app is in front, then each one that comes there, and when. It has to run on the main thread and never ends.
/// What it calls has to be quick, or the next one waits.
pub fn watch_front(hear: impl Fn(App, Instant) + 'static) {
    let hear = Rc::new(hear);
    let first = hear.clone();
    let hear = RcBlock::new(move |note: NonNull<NSNotification>| {
        let now = Instant::now();
        // SAFETY: macOS gives a notification that lives as long as this call
        let info = unsafe { note.as_ref() }.userInfo();
        // SAFETY: it's a constant of AppKit's
        let key = unsafe { NSWorkspaceApplicationKey };
        let front = info.and_then(|info| info.objectForKey(key));
        if let Some(front) = front.and_then(|front| front.downcast::<NSRunningApplication>().ok()) {
            hear(app(&front), now);
        }
    });
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: the block is only called on this thread, as the run loop is this one's
    let _watcher = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWorkspaceDidActivateApplicationNotification),
            None,
            None,
            &hear,
        )
    };
    // only now, so none is missed in between
    if let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() {
        first(app(&front), Instant::now());
    }
    // SAFETY: it's the main thread's own run loop
    unsafe { CFRunLoopRun() };
}
