//! What the bootloaders' drives have in common on every OS.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use wire::ident::Product;

/// tinyuf2's has a few MB, and the RP2040's 128 MB.
pub const BIGGEST: u64 = 256 << 20;
/// Every UF2 bootloader has it.
pub const INFO: &str = "INFO_UF2.TXT";
const PIECE: usize = 64 << 10;

/// What the bootloader says of itself in a file on its drive.
pub fn product(info: &str) -> Product {
    if info.contains("RPI-RP2") { Product::Pedals } else { Product::Keyboard }
}

/// Puts a file on a drive, or says how many of its bytes went.
pub fn put(drive: &Path, file: &[u8]) -> Result<(), (usize, String)> {
    let mut done = 0;
    let mut put = || -> io::Result<()> {
        let mut out = File::create(drive.join("NEW.UF2"))?;
        for piece in file.chunks(PIECE) {
            out.write_all(piece)?;
            done += piece.len();
        }
        out.sync_all()
    };
    put().map_err(|why| (done, why.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_board_it_is() {
        assert_eq!(product("UF2 Bootloader v3.0\r\nModel: Raspberry Pi RP2\r\nBoard-ID: RPI-RP2\r\n"), Product::Pedals);
        assert_eq!(product("TinyUF2 Bootloader 0.8.0\r\nBoard-ID: STM32F407-ArcBoard\r\n"), Product::Keyboard);
    }
}
