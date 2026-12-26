//! The boards that are plugged in: it finds them, reads their setups, shows the layer for the app in front, and saves.
//! `docs/service.md` has the rules that it keeps to.

mod desk;
pub mod drives;
mod engine;
mod files;
mod install;
mod keyboard;
mod line;
mod loaded;
mod other_half;
mod pedals;
mod start;
mod store;
mod talker;
mod timing;
pub mod usb;
mod whole_layers;

pub use desk::{Event, Host, Level, Limits, Stage, Status, Tag, Tags};
pub use engine::Engine;
pub use install::{Firmware, Installing, Order, Step, Stopped};
pub use keyboard::{APPS, LAYERS, NotSaved, SETTINGS, Saved};
pub use loaded::{LOCKS_OUT, Loaded, Texts, WHOLE};
pub use other_half::NotWritten;
pub use store::{Backup, write_whole};
pub use timing::Timing;
