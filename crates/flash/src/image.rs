//! The `.uf2` files that builds come as: 512-byte blocks that each say where their bytes go. Both bootloaders write
//! whatever they get, so everything's checked before one is given any.

use std::fmt::{self, Display};

const BLOCK: usize = 512;
/// The most of a block's bytes that go to the chip.
const MOST: usize = 476;
/// How many builds have in each. Only the last one is filled up.
const USUAL: usize = 256;
const STARTS: [u32; 2] = [0x0A32_4655, 0x9E5D_5157];
const ENDS: u32 = 0x0AB1_6F30;
/// The block isn't for the chip's flash.
const NOT_FLASH: u32 = 0x0000_0001;
const HAS_FAMILY: u32 = 0x0000_2000;

/// What the image is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    /// a keyboard's half: an STM32F4 with tinyuf2
    Keyboard,
    /// a pedal: an RP2040
    Pedals,
}

impl Chip {
    fn family(self) -> u32 {
        match self {
            Chip::Keyboard => 0x5775_5A57,
            Chip::Pedals => 0xE48B_FF56,
        }
    }

    /// Where a build has to start, and the end of what it may fill. Before the keyboard's is its bootloader.
    fn room(self) -> (u32, u32) {
        match self {
            Chip::Keyboard => (0x0801_0000, 0x0808_0000),
            Chip::Pedals => (0x1000_0000, 0x1020_0000),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotAnImage {
    /// it isn't a `.uf2`, or not a whole one
    Damaged,
    /// for another chip
    OtherChip,
    /// it would go where the bootloader is, or somewhere else that it shouldn't
    OtherPlace(u32),
    /// something is missing before this address
    Gap(u32),
    TooBig,
}

impl Display for NotAnImage {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotAnImage::Damaged => write!(f, "it isn't a whole .uf2 file"),
            NotAnImage::OtherChip => write!(f, "it's for another board"),
            NotAnImage::OtherPlace(at) => write!(f, "it starts at 0x{at:08x}, where firmware doesn't go"),
            NotAnImage::Gap(at) => write!(f, "a piece is missing before 0x{at:08x}"),
            NotAnImage::TooBig => write!(f, "it's too big"),
        }
    }
}

/// What a `.uf2` puts on a chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub start: u32,
    /// with what fills up the last block
    pub bytes: Vec<u8>,
}

impl Image {
    pub fn read(file: &[u8], chip: Chip) -> Result<Image, NotAnImage> {
        let (start, end) = chip.room();
        if file.is_empty() || !file.len().is_multiple_of(BLOCK) {
            return Err(NotAnImage::Damaged);
        }
        let of = file.len() / BLOCK;
        let mut bytes = Vec::with_capacity(of * 256);
        for (index, block) in file.as_chunks::<BLOCK>().0.iter().enumerate() {
            let word = |at: usize| u32::from_le_bytes([block[at], block[at + 1], block[at + 2], block[at + 3]]);
            let (flags, address, size) = (word(8), word(12), word(16) as usize);
            let is_whole = [word(0), word(4)] == STARTS && word(BLOCK - 4) == ENDS;
            if !is_whole || size == 0 || size > MOST || flags & NOT_FLASH != 0 {
                return Err(NotAnImage::Damaged);
            }
            // a bootloader restarts the chip once it has as many blocks as they say there are
            if (word(20) as usize, word(24) as usize) != (index, of) {
                return Err(NotAnImage::Damaged);
            }
            if flags & HAS_FAMILY == 0 || word(28) != chip.family() {
                return Err(NotAnImage::OtherChip);
            }
            let next = start as usize + bytes.len();
            if address as usize != next {
                return Err(if index == 0 { NotAnImage::OtherPlace(address) } else { NotAnImage::Gap(address) });
            }
            if next + size > end as usize {
                return Err(NotAnImage::TooBig);
            }
            bytes.extend_from_slice(&block[32..32 + size]);
        }
        Ok(Image { start, bytes })
    }

    /// The build without what fills up its last block, if it's this long and this is its crc-32. A half says those of
    /// the firmware that it has, so that's how one is known.
    pub fn build(&self, size: u32, crc: u32) -> Option<&[u8]> {
        let bytes = self.bytes.get(..size as usize)?;
        (!bytes.is_empty() && self.bytes.len() - bytes.len() < USUAL && wire::packet::crc32(bytes) == crc)
            .then_some(bytes)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn block(chip: Chip, address: u32, index: u32, of: u32) -> Vec<u8> {
        let mut block = vec![0; BLOCK];
        let words = [STARTS[0], STARTS[1], HAS_FAMILY, address, 256, index, of, chip.family()];
        for (at, word) in words.into_iter().enumerate() {
            block[4 * at..4 * at + 4].copy_from_slice(&word.to_le_bytes());
        }
        block[32..288].fill((index as u8).wrapping_add(1));
        block[508..].copy_from_slice(&ENDS.to_le_bytes());
        block
    }

    pub fn file(chip: Chip, start: u32, of: u32) -> Vec<u8> {
        (0..of).flat_map(|index| block(chip, start + 256 * index, index, of)).collect()
    }

    pub fn keyboard_file(blocks: u32) -> Vec<u8> {
        file(Chip::Keyboard, 0x0801_0000, blocks)
    }

    #[test]
    fn a_build_for_each_board() {
        for (chip, start) in [(Chip::Keyboard, 0x0801_0000), (Chip::Pedals, 0x1000_0000)] {
            let image = Image::read(&file(chip, start, 3), chip).unwrap();
            assert_eq!((image.start, image.bytes.len()), (start, 768));
            assert_eq!((image.bytes[0], image.bytes[767]), (1, 3));
            let crc = wire::packet::crc32(&image.bytes[..700]);
            assert_eq!(image.build(700, crc).map(<[u8]>::len), Some(700));
            assert_eq!(image.build(701, crc), None);
            assert_eq!(image.build(769, crc), None);
            assert_eq!(image.build(0, 0), None);
        }
    }

    #[test]
    fn anything_else_is_turned_down() {
        let read = |file: &[u8]| Image::read(file, Chip::Keyboard).unwrap_err();
        let good = file(Chip::Keyboard, 0x0801_0000, 3);
        assert_eq!(read(&[]), NotAnImage::Damaged);
        assert_eq!(read(&good[..1000]), NotAnImage::Damaged);
        assert_eq!(read(&good[..1024]), NotAnImage::Damaged, "its end is missing");
        assert_eq!(read(&file(Chip::Pedals, 0x1000_0000, 3)), NotAnImage::OtherChip);
        assert_eq!(read(&file(Chip::Keyboard, 0x0800_0000, 3)), NotAnImage::OtherPlace(0x0800_0000));
        assert_eq!(read(&file(Chip::Keyboard, 0x0801_0000, 1793)), NotAnImage::TooBig);
        assert!(Image::read(&file(Chip::Keyboard, 0x0801_0000, 1792), Chip::Keyboard).is_ok());

        let mut gap = good.clone();
        gap[512 + 13] += 1;
        assert_eq!(read(&gap), NotAnImage::Gap(0x0801_0200));
        for at in [0, 5, 510, 512 + 20] {
            let mut damaged = good.clone();
            damaged[at] ^= 0xFF;
            assert_eq!(read(&damaged), NotAnImage::Damaged, "byte {at}");
        }
    }
}
