//! How loud the computer is. CoreAudio says when that changes, and it needs no permission.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use wire::signals::Volume;

type Object = u32;

#[repr(C)]
#[derive(Clone, Copy)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}

type Listener = unsafe extern "C" fn(Object, u32, *const Address, *mut c_void) -> i32;

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(
        object: Object,
        address: *const Address,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: *mut u32,
        data: *mut c_void,
    ) -> i32;
    fn AudioObjectAddPropertyListener(
        object: Object,
        address: *const Address,
        listener: Listener,
        data: *mut c_void,
    ) -> i32;
    fn AudioObjectRemovePropertyListener(
        object: Object,
        address: *const Address,
        listener: Listener,
        data: *mut c_void,
    ) -> i32;
}

// the volume that the menu bar shows is one of AudioToolbox's properties
#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {}

const fn address(selector: &[u8; 4], scope: &[u8; 4]) -> Address {
    Address { selector: u32::from_be_bytes(*selector), scope: u32::from_be_bytes(*scope), element: 0 }
}

const SYSTEM: Object = 1;
const OUTPUT: Address = address(b"dOut", b"glob");
const LEVEL: Address = address(b"vmvc", b"outp");
const MUTE: Address = address(b"mute", b"outp");

/// It's read this often even if macOS says nothing, as some outputs don't say it.
const AT_LEAST: Duration = Duration::from_secs(2);

/// Something changed.
static CHANGED: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();

unsafe extern "C" fn changed(_: Object, _: u32, _: *const Address, _: *mut c_void) -> i32 {
    *CHANGED.lock().unwrap_or_else(PoisonError::into_inner) = true;
    WAKE.notify_one();
    0
}

/// A property of four bytes, which all of these are.
fn read(object: Object, address: &Address) -> Option<[u8; 4]> {
    let mut data = [0; 4];
    let mut size = 4;
    // SAFETY: it writes `size` bytes at most, and there are that many
    let status =
        unsafe { AudioObjectGetPropertyData(object, address, 0, ptr::null(), &raw mut size, data.as_mut_ptr().cast()) };
    (status == 0 && size == 4).then_some(data)
}

fn listen(object: Object, address: &Address, is_on: bool) {
    // what fails isn't there, or is gone. It's read every now and then anyway
    // SAFETY: `changed` is there for as long as the program is, and uses none of what it's given
    unsafe {
        match is_on {
            true => AudioObjectAddPropertyListener(object, address, changed, ptr::null_mut()),
            false => AudioObjectRemovePropertyListener(object, address, changed, ptr::null_mut()),
        }
    };
}

fn volume_of(output: Object) -> Option<Volume> {
    let level = f32::from_ne_bytes(read(output, &LEVEL)?);
    let is_muted = read(output, &MUTE).is_some_and(|muted| u32::from_ne_bytes(muted) != 0);
    Some(Volume { level: (level.clamp(0.0, 1.0) * 255.0).round() as u8, is_muted })
}

/// Says how loud the computer is, then again whenever that changes, and never ends. `None` if what it plays on has no
/// volume of its own, as some screens don't.
pub fn watch_volume(hear: impl Fn(Option<Volume>)) {
    listen(SYSTEM, &OUTPUT, true);
    let (mut output, mut said) = (None, None);
    loop {
        let now = read(SYSTEM, &OUTPUT).map(u32::from_ne_bytes).filter(|output| *output != 0);
        if now != output {
            for (object, is_on) in [(output, false), (now, true)] {
                if let Some(object) = object {
                    [LEVEL, MUTE].iter().for_each(|address| listen(object, address, is_on));
                }
            }
            output = now;
        }
        let volume = output.and_then(volume_of);
        if said != Some(volume) {
            hear(volume);
            said = Some(volume);
        }
        let changed = CHANGED.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut changed, _) =
            WAKE.wait_timeout_while(changed, AT_LEAST, |changed| !*changed).unwrap_or_else(PoisonError::into_inner);
        *changed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It only reads. Not every computer has an output with a volume, such as GitHub's.
    #[test]
    fn it_is_what_macos_says() {
        let output = read(SYSTEM, &OUTPUT).map(u32::from_ne_bytes).filter(|output| *output != 0);
        let ours = output.and_then(volume_of);
        let script = "set v to get volume settings\n(output volume of v as text) & \" \" & (output muted of v as text)";
        let said = std::process::Command::new("/usr/bin/osascript").args(["-e", script]).output().unwrap();
        let said = String::from_utf8_lossy(&said.stdout).trim().to_string();
        println!("{ours:?}, and macOS says {said}");
        let (level, is_muted) = said.split_once(' ').unwrap_or_default();
        if let (Some(ours), Ok(level)) = (ours, level.parse::<f32>()) {
            assert!((f32::from(ours.level) / 2.55 - level).abs() <= 1.0, "{ours:?}, not {said}");
            assert_eq!(ours.is_muted, is_muted == "true");
        }
    }
}
