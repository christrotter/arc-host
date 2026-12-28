//! A pretend keyboard and pedals, which do what the firmware does with every packet that the service sends. They're for
//! tests, and for trying the service without a board. They're written from the firmware's code, not from what the
//! service expects.

mod bench;
pub mod firmware_folder;
mod keyboard;
pub mod made_up;
mod overlay;
mod pedals;
pub mod rolling;
mod storage;
mod whole_layers;

use std::collections::BTreeMap;
use std::time::Duration;

pub use bench::{Bench, Computer, DriveFate, Fate, Place, Power};
use flash::{Chip, Image};
pub use keyboard::{Firmware, Keyboard};
pub use pedals::{OtherFoot, Pedals};
pub use storage::{File, Storage};
use wire::ident::Product;
use wire::packet::{Packet, crc32};

/// How long a board takes for things.
#[derive(Clone, Debug)]
pub struct Times {
    /// from power until it answers anything about its files. Before that it refuses, as if it had no storage
    pub files: Duration,
    /// from power to its files
    pub mount: Duration,
    /// from the last file request to the copy to the other half
    pub quiet: Duration,
    pub copy: Duration,
    /// from the last heartbeat until the host is gone
    pub heartbeat: Duration,
    /// between two times that it says which layers are on
    pub layer_state: Duration,
    pub second: Duration,
    /// from the last layer state until the pedals are on their own
    pub follow: Duration,
    /// from the request to start again until it does, and how long it's off USB then
    pub before_restart: Duration,
    pub restart: Duration,
}

/// A chip's id as QMK makes a USB serial from it.
fn serial(chip: &[u8; 12]) -> String {
    chip.iter().chain(&[0; 4]).map(|byte| format!("{byte:02X}")).collect()
}

/// A made-up build's version, which it starts with, and its crc and size without what fills it up.
fn read_build(file: &[u8], chip: Chip) -> ([u8; 3], u32, u32) {
    let bytes = Image::read(file, chip).expect("a bootloader only gets what's for it").bytes;
    let size = bytes.iter().rposition(|byte| *byte != 0xFF).map_or(0, |last| last + 1);
    ([bytes[0], bytes[1], bytes[2]], crc32(&bytes[..size]), size as u32)
}

fn from_board(product: Product, kind: u8, sub: u8, rest: &[u8]) -> Packet {
    let mut packet = [0; 32];
    packet[..2].copy_from_slice(&product.id().to_be_bytes());
    (packet[2], packet[3]) = (kind, sub);
    packet[4..4 + rest.len()].copy_from_slice(rest);
    packet
}

fn is_from_host(packet: &Packet) -> bool {
    packet[..2] == [0xBA, 0xCE]
}

/// The reply to a request for one of a board's own keycodes: how many there are, and this one's number and name.
fn keycode(product: Product, request: &Packet, keycodes: &BTreeMap<String, u16>) -> Packet {
    let mut in_order: Vec<_> = keycodes.iter().collect();
    in_order.sort_by_key(|(_, number)| **number);
    let index = request[6];
    let mut rest = vec![request[4], request[5], index, in_order.len() as u8];
    if let Some((name, number)) = in_order.get(index as usize) {
        rest.extend(number.to_be_bytes());
        rest.extend(name.as_bytes());
    }
    from_board(product, request[2], request[3], &rest)
}
