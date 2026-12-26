//! The boards on USB, over hidapi. Only their raw HID is used, which needs no permission: macOS guards the part that a
//! board types through.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::drives::Drives;
use engine::usb::{Found, Gone, Link, Usb};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use wire::ident::Product;
use wire::packet::Packet;

use crate::Bootloaders;

/// Of both boards' USB ids.
const VENDOR: u16 = 0xFEED;
/// QMK's raw HID.
const USAGE_PAGE: u16 = 0xFF60;
const USAGE: u16 = 0x61;

/// Started on the thread that first looks for boards, and it has to stay on that one.
#[derive(Default)]
pub struct Hid(Option<HidApi>);

/// Two handles, so a write doesn't wait for a read.
struct Board {
    read: Mutex<HidDevice>,
    write: Mutex<HidDevice>,
}

fn product(info: &DeviceInfo) -> Option<Product> {
    let is_raw = info.vendor_id() == VENDOR && info.usage_page() == USAGE_PAGE && info.usage() == USAGE;
    Product::from_id(info.product_id()).filter(|_| is_raw)
}

fn found(info: &DeviceInfo) -> Option<Found> {
    let serial = info.serial_number().filter(|serial| !serial.is_empty())?;
    Some(Found { serial: serial.into(), product: product(info)? })
}

impl Usb for Hid {
    fn boards(&mut self) -> Result<Vec<Found>, String> {
        let api = match &mut self.0 {
            Some(api) => api,
            none => {
                // only our boards, not everything that's plugged in
                HidApi::disable_device_discovery();
                none.insert(HidApi::new().map_err(|why| why.to_string())?)
            }
        };
        api.reset_devices().and_then(|()| api.add_devices(VENDOR, 0)).map_err(|why| why.to_string())?;
        Ok(api.device_list().filter_map(found).collect())
    }

    fn open(&mut self, board: &Found) -> Result<Arc<dyn Link>, String> {
        let api = self.0.as_ref().ok_or("nobody has looked for boards yet")?;
        let info =
            api.device_list().find(|info| found(info).as_ref() == Some(board)).ok_or("it isn't there any more")?;
        let open = || info.open_device(api).map(Mutex::new).map_err(|why| why.to_string());
        Ok(Arc::new(Board { read: open()?, write: open()? }))
    }

    fn drives(&self) -> Arc<dyn Drives> {
        Arc::new(Bootloaders)
    }
}

impl Link for Board {
    fn read(&self, wait: Duration) -> Result<Option<Packet>, Gone> {
        let mut packet = [0; 32];
        let device = self.read.lock().map_err(|_| Gone)?;
        match device.read_timeout(&mut packet, wait.as_millis() as i32) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(packet)),
            Err(_) => Err(Gone),
        }
    }

    fn write(&self, packet: &Packet) -> Result<(), Gone> {
        // the report's number, which raw HID doesn't use, and then the packet
        let report = [&[0], packet.as_slice()].concat();
        let device = self.write.lock().map_err(|_| Gone)?;
        device.write(&report).map(|_| ()).map_err(|_| Gone)
    }
}
