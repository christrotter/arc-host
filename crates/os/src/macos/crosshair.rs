//! Lets the user click on an app's window to pick that app. It covers every screen, so the click goes nowhere else.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSCursor, NSEvent, NSFont, NSScreen, NSScreenSaverWindowLevel, NSTextField, NSView,
    NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::apps::app_at;
use crate::Known;

/// The Esc key's number.
const ESCAPE: u16 = 53;

type Done = Box<dyn FnOnce(Option<Known>)>;

/// A pick that's under way.
struct Pick {
    covers: RefCell<Vec<Retained<Cover>>>,
    done: RefCell<Option<Done>>,
}

define_class!(
    // SAFETY: a window can be subclassed, and this one has nothing of its own
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "ArcHostCover"]
    struct Cover;

    impl Cover {
        /// One without a title bar doesn't hear keys otherwise.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
    }
);

define_class!(
    // SAFETY: a view can be subclassed, and what this one keeps is only used on the main thread
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ArcHostCoverView"]
    #[ivars = Rc<Pick>]
    struct CoverView;

    impl CoverView {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_keys(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_click(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursors(&self) {
            self.addCursorRect_cursor(self.bounds(), &NSCursor::crosshairCursor());
        }

        #[unsafe(method(mouseDown:))]
        fn pressed(&self, _: &NSEvent) {
            let NSPoint { x, y } = NSEvent::mouseLocation();
            // here y goes up from the bottom of the first screen
            let first = NSScreen::screens(self.mtm()).firstObject();
            let height = first.map_or(0.0, |screen| screen.frame().size.height);
            self.ivars().end(app_at(x, height - y));
        }

        #[unsafe(method(keyDown:))]
        fn typed(&self, event: &NSEvent) {
            if event.keyCode() == ESCAPE {
                self.ivars().end(None);
            }
        }
    }
);

impl Pick {
    fn end(&self, picked: Option<Known>) {
        for cover in self.covers.take() {
            cover.orderOut(None);
            // macOS is still in the middle of an event for it
            _ = Retained::autorelease_ptr(cover);
        }
        if let Some(done) = self.done.take() {
            done(picked);
        }
    }
}

fn cover(screen: &NSScreen, pick: &Rc<Pick>, hint: &str, main: MainThreadMarker) -> Retained<Cover> {
    let frame = screen.frame();
    // SAFETY: as the method is declared
    let window: Retained<Cover> = unsafe {
        msg_send![
            Cover::alloc(main),
            initWithContentRect: frame,
            styleMask: NSWindowStyleMask::Borderless,
            backing: NSBackingStoreType::Buffered,
            defer: false,
        ]
    };
    // SAFETY: it's kept for as long as it's used, so nothing else may release it
    unsafe { window.setReleasedWhenClosed(false) };
    window.setLevel(NSScreenSaverWindowLevel);
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::blackColor().colorWithAlphaComponent(0.08)));
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    let view = CoverView::alloc(main).set_ivars(pick.clone());
    // SAFETY: as the method is declared
    let view: Retained<CoverView> =
        unsafe { msg_send![super(view), initWithFrame: NSRect::new(NSPoint::ZERO, frame.size)] };

    let label = NSTextField::labelWithString(&NSString::from_str(&format!("  {hint}  ")), main);
    label.setFont(Some(&NSFont::systemFontOfSize(15.0)));
    label.setTextColor(Some(&NSColor::whiteColor()));
    label.setDrawsBackground(true);
    label.setBackgroundColor(Some(&NSColor::blackColor().colorWithAlphaComponent(0.75)));
    label.sizeToFit();
    let size = label.frame().size;
    let at = NSPoint::new((frame.size.width - size.width) / 2.0, frame.size.height * 0.8);
    label.setFrame(NSRect::new(at, NSSize::new(size.width, size.height)));
    view.addSubview(&label);

    window.setContentView(Some(&view));
    window.setFrame_display(frame, true);
    window.orderFrontRegardless();
    window.makeFirstResponder(Some(&view));
    window
}

/// Shows a crosshair until the user clicks on a window or presses Esc, then tells which app's window it was. Where there's
/// none, or with Esc, it's `None`. It has to be called on the main thread while this program is in front, and returns at
/// once.
pub fn pick_app(hint: &str, done: impl FnOnce(Option<Known>) + 'static) {
    let Some(main) = MainThreadMarker::new() else { return done(None) };
    let pick = Rc::new(Pick { covers: RefCell::default(), done: RefCell::new(Some(Box::new(done))) });
    let covers: Vec<_> = NSScreen::screens(main).iter().map(|screen| cover(&screen, &pick, hint, main)).collect();
    if let Some(first) = covers.first() {
        // or Esc wouldn't come here
        first.makeKeyWindow();
    }
    *pick.covers.borrow_mut() = covers;
}
