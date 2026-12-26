//! The engine on pretend boards with firmware 6.0, which has a file for each layer: the tests that are the same for any
//! firmware, and its own.

#[path = "../all/boards.rs"]
mod boards;
mod each;
#[path = "../all/saves.rs"]
mod saves;
#[path = "../all/settings.rs"]
mod settings;
#[path = "../all/talk.rs"]
mod talk;

const HAS_LAYER_FILES: bool = true;

include!("../all/helpers.rs");
