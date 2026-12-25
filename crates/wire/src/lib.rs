//! The keyboard's files and packets: made from a [`model::Setup`], and read back. No I/O.

pub mod files;
pub mod gaps;
pub mod ident;
mod keycodes;
pub mod layers;
pub mod layers_bin;
pub mod memory;
pub mod numbers;
pub mod packet;
pub mod pedals;
pub mod push;
pub mod storage;
