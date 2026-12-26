//! What a firmware build is, and what putting it on a board would do. No I/O: the engine does the flashing.

mod checks;
mod drive;
mod image;
mod plan;
mod record;
mod release;

pub use checks::{ByCable, Checked, Now, Remark, check};
pub use drive::{bootloader_serials, dfu_serial};
pub use image::{Chip, Image, NotAnImage};
pub use plan::{Kept, Plan};
pub use record::{Record, read_version};
pub use release::{ENDING, KeyboardBuild, PedalsBuild, Release, version_in};
