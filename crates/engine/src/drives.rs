//! The drives that boards show while they're in their bootloader. A `.uf2` that's put on one goes on the board. The OS
//! layer has the real ones, and `sim` pretend ones.

use std::path::PathBuf;

use wire::ident::Product;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    pub path: PathBuf,
    /// what kind of board it is, by the bootloader
    pub product: Product,
    /// what the bootloader has on USB, if that can be read
    pub serial: Option<String>,
    /// the USB port that it's on
    pub port: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub drives: Vec<Drive>,
    /// there's one that looks like it, but the OS doesn't let this program read it
    pub is_denied: bool,
}

pub trait Drives: Send + Sync {
    fn drives(&self) -> Found;
    /// Puts a file on one, and says how many of its bytes went. The board starts as soon as it has the last one, so the
    /// end of it can fail though all went well.
    fn put(&self, drive: &Drive, file: &[u8]) -> Result<(), (usize, String)>;
    /// Whether a pedal's kind of chip is in its bootloader. It's asked all the time, so it can't need a permission.
    fn has_pedal(&self) -> bool;
    /// The USB port that a board is on, by its serial.
    fn port_of(&self, serial: &str) -> Option<u32>;
}
