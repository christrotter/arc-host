//! The bootloaders' drives, and which USB device each is on. Only small removable ones are looked at, and not everyone's
//! USB stick.
#![allow(unsafe_code)]

use std::fs;
use std::io;
use std::path::PathBuf;

use ::windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT,
    CM_Get_DevNode_PropertyW, CM_Get_Device_ID_List_SizeW, CM_Get_Device_ID_ListW, CM_Get_Device_IDW,
    CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_PropertyW,
    CM_Get_Parent, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS,
};
use ::windows::Win32::Devices::Properties::{DEVPKEY_Device_InstanceId, DEVPKEY_Device_LocationPaths, DEVPROPTYPE};
use ::windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW, GetDriveTypeW,
    GetLogicalDrives, GetVolumeInformationW, OPEN_EXISTING,
};
use ::windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode};
use ::windows::Win32::System::IO::DeviceIoControl;
use ::windows::Win32::System::Ioctl::{GUID_DEVINTERFACE_DISK, IOCTL_STORAGE_GET_DEVICE_NUMBER, STORAGE_DEVICE_NUMBER};
use ::windows::core::{HSTRING, w};
use engine::drives::{Drive, Drives, Found};

use super::process::Handle;
use super::text_of;
use crate::uf2::{BIGGEST, INFO, product, put};

/// What `GetDriveTypeW` says of a USB stick.
const REMOVABLE: u32 = 2;
/// What the RP2040's bootloader is on USB. It's in the chip, so it's the same on every one.
const RP2040: &str = "USB\\VID_2E8A&PID_0003\\";
/// Far more than a device's name has.
const NAME: usize = 512;

/// Something in the OS's list of devices.
#[derive(Clone, Copy)]
struct Device(u32);

/// Several texts, each with a zero after it.
fn texts_of(wide: &[u16]) -> Vec<String> {
    wide.split(|unit| *unit == 0).filter(|text| !text.is_empty()).map(String::from_utf16_lossy).collect()
}

/// The names of all USB devices that are there, such as `USB\VID_FEED&PID_0001\serial`.
fn on_usb() -> Vec<String> {
    let how = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut size = 0;
    // SAFETY: the list is as big as it has just been said to be. If one more came since, this fails and the next look has it
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut size, w!("USB"), how) != CR_SUCCESS {
            return vec![];
        }
        let mut list = vec![0u16; size as usize];
        if CM_Get_Device_ID_ListW(w!("USB"), &mut list, how) != CR_SUCCESS {
            return vec![];
        }
        texts_of(&list)
    }
}

/// The serial in a device's name. Windows makes one up for a device that has none, with an `&` in it, and a part of a
/// device has only a number like that.
fn serial_in(name: &str) -> Option<String> {
    let mut parts = name.split('\\');
    let is_usb = parts.next()?.eq_ignore_ascii_case("USB");
    let is_whole = !parts.next()?.to_uppercase().contains("&MI_");
    let serial = parts.next()?;
    (is_usb && is_whole && !serial.is_empty() && !serial.contains('&')).then(|| serial.to_uppercase())
}

impl Device {
    fn named(name: &str) -> Option<Device> {
        let mut device = 0;
        // SAFETY: the name lives until it returns
        let done = unsafe { CM_Locate_DevNodeW(&mut device, &HSTRING::from(name), CM_LOCATE_DEVNODE_NORMAL) };
        (done == CR_SUCCESS).then_some(Device(device))
    }

    fn name(self) -> Option<String> {
        let mut name = [0u16; NAME];
        // SAFETY: it's given the buffer with its size
        (unsafe { CM_Get_Device_IDW(self.0, &mut name, 0) } == CR_SUCCESS).then(|| text_of(&name))
    }

    /// The whole USB device that this one is, or that it's a part of.
    fn on_usb(self) -> Option<(Device, String)> {
        let mut device = self;
        loop {
            let name = device.name()?;
            let upper = name.to_uppercase();
            if upper.starts_with("USB\\") && !upper.contains("&MI_") {
                return Some((device, name));
            }
            let mut parent = 0;
            // SAFETY: it only takes the numbers
            if unsafe { CM_Get_Parent(&mut parent, device.0, 0) } != CR_SUCCESS {
                return None;
            }
            device = Device(parent);
        }
    }

    /// A number for the port that it's on. Windows has a text for it, with every hub on the way.
    fn port(self) -> Option<u32> {
        let mut paths = [0u16; NAME];
        let (mut size, mut kind) = (size_of_val(&paths) as u32, DEVPROPTYPE::default());
        // SAFETY: the buffer and its size belong together
        let done = unsafe {
            let into = Some(paths.as_mut_ptr().cast());
            CM_Get_DevNode_PropertyW(self.0, &DEVPKEY_Device_LocationPaths, &mut kind, into, &mut size, 0)
        };
        let path = texts_of(&paths).into_iter().next().filter(|_| done == CR_SUCCESS)?;
        // FNV-1a: the same in every run, and two ports of a computer that come out the same are very unlikely
        Some(path.bytes().fold(0x811c_9dc5, |sum: u32, byte| (sum ^ u32::from(byte)).wrapping_mul(0x0100_0193)))
    }
}

/// Which disk something is on, by the name that Windows opens it by.
fn disk_number(name: &str) -> Option<u32> {
    let mut number = STORAGE_DEVICE_NUMBER::default();
    // SAFETY: it's opened only to ask about it, and what comes back fits
    unsafe {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let none = FILE_FLAGS_AND_ATTRIBUTES(0);
        let disk = Handle(CreateFileW(&HSTRING::from(name), 0, share, None, OPEN_EXISTING, none, None).ok()?);
        let (into, size) = (Some((&raw mut number).cast()), size_of_val(&number) as u32);
        let mut done = 0;
        DeviceIoControl(disk.0, IOCTL_STORAGE_GET_DEVICE_NUMBER, None, 0, into, size, Some(&mut done), None).ok()?;
    }
    Some(number.DeviceNumber)
}

/// Every disk that's there, by the name that Windows opens it by.
fn disks() -> Vec<String> {
    let (kind, how) = (&GUID_DEVINTERFACE_DISK, CM_GET_DEVICE_INTERFACE_LIST_PRESENT);
    let mut size = 0;
    // SAFETY: as in `on_usb`
    unsafe {
        if CM_Get_Device_Interface_List_SizeW(&mut size, kind, None, how) != CR_SUCCESS {
            return vec![];
        }
        let mut list = vec![0u16; size as usize];
        if CM_Get_Device_Interface_ListW(kind, None, &mut list, how) != CR_SUCCESS {
            return vec![];
        }
        texts_of(&list)
    }
}

/// The USB device behind a drive, such as `E`.
fn device_of(letter: char) -> Option<(Device, String)> {
    let number = disk_number(&format!("\\\\.\\{letter}:"))?;
    let disk = disks().into_iter().find(|disk| disk_number(disk) == Some(number))?;
    let mut name = [0u16; NAME];
    let (mut size, mut kind) = (size_of_val(&name) as u32, DEVPROPTYPE::default());
    // SAFETY: the buffer and its size belong together
    let done = unsafe {
        let into = Some(name.as_mut_ptr().cast());
        let of = HSTRING::from(disk);
        CM_Get_Device_Interface_PropertyW(&of, &DEVPKEY_Device_InstanceId, &mut kind, into, &mut size, 0)
    };
    if done != CR_SUCCESS {
        return None;
    }
    Device::named(&text_of(&name))?.on_usb()
}

/// The small removable drives that are there.
fn small_drives() -> Vec<char> {
    // SAFETY: they only ask, with texts that live until they return
    let is_it = |letter: &char| unsafe {
        let root = HSTRING::from(format!("{letter}:\\"));
        if GetDriveTypeW(&root) != REMOVABLE {
            return false;
        }
        let (mut size, mut system) = (0, [0u16; 32]);
        GetDiskFreeSpaceExW(&root, None, Some(&mut size), None).is_ok()
            && size <= BIGGEST
            && GetVolumeInformationW(&root, None, None, None, None, Some(&mut system)).is_ok()
            && text_of(&system).starts_with("FAT")
    };
    // SAFETY: it takes nothing
    let there = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|bit| there & (1 << bit) != 0).map(|bit| char::from(b'A' + bit)).filter(is_it).collect()
}

#[derive(Default)]
pub struct Bootloaders;

impl Drives for Bootloaders {
    fn drives(&self) -> Found {
        // a card reader without a card would have Windows ask for one
        // SAFETY: it's only about this thread
        _ = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, None) };
        let mut found = Found::default();
        for letter in small_drives() {
            let path = PathBuf::from(format!("{letter}:\\"));
            match fs::read(path.join(INFO)) {
                Ok(info) => {
                    let device = device_of(letter);
                    found.drives.push(Drive {
                        product: product(&String::from_utf8_lossy(&info)),
                        serial: device.as_ref().and_then(|(_, name)| serial_in(name)),
                        port: device.as_ref().and_then(|(device, _)| device.port()),
                        path,
                    });
                }
                Err(why) => found.is_denied |= why.kind() == io::ErrorKind::PermissionDenied,
            }
        }
        found
    }

    fn put(&self, drive: &Drive, file: &[u8]) -> Result<(), (usize, String)> {
        put(&drive.path, file)
    }

    fn has_pedal(&self) -> bool {
        on_usb().iter().any(|name| name.to_uppercase().starts_with(RP2040))
    }

    fn port_of(&self, serial: &str) -> Option<u32> {
        let is_it = |name: &String| serial_in(name).is_some_and(|other| other.eq_ignore_ascii_case(serial));
        Device::named(on_usb().iter().find(|name| is_it(name))?)?.port()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None of these write anything.
    #[test]
    fn it_can_look() {
        _ = Bootloaders.drives();
        _ = Bootloaders.has_pedal();
        assert_eq!(Bootloaders.port_of("nothing has this serial"), None);
        for name in on_usb() {
            assert!(name.to_uppercase().starts_with("USB\\"), "{name}");
            assert!(Device::named(&name).and_then(Device::on_usb).is_some(), "{name}");
        }
        assert!(disk_number("\\\\.\\C:").is_some(), "it needs no rights to ask");
        assert!(!disks().is_empty());
    }

    #[test]
    fn whose_serial_it_is() {
        assert_eq!(serial_in("USB\\VID_FEED&PID_0001\\3a00Bc").as_deref(), Some("3A00BC"));
        for none in ["USB\\VID_FEED&PID_0001&MI_01\\7&1234&0&0001", "USB\\VID_FEED&PID_0001\\5&1a2b&0&2", "USB", ""] {
            assert_eq!(serial_in(none), None, "{none}");
        }
    }
}
