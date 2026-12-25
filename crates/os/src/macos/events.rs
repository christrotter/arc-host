//! The site in Chrome, by an Apple Event that this program sends itself, and the permissions for that and for controlling
//! other apps. Chrome answers in about 40 ms.
#![allow(unsafe_code)]

use std::ffi::c_void;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{Encoding, RefEncode, class, msg_send};
use objc2_foundation::{
    NSAppleEventDescriptor as Descriptor, NSAppleEventSendOptions, NSDictionary, NSNumber, NSString,
};

use super::apps::open;
use crate::{Allowed, May, site_of};

/// The browser whose site is read.
pub const BROWSER: &str = "com.google.Chrome";

/// Longer than that and the keyboard shows the browser's own layer.
const WAIT: f64 = 0.5;

type Ref = *const c_void;

/// What a descriptor keeps for the C functions.
#[repr(C)]
struct AeDesc {
    kind: u32,
    data: *mut *mut c_void,
}

// SAFETY: it's laid out as AEDesc is, and this is how the Objective-C runtime writes that
unsafe impl RefEncode for AeDesc {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct(
        "AEDesc",
        &[Encoding::UInt, Encoding::Pointer(&Encoding::Pointer(&Encoding::Struct("OpaqueAEDataStorageType", &[])))],
    ));
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: Ref;
    fn AXIsProcessTrustedWithOptions(options: Ref) -> u8;
    fn AEDeterminePermissionToAutomateTarget(target: *const AeDesc, class: u32, id: u32, ask: u8) -> i32;
}

const fn code(name: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*name)
}

fn browser() -> Retained<Descriptor> {
    Descriptor::descriptorWithBundleIdentifier(&NSString::from_str(BROWSER))
}

/// Whether this may read the browser's site. With `ask`, macOS asks the user if it never has, and this waits for the
/// answer, so it goes on a thread of its own.
pub fn allow_site(ask: bool) -> Allowed {
    let any = code(b"****");
    let answer = autoreleasepool(|_| {
        let target = browser();
        // SAFETY: the descriptor lives until the end of this, and its AEDesc with it
        unsafe {
            let target: *const AeDesc = msg_send![&*target, aeDesc];
            AEDeterminePermissionToAutomateTarget(target, any, any, ask.into())
        }
    });
    match answer {
        0 => Allowed::Yes,
        -1744 => Allowed::NotAsked,
        -600 => Allowed::NotRunning,
        _ => Allowed::No,
    }
}

/// Whether this and the programs that it starts may control other apps, which macOS calls Accessibility. With `ask`,
/// macOS shows the user where to allow it.
pub fn allow_control(ask: bool) -> Allowed {
    let is_allowed = autoreleasepool(|_| {
        // SAFETY: the key is a constant of the framework's, a string, and the options live until the end of this
        unsafe {
            let key = &*kAXTrustedCheckOptionPrompt.cast::<NSString>();
            let options = NSDictionary::from_slices(&[key], &[&*NSNumber::new_bool(ask)]);
            AXIsProcessTrustedWithOptions(Retained::as_ptr(&options).cast()) != 0
        }
    });
    if is_allowed { Allowed::Yes } else { Allowed::No }
}

/// Shows the user where in macOS's settings they allow it, or take that back.
pub fn show_privacy(what: May) -> Result<(), String> {
    let list = match what {
        May::ReadSite => "Automation",
        May::Control => "Accessibility",
    };
    open(&[&format!("x-apple.systempreferences:com.apple.preference.security?Privacy_{list}")])
}

/// "This `want` of that `from`", as an Apple Event says it.
fn specifier(want: &[u8; 4], form: &[u8; 4], which: &Descriptor, from: &Descriptor) -> Retained<Descriptor> {
    let record = Descriptor::recordDescriptor();
    let parts = [
        (b"want", &*Descriptor::descriptorWithTypeCode(code(want))),
        (b"form", &*Descriptor::descriptorWithEnumCode(code(form))),
        (b"seld", which),
        (b"from", from),
    ];
    for (keyword, part) in parts {
        // SAFETY: as the method is declared
        let () = unsafe { msg_send![&*record, setDescriptor: part, forKeyword: code(keyword)] };
    }
    // SAFETY: as the method is declared
    let object: Option<Retained<Descriptor>> = unsafe { msg_send![&*record, coerceToDescriptorType: code(b"obj ")] };
    object.expect("a record with these four is an object specifier")
}

fn property(name: &[u8; 4], of: &Descriptor) -> Retained<Descriptor> {
    specifier(b"prop", b"prop", &Descriptor::descriptorWithTypeCode(code(name)), of)
}

/// The address of the tab in front, in the browser's window in front.
fn address() -> Option<String> {
    let window = specifier(b"cwin", b"indx", &Descriptor::descriptorWithInt32(1), &Descriptor::nullDescriptor());
    let address = property(b"URL ", &property(b"acTa", &window));
    // SAFETY: as the methods are declared
    let event: Retained<Descriptor> = unsafe {
        let event: Retained<Descriptor> = msg_send![
            class!(NSAppleEventDescriptor),
            appleEventWithEventClass: code(b"core"),
            eventID: code(b"getd"),
            targetDescriptor: &*browser(),
            returnID: -1i16,
            transactionID: 0i32,
        ];
        let () = msg_send![&*event, setParamDescriptor: &*address, forKeyword: code(b"----")];
        event
    };
    let options = NSAppleEventSendOptions::WaitForReply | NSAppleEventSendOptions::NeverInteract;
    let reply = event.sendEventWithOptions_timeout_error(options, WAIT).ok()?;
    // SAFETY: as the method is declared
    let answer: Option<Retained<AnyObject>> = unsafe { msg_send![&*reply, paramDescriptorForKeyword: code(b"----")] };
    answer?.downcast::<Descriptor>().ok()?.stringValue().map(|text| text.to_string())
}

/// The site in the browser. `None` if there's no window, it's a page without one, or this may not read it. It never
/// starts the browser as long as that's running when it's called.
pub fn site() -> Option<String> {
    autoreleasepool(|_| address()).and_then(|address| site_of(&address))
}
