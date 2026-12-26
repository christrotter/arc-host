//! The engine on pretend boards, 50 times as fast as on real ones, with firmware before 6.0. `../layer_files` runs most
//! of these tests with 6.0.

mod boards;
mod install;
mod older;
mod other_half;
mod saves;
mod settings;
mod talk;

const HAS_LAYER_FILES: bool = false;

include!("helpers.rs");
