//! The boards on USB, over hidapi. Only their raw HID and the text that they print are used, which need no permission:
//! macOS guards the part that a board types through.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::drives::Drives;
use engine::usb::{Console, Found, Gone, Link, NoConsole, Usb};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use wire::ident::Product;
use wire::packet::Packet;

use crate::Bootloaders;

/// Of both boards' USB ids.
const VENDOR: u16 = 0xFEED;
/// QMK's raw HID.
const USAGE_PAGE: u16 = 0xFF60;
const USAGE: u16 = 0x61;
/// QMK's console: the page and the usage, and the size of a report.
const CONSOLE: (u16, u16) = (0xFF31, 0x74);
const CONSOLE_REPORT: usize = 32;
/// macOS's `kIOReturnExclusiveAccess`, as hidapi writes it.
const TAKEN: &str = "(0xE00002C5)";

/// Started on the thread that first looks for boards, and it has to stay on that one.
#[derive(Default)]
pub struct Hid(Option<HidApi>);

/// Two handles, so a write doesn't wait for a read.
struct Board {
    read: Mutex<HidDevice>,
    write: Mutex<HidDevice>,
}

/// What a board prints.
struct Text(HidDevice);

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

    fn console(&mut self, board: &Found) -> Result<Option<Box<dyn Console>>, NoConsole> {
        let failed = |why: String| if why.contains(TAKEN) { NoConsole::Taken } else { NoConsole::Failed(why) };
        let api = self.0.as_ref().ok_or_else(|| failed("nobody has looked for boards yet".into()))?;
        let is_it = |info: &&DeviceInfo| {
            (info.usage_page(), info.usage()) == CONSOLE
                && (info.vendor_id(), info.product_id()) == (VENDOR, board.product.id())
                && info.serial_number() == Some(&board.serial)
        };
        let Some(info) = api.device_list().find(is_it) else { return Ok(None) };
        let device = info.open_device(api).map_err(|why| failed(why.to_string()))?;
        Ok(Some(Box::new(Text(device))))
    }

    fn drives(&self) -> Arc<dyn Drives> {
        Arc::new(Bootloaders)
    }
}

impl Console for Text {
    fn read(&self, wait: Duration) -> Result<Option<Vec<u8>>, Gone> {
        let mut report = [0; CONSOLE_REPORT];
        let size = self.0.read_timeout(&mut report, wait.as_millis() as i32).map_err(|_| Gone)?;
        Ok((size > 0).then(|| report[..size].into()))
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
