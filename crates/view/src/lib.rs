//! What the app shows of a setup, in words and colours. The app draws it and knows nothing about the keyboard itself.

mod about;
mod device;
mod editor;
mod find;
mod keycodes;
mod look;
mod qmk;
mod settings;
mod stack;
mod words;

pub use about::{About, Code, Family, Group, Preset, Swatch, Typed, about, recorded, typed};
pub use device::{Clash, Demos, Fact, Made, OneDemo, Said, Upgrade, demos, facts, names};
pub use editor::{Choice, Editor, Field, Input, Open, Removal, Row, Section, Tab, Use, Way};
pub use find::{Found, find};
pub use keycodes::Made as MadeKeycode;
pub use look::{Look, Now, Page, left_out, look, read_page};
pub use stack::{Led, Moves};
