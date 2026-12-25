/// A packet, without the report id.
pub type Packet = [u8; 32];

/// The host's packets start with this, where a board's reply has its product id.
pub(crate) const HOST: [u8; 2] = [0xBA, 0xCE];

/// Which feature a packet is for (`hid_functionality.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// app layers, which the firmware calls profiles
    Profile = 0x0A,
    Files = 0x0C,
    Layers = 0x10,
    Firmware = 0x11,
    Ident = 0x12,
    PedalLayers = 0x13,
}

/// What a board does with the file or block that it has over its compiled layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    None,
    Applied,
    /// it's checked, and waits for no key to be down
    Pending,
    OtherFirmware,
    Damaged,
    /// it would leave no way to the bootloader
    Refused,
    /// the board was started without it
    SafeStart,
    /// the keyboard's `layers.json` isn't the one that it was made from
    Stale,
}

impl Status {
    pub fn read(number: u8) -> Option<Status> {
        use Status::*;
        [None, Applied, Pending, OtherFirmware, Damaged, Refused, SafeStart, Stale].get(number as usize).copied()
    }
}

/// The packets that ask for a reply have a number of their own, which comes back in it.
pub fn packet(kind: Kind, sub: u8, id: u16, payload: &[u8]) -> Packet {
    let mut packet = [0; 32];
    packet[..2].copy_from_slice(&HOST);
    packet[2] = kind as u8;
    packet[3] = sub;
    packet[4..6].copy_from_slice(&id.to_be_bytes());
    packet[6..6 + payload.len()].copy_from_slice(payload);
    packet
}

/// Whether a packet from a board answers one with these.
pub fn answers(reply: &Packet, kind: Kind, sub: u8, id: u16) -> bool {
    reply[2] == kind as u8 && reply[3] == sub && u16::from_be_bytes([reply[4], reply[5]]) == id
}

pub fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

pub fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// A text with zeros after it.
pub fn text(bytes: &[u8]) -> String {
    bytes.iter().take_while(|b| **b != 0).map(|b| *b as char).collect()
}

/// One of a board's own keycodes, from its reply: how many it has, then this one's name and number.
pub fn read_keycode(reply: &Packet) -> (u8, String, u16) {
    (reply[7], text(&reply[10..]), u16_at(reply, 8))
}

/// zlib's crc-32, which the boards check everything with.
pub fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_is_zlibs() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }
}
