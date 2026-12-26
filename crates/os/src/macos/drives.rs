//! The bootloaders' drives, and which USB device each is on. Reading a file on a removable drive needs a permission, which
//! macOS asks for the first time. So only small ones are looked at, and not everyone's USB stick.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::fs::{self, File};
use std::io::{self, Write};
use std::mem::MaybeUninit;
use std::path::PathBuf;
use std::ptr::null;

use engine::drives::{Drive, Drives, Found};
use objc2::rc::Retained;
use objc2_foundation::{NSNumber, NSObject, NSString};
use wire::ident::Product;

/// tinyuf2's has a few MB, and the RP2040's 128 MB.
const BIGGEST: u64 = 256 << 20;
const FILE_SYSTEM: &CStr = c"msdos";
/// Every UF2 bootloader has it.
const INFO: &str = "INFO_UF2.TXT";
const PIECE: usize = 64 << 10;
/// What the RP2040's bootloader is on USB. It's in the chip, so it's the same on every one.
const RP2040: [(&str, u32); 2] = [("idVendor", 0x2e8a), ("idProduct", 3)];

type Entry = u32;

const PARENTS: u32 = 1 | 2;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOBSDNameMatching(port: u32, options: u32, name: *const c_char) -> *mut c_void;
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(port: u32, matching: *mut c_void) -> Entry;
    fn IOServiceGetMatchingServices(port: u32, matching: *mut c_void, all: *mut u32) -> i32;
    fn IOIteratorNext(all: u32) -> Entry;
    fn IOObjectRelease(object: u32) -> i32;
    fn IORegistryEntrySearchCFProperty(
        entry: Entry,
        plane: *const c_char,
        key: *const NSString,
        allocator: *const c_void,
        options: u32,
    ) -> *mut NSObject;
}

/// Something in the OS's list of devices.
struct Device(Entry);

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: it's ours, and nobody has it after this
        unsafe { IOObjectRelease(self.0) };
    }
}

impl Device {
    /// The one behind a disk, such as `disk5`.
    fn of_disk(name: &CStr) -> Option<Device> {
        // SAFETY: the name lives until it returns, and the second call takes what the first one made
        let entry = unsafe { IOServiceGetMatchingService(0, IOBSDNameMatching(0, 0, name.as_ptr())) };
        (entry != 0).then_some(Device(entry))
    }

    fn all_on_usb() -> Vec<Device> {
        let mut all = 0;
        // SAFETY: as above, and the list is ours to go through and to release
        unsafe {
            if IOServiceGetMatchingServices(0, IOServiceMatching(c"IOUSBHostDevice".as_ptr()), &mut all) != 0 {
                return vec![];
            }
            let devices = std::iter::from_fn(|| Some(IOIteratorNext(all)).filter(|entry| *entry != 0)).map(Device);
            let devices = devices.collect();
            IOObjectRelease(all);
            devices
        }
    }

    /// What it says of itself, or what it's on does.
    fn property(&self, key: &str) -> Option<Retained<NSObject>> {
        let key = NSString::from_str(key);
        // SAFETY: a CFString is an NSString, and what comes back is a new reference to an object, or null
        unsafe {
            let plane = c"IOService".as_ptr();
            Retained::from_raw(IORegistryEntrySearchCFProperty(self.0, plane, &*key, null(), PARENTS))
        }
    }

    fn serial(&self) -> Option<String> {
        let text = self.property("USB Serial Number")?.downcast::<NSString>().ok()?.to_string();
        (!text.is_empty()).then(|| text.to_uppercase())
    }

    fn port(&self) -> Option<u32> {
        self.number("locationID")
    }

    fn number(&self, key: &str) -> Option<u32> {
        Some(self.property(key)?.downcast::<NSNumber>().ok()?.unsignedIntValue())
    }
}

/// A small drive that's there: where, and which disk it is.
fn small_drives() -> Vec<(PathBuf, CString)> {
    let Ok(all) = fs::read_dir("/Volumes") else { return vec![] };
    let small = all.filter_map(|entry| {
        let path = entry.ok()?.path();
        let name = CString::new(path.to_str()?).ok()?;
        let mut about = MaybeUninit::<libc::statfs>::zeroed();
        // SAFETY: the name lives until it returns, and a zeroed one is valid
        let about = unsafe { (libc::statfs(name.as_ptr(), about.as_mut_ptr()) == 0).then(|| about.assume_init())? };
        let size = about.f_blocks * u64::from(about.f_bsize);
        // SAFETY: both are texts in a buffer with a zero after them
        let [kind, from, on] = unsafe {
            [about.f_fstypename.as_ptr(), about.f_mntfromname.as_ptr(), about.f_mntonname.as_ptr()]
                .map(|text| CStr::from_ptr(text).to_owned())
        };
        // a folder in there that isn't a drive says what the computer's own disk is
        let is_it = size <= BIGGEST && *kind == *FILE_SYSTEM && *on == *name;
        let disk = from.to_str().ok()?.strip_prefix("/dev/")?;
        is_it.then_some((path, CString::new(disk).ok()?))
    });
    small.collect()
}

/// What the bootloader says of itself in a file on its drive.
fn product(info: &str) -> Product {
    if info.contains("RPI-RP2") { Product::Pedals } else { Product::Keyboard }
}

#[derive(Default)]
pub struct Bootloaders;

impl Drives for Bootloaders {
    fn drives(&self) -> Found {
        let mut found = Found::default();
        for (path, disk) in small_drives() {
            match fs::read(path.join(INFO)) {
                Ok(info) => {
                    let device = Device::of_disk(&disk);
                    found.drives.push(Drive {
                        product: product(&String::from_utf8_lossy(&info)),
                        serial: device.as_ref().and_then(Device::serial),
                        port: device.as_ref().and_then(Device::port),
                        path,
                    });
                }
                Err(why) => found.is_denied |= why.kind() == io::ErrorKind::PermissionDenied,
            }
        }
        found
    }

    fn put(&self, drive: &Drive, file: &[u8]) -> Result<(), (usize, String)> {
        let mut done = 0;
        let mut put = || -> io::Result<()> {
            let mut out = File::create(drive.path.join("NEW.UF2"))?;
            for piece in file.chunks(PIECE) {
                out.write_all(piece)?;
                done += piece.len();
            }
            out.sync_all()
        };
        put().map_err(|why| (done, why.to_string()))
    }

    fn has_pedal(&self) -> bool {
        Device::all_on_usb().iter().any(|device| RP2040.map(|(key, id)| device.number(key) == Some(id)) == [true; 2])
    }

    fn port_of(&self, serial: &str) -> Option<u32> {
        let all = Device::all_on_usb();
        all.iter().find(|device| device.serial().is_some_and(|other| other.eq_ignore_ascii_case(serial)))?.port()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None of these write anything.
    #[test]
    fn it_can_look() {
        for Drive { path, .. } in Bootloaders.drives().drives {
            assert!(path.starts_with("/Volumes"));
        }
        if Bootloaders.drives().drives.iter().any(|drive| drive.product == Product::Pedals) {
            assert!(Bootloaders.has_pedal());
        }
        assert_eq!(Bootloaders.port_of("nothing has this serial"), None);
        for device in Device::all_on_usb() {
            assert!(device.port().is_some(), "each is somewhere");
        }
        assert!(Device::of_disk(c"disk0").is_some_and(|disk| disk.port().is_none()), "the computer's own isn't on USB");
        assert!(Device::of_disk(c"no-such-disk").is_none());
    }

    #[test]
    fn which_board_it_is() {
        assert_eq!(product("UF2 Bootloader v3.0\r\nModel: Raspberry Pi RP2\r\nBoard-ID: RPI-RP2\r\n"), Product::Pedals);
        assert_eq!(product("TinyUF2 Bootloader 0.8.0\r\nBoard-ID: STM32F407-ArcBoard\r\n"), Product::Keyboard);
    }
}
