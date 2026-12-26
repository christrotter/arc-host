//! Which bootloader's drive belongs to which board. With several boards plugged in, a build must never go to another one.

/// The id of a half's chip, which its serial starts with.
fn chip_id(serial: &str) -> Option<[u8; 12]> {
    let bytes: Option<Vec<u8>> =
        (0..12).map(|at| u8::from_str_radix(serial.get(2 * at..2 * at + 2)?, 16).ok()).collect();
    bytes?.try_into().ok()
}

/// The serial that the bootloader in the chip itself has on USB, for a half that its firmware gives this one.
pub fn dfu_serial(serial: &str) -> Option<String> {
    let b = chip_id(serial)?;
    let word = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    Some(format!("{:08X}{:04X}", word(0).wrapping_add(word(8)), word(4) >> 16))
}

/// The serials that a half's bootloader can have on USB, from the one that its firmware has there. Both come from the
/// chip's id. tinyuf2 has used the id itself, and since its commit d972c72 six bytes made from it.
pub fn bootloader_serials(serial: &str) -> Vec<String> {
    let Some(b) = chip_id(serial) else { return vec![] };
    let mixed = [b[11], b[10].wrapping_add(b[2]), b[9], b[8].wrapping_add(b[0]), b[7], b[6]];
    let hex = |bytes: &[u8]| bytes.iter().map(|byte| format!("{byte:02X}")).collect();
    vec![hex(&b), hex(&mixed)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_that_it_has_had_one() {
        // a made-up chip
        let serials = bootloader_serials("0102F3040506070809FB0B0C00000000");
        assert_eq!(serials, ["0102F3040506070809FB0B0C", "0CFEFB0A0807"]);
        assert!(bootloader_serials("0102").is_empty());
        // the first word and the third one, and the second one's upper half
        assert_eq!(dfu_serial("0102F3040506070809FB0B0C00000000").as_deref(), Some("10FEFD0A0807"));
        assert_eq!(dfu_serial("01"), None);
        assert!(bootloader_serials("not a serial at all, but long enough").is_empty());
    }
}
