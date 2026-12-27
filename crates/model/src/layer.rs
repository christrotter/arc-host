use std::collections::BTreeMap;

use serde_json::Value;

use crate::{Colour, LayerAnimation, LayerHaptic, Part, PartField, PartId, PartValue, Trackball};

/// A layer: what it sets, and when it's on. There's one kind; a layer for an app differs only in its [`When`].
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    pub when: When,
    pub settings: Settings,
    /// only the parts with something set
    parts: BTreeMap<PartId, Part>,
}

/// When a layer is on. For all but an app's it follows from the firmware and the keys, so it's shown and not edited.
#[derive(Clone, Debug, PartialEq)]
pub enum When {
    /// the bottom layer
    Always,
    /// a key turns it on
    Key,
    /// a trackball moves
    Trackball,
    /// one of its apps or sites is in front
    App(App),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub matches: Vec<Match>,
    /// the page that lists the app's keyboard shortcuts
    pub shortcuts_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Match {
    /// what macOS knows an app by
    BundleId(String),
    /// the file name of an app's program on Windows, such as `Code.exe`
    Exe(String),
    /// the app's name
    Name(String),
    /// the host of the page in front in a browser
    Site(String),
    /// a kind this version doesn't know, as the file has it. It's kept, and never matches
    Other(Value),
}

/// What's in front on the computer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Front {
    pub bundle_id: Option<String>,
    pub exe: Option<String>,
    pub name: Option<String>,
    pub site: Option<String>,
}

fields! {
    /// What a layer sets as a whole. An animation, a trackball or a haptic it leaves out, or a part of one, comes from
    /// the layer below, then from the keyboard's own settings.
    struct Settings;
    enum LayerField;
    enum LayerValue;

    /// what the keyboard's screens call it; its name without one
    label: String = Label, "label";
    /// its colour on the layer fin and WLED
    colour: Colour = Colour, "colour";
    animation: LayerAnimation = Animation, "animation";
    trackball: Trackball = Trackball, "trackball";
    haptic: LayerHaptic = Haptic, "haptic";
}

/// The layer the firmware turns on by itself while a trackball moves (its `AUTO_MOUSE_DEFAULT_LAYER`). The keyboard
/// doesn't say which it is.
pub const TRACKBALL_LAYER: &str = "_MOUSE";

/// How many characters of a label the keyboard's screens show.
pub const LABEL_LENGTH: usize = 8;

/// A layer's label as the screens show it.
pub fn screen_label(name: &str, label: Option<&String>) -> String {
    let text = label.map_or(name.trim_start_matches('_'), String::as_str);
    text.chars().filter(|c| matches!(c, ' '..='~')).take(LABEL_LENGTH).collect()
}

impl When {
    pub fn is_app(&self) -> bool {
        matches!(self, When::App(_))
    }
}

impl Match {
    fn is_site(&self, front: &Front) -> bool {
        matches!((self, &front.site), (Match::Site(site), Some(at)) if site.to_lowercase() == at.to_lowercase())
    }

    fn is_app(&self, front: &Front) -> bool {
        match self {
            Match::BundleId(id) => front.bundle_id.as_ref() == Some(id),
            Match::Exe(exe) => front.exe.as_ref().is_some_and(|front| front.to_lowercase() == exe.to_lowercase()),
            Match::Name(name) => front.name.as_ref() == Some(name),
            Match::Site(_) | Match::Other(_) => false,
        }
    }
}

impl App {
    /// Whether this is for the site in front (`true`) or only for the app (`false`), or for neither.
    pub(crate) fn fits(&self, front: &Front) -> Option<bool> {
        let site = self.matches.iter().any(|m| m.is_site(front));
        (site || self.matches.iter().any(|m| m.is_app(front))).then_some(site)
    }
}

impl Layer {
    pub fn new(name: impl Into<String>, when: When) -> Layer {
        Layer { name: name.into(), when, settings: Settings::default(), parts: BTreeMap::new() }
    }

    pub fn parts(&self) -> impl Iterator<Item = (PartId, &Part)> {
        self.parts.iter().map(|(id, part)| (*id, part))
    }

    pub fn get(&self, part: PartId, field: PartField) -> Option<PartValue> {
        self.parts.get(&part)?.get(field)
    }

    /// Fails if this part has no such field.
    pub fn set(&mut self, part: PartId, value: PartValue) -> Result<(), String> {
        if !part.fields().contains(&value.field()) {
            return Err(format!("{part} has no {}", value.field().name()));
        }
        self.parts.entry(part).or_default().set(value);
        Ok(())
    }

    /// Back to what the layer below has.
    pub fn clear(&mut self, part: PartId, field: PartField) {
        if let Some(p) = self.parts.get_mut(&part) {
            p.clear(field);
            if p.is_empty() {
                self.parts.remove(&part);
            }
        }
    }

    pub fn screen_label(&self) -> String {
        screen_label(&self.name, self.settings.label.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Keycode, Led};

    #[test]
    fn a_part_takes_only_its_own_fields_and_an_empty_one_is_gone() {
        let mut layer = Layer::new("_NAV", When::Key);
        let toe = PartId::from_name("PEDAL_L_TOE").unwrap();
        assert_eq!(layer.set(toe, PartValue::Ccw(Keycode("KC_A".into()))), Err("PEDAL_L_TOE has no ccw".into()));
        assert_eq!(layer.parts().count(), 0);
        layer.set(toe, PartValue::Led(Led::Off)).unwrap();
        assert_eq!(layer.get(toe, PartField::Led), Some(PartValue::Led(Led::Off)));
        layer.clear(toe, PartField::Led);
        assert_eq!(layer, Layer::new("_NAV", When::Key));
    }

    #[test]
    fn labels() {
        assert_eq!(screen_label("_SYMBOLS", None), "SYMBOLS");
        assert_eq!(screen_label("Visual Studio Code", None), "Visual S");
        assert_eq!(screen_label("_NAV", Some(&"Näv 🙂 1\n".into())), "Nv  1");
    }
}
