//! The old host, for as long as it has the boards.

use serde_json::Value;

/// Its program's name.
pub const PROGRAM: &str = "qmk-hid-host";
/// Why no board is used from here then: two hosts would both tell them what to show.
pub const HAS_THE_BOARDS: &str = "the old app is running, and it has the boards";

/// Whether it's using a board, by the serial that it has on USB. `devices` is what it keeps in `usb-devices.json`.
pub fn uses(devices: &[u8], serial: &str) -> Result<bool, String> {
    let devices: Value = serde_json::from_slice(devices).map_err(|why| why.to_string())?;
    let entries = devices["entries"].as_array().ok_or("it has no entries")?;
    Ok(entries.iter().any(|entry| entry["active"] == serial || entry["active_board"] == serial))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_in_use() {
        let devices = br#"{"entries": [{"active": null, "active_board": null}, {"active": "R", "active_board": "L"}]}"#;
        assert_eq!(["L", "R", "X"].map(|serial| uses(devices, serial)), [Ok(true), Ok(true), Ok(false)]);
        assert!(uses(b"{}", "X").is_err() && uses(b"", "X").is_err());
    }
}
