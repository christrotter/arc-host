//! The keyboard's files and packets: made from a [`model::Setup`], and read back. No I/O.

pub mod console;
pub mod files;
pub mod firmware;
pub mod gaps;
pub mod ident;
mod keycodes;
pub mod layer_cells;
pub mod layer_files;
pub mod layers;
pub mod layers_bin;
pub mod memory;
pub mod numbers;
pub mod other_half;
pub mod packet;
pub mod pedals;
pub mod push;
pub mod settings;
pub mod signals;
pub mod storage;
