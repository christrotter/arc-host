//! The boards on USB, as the rest of the engine needs them. The OS layer has the real ones, and `sim` pretend ones.

use std::sync::Arc;
use std::time::Duration;

use wire::ident::Product;
use wire::packet::Packet;

use crate::drives::Drives;

/// A board that's plugged in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// of the half with the cable
    pub serial: String,
    pub product: Product,
}

/// The board was unplugged, or its connection doesn't work any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gone;

/// An open board. One thread reads from it while others write to it.
pub trait Link: Send + Sync {
    /// The next packet, or `None` if there's none within this time.
    fn read(&self, wait: Duration) -> Result<Option<Packet>, Gone>;
    fn write(&self, packet: &Packet) -> Result<(), Gone>;
}

/// What fails gives the OS's reason.
pub trait Usb: Send {
    fn boards(&mut self) -> Result<Vec<Found>, String>;
    fn open(&mut self, board: &Found) -> Result<Arc<dyn Link>, String>;
    fn drives(&self) -> Arc<dyn Drives>;
}
