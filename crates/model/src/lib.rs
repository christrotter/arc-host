//! A keyboard's setup and what its names mean: layers, parts, keycodes, animations, trackball and haptics. No I/O, no
//! packets and no file formats: those are `wire`'s.
//!
//! **There is one kind of layer.** A base layer and an app layer are the same [`Layer`]; only its [`When`] differs.
//! Never add a field, or a function, for one kind only.

#[macro_use]
mod fields;

mod animation;
mod colour;
mod haptic;
#[rustfmt::skip]
mod haptic_table;
mod keyboard;
mod keycode;
#[rustfmt::skip]
mod keycode_table;
mod kind;
mod layer;
mod lookup;
mod named;
mod names;
mod part;
mod problem;
mod setup;
mod shortcuts;
mod trackball;

pub use animation::*;
pub use colour::*;
pub use haptic::*;
pub use keyboard::*;
pub use keycode::*;
pub use kind::*;
pub use layer::*;
pub use lookup::*;
pub use named::*;
pub use names::*;
pub use part::*;
pub use problem::*;
pub use setup::*;
pub use trackball::*;
