//! The boards that are plugged in: it finds them, reads their setups, shows the layer for the app in front, and saves.
//! `docs/service.md` has the rules that it keeps to.

mod desk;
mod engine;
mod files;
mod keyboard;
mod line;
mod loaded;
mod pedals;
mod start;
mod store;
mod talker;
mod timing;
pub mod usb;

pub use desk::{Event, Host, Level, Limits, Stage, Status};
pub use engine::Engine;
pub use keyboard::{APPS, LAYERS, NotSaved, SETTINGS, Saved};
pub use loaded::{LOCKS_OUT, Loaded, Texts};
pub use store::{Backup, write_whole};
pub use timing::Timing;
