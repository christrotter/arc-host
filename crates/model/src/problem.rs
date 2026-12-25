use std::fmt;

use crate::{KeyboardField, LayerField, PartField, PartId};

/// Something in a setup that can't be used, and where it is. Everything else in the setup still works.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub at: Place,
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// a named keycode
    Keycode(String),
    /// an animation preset
    Animation(String),
    /// a whole layer
    Layer(String),
    /// when an app layer is on
    When(String),
    /// one of a layer's own fields
    Setting(String, LayerField),
    /// a field of a part on a layer
    Part(String, PartId, PartField),
    /// one of the keyboard's own settings
    Keyboard(KeyboardField),
    /// the template that it's all made from
    Template,
    /// something else in a file
    File(String),
}

impl Place {
    /// The layer that it's on, if it's on one.
    pub fn layer(&self) -> Option<&str> {
        match self {
            Place::Layer(layer) | Place::When(layer) | Place::Setting(layer, _) | Place::Part(layer, ..) => Some(layer),
            Place::Keycode(_) | Place::Animation(_) | Place::Keyboard(_) | Place::Template | Place::File(_) => None,
        }
    }
}

impl Problem {
    pub fn new(at: Place, why: impl Into<String>) -> Problem {
        Problem { at, why: why.into() }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Place::Keycode(name) => write!(f, "keycode {name}"),
            Place::Animation(name) => write!(f, "animation {name}"),
            Place::Layer(name) => write!(f, "layer {name}"),
            Place::When(layer) => write!(f, "layer {layer}, when"),
            Place::Setting(layer, field) => write!(f, "layer {layer}, {}", field.name()),
            Place::Part(layer, part, field) => write!(f, "layer {layer}, {part} {}", field.name()),
            Place::Keyboard(field) => write!(f, "the keyboard's {}", field.name()),
            Place::Template => f.write_str("the template"),
            Place::File(what) => f.write_str(what),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.why)
    }
}
