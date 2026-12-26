//! The files that a setup is in on a keyboard with firmware 6.0: one for each layer, whatever turns it on, one for the
//! named keycodes and the animations, and `setup`, which says which of them count. Each has what the keyboard needs as
//! numbers and then all of it as JSON, which is what this app edits. The format is in the firmware's `layer-files.md`.

use std::collections::BTreeMap;

use crate::packet::{crc32, u16_at, u32_at};

/// The list of the others. It's written last: only then do they count.
pub const SETUP: &str = "setup";
pub const KEYCODES: &str = "keycodes";
/// It's there once somebody has reset the layers on the keyboard itself.
pub const RESET: &str = "reset";

/// A setup's files by name.
pub type Files = BTreeMap<String, Vec<u8>>;

const MAGIC: &[u8; 4] = b"ARCL";
const FORMAT: u8 = 1;
const HEADER: usize = 16;
/// The most files that a setup can list. It says nothing about the ones after that.
pub const MAX_FILES: usize = 64;
const PER_FILE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Layer = 1,
    Keycodes = 2,
    Setup = 3,
}

/// The name of the file that a layer is in.
pub fn layer_file(layer: &str) -> String {
    let plain: String =
        layer.bytes().take(14).map(|c| if c.is_ascii_alphanumeric() { c as char } else { '-' }).collect();
    format!("l-{plain}-{:04x}", crc32(layer.as_bytes()) as u16)
}

/// A file with these numbers and this JSON. The numbers are for a keyboard with this layout id.
pub fn file(kind: FileKind, layout_id: u32, numbers: &[u8], json: &str) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend([FORMAT, kind as u8]);
    out.extend((numbers.len() as u16).to_be_bytes());
    out.extend(layout_id.to_be_bytes());
    out.extend(crc32(numbers).to_be_bytes());
    out.extend(numbers);
    out.extend(json.as_bytes());
    out
}

/// A file's layout id, its numbers and its JSON.
pub fn parts(kind: FileKind, bytes: &[u8]) -> Result<(u32, &[u8], &[u8]), String> {
    if bytes.len() < HEADER || !bytes.starts_with(MAGIC) || bytes[4] != FORMAT || bytes[5] != kind as u8 {
        return Err("it isn't a file of this version of the app".into());
    }
    let numbers = bytes.get(HEADER..HEADER + u16_at(bytes, 6) as usize).filter(|n| crc32(n) == u32_at(bytes, 12));
    let numbers = numbers.ok_or("it's damaged")?;
    Ok((u32_at(bytes, 8), numbers, &bytes[HEADER + numbers.len()..]))
}

/// What `setup` has about the other files: their names' and their contents' crcs.
pub fn list<'a>(others: impl Iterator<Item = (&'a str, &'a [u8])>) -> Vec<u8> {
    others.flat_map(|(name, bytes)| [crc32(name.as_bytes()), crc32(bytes)]).flat_map(u32::to_be_bytes).collect()
}

/// The crc of a file that counts. `None` for one that `setup` doesn't have.
pub fn listed(numbers: &[u8], name: &str) -> Option<u32> {
    let all = numbers.as_chunks::<PER_FILE>().0;
    all.iter().find(|one| u32_at(&one[..], 0) == crc32(name.as_bytes())).map(|one| u32_at(&one[..], 4))
}
