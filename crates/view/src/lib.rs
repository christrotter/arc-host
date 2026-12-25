//! What the app shows of a setup, in words and colours. The app draws it and knows nothing about the keyboard itself.

mod about;
mod editor;
mod look;
mod qmk;
mod stack;
mod words;

pub use about::{About, Code, Family, Group, Preset, Swatch, Typed, about, recorded, typed};
pub use editor::{Choice, Editor, Field, Input, Open, Row, Section, Tab};
pub use look::{Look, Now, look, read_open};
pub use stack::{Led, Moves};
