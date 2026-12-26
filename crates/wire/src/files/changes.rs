//! A setup as the app gets it, and a save as the app sends it: a list of what changed, each thing by itself. The save
//! goes over what the keyboard has now, so nothing merges whole files. A thing that's no longer as it was when the edit
//! began was changed on another computer too, and then the save is turned down with what's there now.
//!
//! The values are the ones in `profiles.json`, but with every name as it is and a word for a led that's off or shows the
//! base effect, on any kind of layer.

use model::{
    App, AppPlace, KeyboardField, KeyboardSettings, KeyboardValue, Layer, LayerField, LayerValue, Lookup, NamedKeycode,
    PartField, PartId, PartValue, Place, Problem, Settings, Setup, Template, When, is_keycode_name,
};
use serde_json::{Map, Value, json};

use super::values::{self, File, Object, Writer};

pub(super) type Result<T, E = String> = std::result::Result<T, E>;

/// One thing that a save changes: a field of a part, a layer's own field, when an app layer is on, a whole app layer, a
/// named keycode, an animation, one of the keyboard's own settings, or which template it's all made from.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub at: Place,
    /// what was there when the edit began, as [`setup_json`] has it. `None` for nothing
    pub was: Option<Value>,
    pub now: Option<Value>,
}

/// Why a change can't go in.
#[derive(Clone, Debug, PartialEq)]
pub enum Refused {
    /// another computer changed it after the edit began. This is what's there now
    Changed(Option<Value>),
    Wrong(String),
}

/// A place as `{"layer": "_NAV", "part": "R_R1_C4", "field": "key"}`. Without a part it's the layer's own field, and
/// without a field the whole layer. The others are `{"keycode": …}`, `{"animation": …}`, `{"keyboard": "term"}` and
/// `{"template": true}`.
pub fn place_json(place: &Place) -> Value {
    match place {
        Place::Keycode(name) => json!({"keycode": name}),
        Place::Animation(name) => json!({"animation": name}),
        Place::Layer(name) => json!({"layer": name}),
        Place::When(name) => json!({"layer": name, "field": WHEN}),
        Place::Setting(name, field) => json!({"layer": name, "field": field.name()}),
        Place::Part(name, part, field) => json!({"layer": name, "part": part.name(), "field": field.name()}),
        Place::Keyboard(field) => json!({"keyboard": field.name()}),
        Place::Template => json!({"template": true}),
        Place::File(what) => json!({"file": what}),
    }
}

const WHEN: &str = "when";

pub(super) fn read_place(fields: &mut Object) -> Result<Place> {
    if let Some(field) = fields.take("keyboard") {
        let field = values::text(field)?;
        let known = KeyboardField::from_name(&field).ok_or_else(|| format!("the keyboard has no setting {field}"));
        return known.map(Place::Keyboard);
    }
    if fields.take("template").is_some() {
        return Ok(Place::Template);
    }
    let mut text = |name: &str| fields.take(name).map(values::text).transpose();
    let (keycode, animation, layer, part, field) =
        (text("keycode")?, text("animation")?, text("layer")?, text("part")?, text("field")?);
    match (keycode, animation, layer, part, field) {
        (Some(name), None, None, None, None) => Ok(Place::Keycode(name)),
        (None, Some(name), None, None, None) => Ok(Place::Animation(name)),
        (None, None, Some(name), None, None) => Ok(Place::Layer(name)),
        (None, None, Some(name), None, Some(field)) if field == WHEN => Ok(Place::When(name)),
        (None, None, Some(name), None, Some(field)) => Ok(Place::Setting(name, setting_of(&field)?)),
        (None, None, Some(name), Some(part), Some(field)) => Ok(Place::Part(name, part_of(&part)?, field_of(&field)?)),
        _ => Err("a change is about a keycode, an animation or a layer, and maybe its part and field".into()),
    }
}

fn part_of(name: &str) -> Result<PartId> {
    PartId::from_name(name).ok_or_else(|| format!("the keyboard and the pedals have no {name}"))
}

fn field_of(name: &str) -> Result<PartField> {
    PartField::from_name(name).ok_or_else(|| format!("a part has no {name}"))
}

fn setting_of(name: &str) -> Result<LayerField> {
    LayerField::from_name(name).ok_or_else(|| format!("a layer has no {name}"))
}

impl Change {
    /// From `{"layer": …, "part": …, "field": …, "was": …, "now": …}`. Without `was` or `now`, or with null, it's nothing.
    pub fn read(value: &Value) -> Result<Change> {
        let mut fields = Object::new(value)?;
        let mut some = |name: &str| fields.take(name).filter(|value| !value.is_null()).cloned();
        let (was, now) = (some("was"), some("now"));
        let at = read_place(&mut fields)?;
        match fields.left().next() {
            Some(other) => Err(format!("a change has no {other}")),
            None => Ok(Change { at, was, now }),
        }
    }

    pub fn json(&self) -> Value {
        let mut out = place_json(&self.at);
        let fields = out.as_object_mut().expect("a place is an object");
        fields.insert("was".into(), json!(self.was));
        fields.insert("now".into(), json!(self.now));
        out
    }
}

/// Only an app layer's: the others follow from the firmware and the keys.
pub(super) fn read_when(value: &Value) -> Result<When> {
    let mut fields = Object::new(value).map_err(|_| "only an app layer can be added, removed or matched")?;
    let matches = fields.take("match").map_or(Err("it has no match".into()), values::read_matches)?;
    let shortcuts_url = fields.take("shortcutsUrl").map(values::text).transpose()?;
    match fields.left().next() {
        Some(other) => Err(format!("a layer's when has no {other}")),
        None => Ok(When::App(App { matches, shortcuts_url })),
    }
}

fn settings_json(writer: &Writer, settings: &Settings) -> Value {
    settings
        .values()
        .map(|value| (value.field().name().to_string(), writer.setting(&value)))
        .collect::<Map<_, _>>()
        .into()
}

/// Everything that a keyboard's own settings say, as [`setup_json`] has it.
pub fn keyboard_json(settings: &KeyboardSettings) -> Value {
    let one = |value: KeyboardValue| (value.field().name().to_string(), values::write_keyboard(&value));
    settings.values().map(one).collect::<Map<_, _>>().into()
}

/// The other way. What can't be read is left out.
pub fn read_keyboard_json(settings: &Value) -> KeyboardSettings {
    let mut out = KeyboardSettings::default();
    for field in KeyboardField::ALL {
        let value = settings.get(field.name()).and_then(|value| values::read_keyboard(*field, value).ok().flatten());
        value.into_iter().for_each(|value| out.set(value));
    }
    out
}

pub(super) fn template_json(Template { id, version }: &Template) -> Value {
    json!({"id": id, "version": version})
}

pub(super) fn read_template(value: &Value) -> Result<Template> {
    let mut fields = Object::new(value)?;
    let mut need = |name: &str| values::text(fields.take(name).ok_or_else(|| format!("it has no {name}"))?);
    Ok(Template { id: need("id")?, version: need("version")? })
}

pub(super) fn layer_json(writer: &Writer, layer: &Layer) -> Value {
    let mut parts = Map::new();
    for (id, part) in layer.parts() {
        let fields = part.values().map(|value| {
            let written = writer.part(id, &value).expect("every value can be written for the app");
            (value.field().name().to_string(), written)
        });
        parts.insert(id.name().into(), fields.collect::<Map<_, _>>().into());
    }
    json!({"when": when_json(&layer.when), "settings": settings_json(writer, &layer.settings), "parts": parts})
}

fn read_layer(name: &str, value: &Value) -> Result<Layer> {
    let nothing = json!({});
    let mut fields = Object::new(value)?;
    let when = fields.take("when").ok_or("it doesn't say when it's on")?;
    let mut layer = Layer::new(name, read_when(when)?);
    let mut all =
        |name: &str| fields.take(name).unwrap_or(&nothing).as_object().ok_or(format!("{name} isn't an object"));
    let (settings, parts) = (all("settings")?, all("parts")?);
    for (field, value) in settings {
        values::read_setting(setting_of(field)?, value)?.into_iter().for_each(|value| layer.settings.set(value));
    }
    for (part, fields) in parts {
        let part = part_of(part)?;
        for (field, value) in fields.as_object().ok_or_else(|| format!("{part} isn't an object"))? {
            let value = values::read_part(File::Api, part, field_of(field)?, value)?;
            value.into_iter().try_for_each(|value| layer.set(part, value))?;
        }
    }
    match fields.left().next() {
        Some(other) => Err(format!("a layer has no {other}")),
        None => Ok(layer),
    }
}

/// Everything that's set, for the app. The layers are in the keyboard's order, and then the apps' by name.
pub fn setup_json(look: &Lookup) -> Value {
    let (setup, writer) = (look.setup, Writer { look, file: File::Api });
    let place = |layer: &&Layer| (look.board.layer(&layer.name).unwrap_or(u8::MAX), layer.name.clone());
    let mut layers: Vec<&Layer> = setup.layers.iter().collect();
    layers.sort_by_key(place);
    let layer = |layer: &&Layer| {
        let mut out = layer_json(&writer, layer);
        out["name"] = json!(layer.name);
        out
    };
    let app_place = setup.app_place.as_ref().map(|place| {
        let AppPlace { name, .. } = place;
        json!({"name": name, "settings": settings_json(&writer, &settings_of(place))})
    });
    let keycodes: Map<_, _> = setup.keycodes.iter().map(|(name, named)| (name.clone(), writer.named(named))).collect();
    let animations: Map<_, _> = setup.animations.iter().map(|(name, of)| (name.clone(), writer.preset(of))).collect();
    json!({
        "layers": layers.iter().map(layer).collect::<Vec<_>>(),
        "appPlace": app_place,
        "keycodes": keycodes,
        "animations": animations,
        "keyboard": keyboard_json(&setup.keyboard),
        "template": setup.template.as_ref().map(template_json),
    })
}

fn settings_of(AppPlace { label, colour, .. }: &AppPlace) -> Settings {
    Settings { label: label.clone(), colour: colour.clone(), ..Default::default() }
}

/// An app layer, which the app can add, remove and match. The keyboard's own layers are what they are.
fn app_layer<'a>(setup: &'a Setup, name: &str) -> Result<Option<&'a Layer>> {
    let layer = setup.layer(name);
    let is_place = setup.app_place.as_ref().is_some_and(|place| place.name == name);
    if is_place || layer.is_some_and(|layer| !layer.when.is_app()) {
        return Err(format!("{name} is one of the keyboard's own layers"));
    }
    Ok(layer)
}

/// What's there now.
pub(super) fn value_at(writer: &Writer, setup: &Setup, at: &Place) -> Result<Option<Value>> {
    let layer = |name: &str| setup.layer(name).ok_or_else(|| format!("there's no layer {name}"));
    Ok(match at {
        Place::Keycode(name) => setup.keycodes.get(name).map(|named| writer.named(named)),
        Place::Animation(name) => setup.animations.get(name).map(|preset| writer.preset(preset)),
        Place::Layer(name) => app_layer(setup, name)?.map(|layer| layer_json(writer, layer)),
        Place::When(name) => app_layer(setup, name)?.map(|layer| when_json(&layer.when)),
        Place::Setting(name, field) => {
            let settings = match setup.app_place.as_ref().filter(|place| place.name == *name) {
                Some(place) => settings_of(place),
                None => layer(name)?.settings.clone(),
            };
            settings.get(*field).map(|value| writer.setting(&value))
        }
        Place::Part(name, part, field) => layer(name)?.get(*part, *field).and_then(|value| writer.part(*part, &value)),
        Place::Keyboard(field) => setup.keyboard.get(*field).as_ref().map(values::write_keyboard),
        Place::Template => setup.template.as_ref().map(template_json),
        Place::File(what) => return Err(format!("{what} can't be changed by itself")),
    })
}

pub(super) fn put(setup: &mut Setup, at: &Place, now: Option<&Value>) -> Result<()> {
    fn entry<T>(now: Option<&Value>, read: fn(&Value) -> values::Entry<'_, T>) -> Result<Option<T>> {
        let Some((value, left)) = now.map(read).transpose()? else { return Ok(None) };
        left.first().map_or(Ok(Some(value)), |field| Err(format!("this version doesn't know {field}")))
    }
    match at {
        Place::Keycode(name) => match entry(now, values::read_named)? {
            Some(_) if !is_keycode_name(name) && !setup.keycodes.contains_key(name) => {
                return Err("a keycode's name is a letter, then letters, digits or _, up to 24".into());
            }
            Some(named) => _ = setup.keycodes.insert(name.clone(), named),
            None => _ = setup.keycodes.remove(name),
        },
        Place::Animation(name) if name.trim().is_empty() => return Err("an animation needs a name".into()),
        Place::Animation(name) => match entry(now, values::read_preset)? {
            Some(preset) => _ = setup.animations.insert(name.clone(), preset),
            None => _ = setup.animations.remove(name),
        },
        Place::Layer(name) if name.trim().is_empty() => return Err("an app layer needs a name".into()),
        Place::Layer(name) => {
            let layer = now.map(|value| read_layer(name, value)).transpose()?;
            setup.layers.retain(|layer| layer.name != *name);
            setup.layers.extend(layer);
        }
        Place::When(name) => {
            let layer = setup.layer_mut(name).ok_or_else(|| format!("there's no layer {name}"))?;
            layer.when = read_when(now.ok_or("an app layer needs a when")?)?;
        }
        Place::Setting(name, field) => {
            let value = now.map(|value| values::read_setting(*field, value)).transpose()?.flatten();
            if let Some(place) = setup.app_place.as_mut().filter(|place| place.name == *name) {
                match (field, value) {
                    (LayerField::Label, None) => place.label = None,
                    (LayerField::Label, Some(LayerValue::Label(label))) => place.label = Some(label),
                    (LayerField::Colour, None) => place.colour = None,
                    (LayerField::Colour, Some(LayerValue::Colour(colour))) => place.colour = Some(colour),
                    _ => return Err(format!("{name} has only a label and a colour: each app layer has its own rest")),
                }
                return Ok(());
            }
            let layer = setup.layer_mut(name).ok_or_else(|| format!("there's no layer {name}"))?;
            match value {
                Some(value) => layer.settings.set(value),
                None => layer.settings.clear(*field),
            }
        }
        Place::Part(name, part, field) => {
            let layer = setup.layer_mut(name).ok_or_else(|| format!("there's no layer {name}"))?;
            if !part.fields().contains(field) {
                return Err(format!("{part} has no {}", field.name()));
            }
            match now.map(|value| values::read_part(File::Api, *part, *field, value)).transpose()?.flatten() {
                Some(value) => layer.set(*part, value)?,
                None => layer.clear(*part, *field),
            }
        }
        Place::Keyboard(field) => match now.map(|value| values::read_keyboard(*field, value)).transpose()?.flatten() {
            Some(value) => setup.keyboard.set(value),
            None => setup.keyboard.clear(*field),
        },
        Place::Template => {
            setup.template = Some(read_template(now.ok_or("a setup needs a template")?)?);
        }
        Place::File(what) => return Err(format!("{what} can't be changed by itself")),
    }
    Ok(())
}

/// Puts a save's changes in the keyboard's setup. If one can't go in, none do.
pub fn apply(look: &Lookup, changes: &[Change]) -> Result<Setup, Vec<(Place, Refused)>> {
    let (setup, refused) = settle(look, changes);
    if refused.is_empty() { Ok(setup) } else { Err(refused) }
}

/// Puts the changes in that can go in, and says why the others can't.
pub fn settle(look: &Lookup, changes: &[Change]) -> (Setup, Vec<(Place, Refused)>) {
    settle_in(look.setup.clone(), &Writer { look, file: File::Api }, changes)
}

pub(super) fn settle_in(mut setup: Setup, writer: &Writer, changes: &[Change]) -> (Setup, Vec<(Place, Refused)>) {
    let mut refused = Vec::new();
    for Change { at, was, now } in changes {
        let mut take = || {
            let there = value_at(writer, &setup, at).map_err(Refused::Wrong)?;
            // it can be there already: saved twice, or the same on both computers
            if there != *was && there != *now {
                return Err(Refused::Changed(there));
            }
            put(&mut setup, at, now.as_ref()).map_err(Refused::Wrong)?;
            // something that couldn't be read has been replaced now, or taken out
            setup.unread.retain(|Problem { at: unread, .. }| unread != at);
            Ok(())
        };
        refused.extend(take().err().map(|why| (at.clone(), why)));
    }
    (setup, refused)
}

/// A value of a part's as [`setup_json`] has it.
pub fn part_json(look: &Lookup, part: PartId, value: &PartValue) -> Value {
    Writer { look, file: File::Api }.part(part, value).expect("every value can be written for the app")
}

/// A layer's own value as [`setup_json`] has it.
pub fn setting_json(look: &Lookup, value: &LayerValue) -> Value {
    Writer { look, file: File::Api }.setting(value)
}

/// A named keycode as [`setup_json`] has it.
pub fn named_json(look: &Lookup, named: &NamedKeycode) -> Value {
    Writer { look, file: File::Api }.named(named)
}

pub fn read_named_keycode(value: &Value) -> Result<NamedKeycode> {
    values::read_named(value).map(|(named, _)| named)
}

/// A value as [`setup_json`] has it, or the layer below's.
pub fn read_part(part: PartId, field: PartField, value: &Value) -> Result<Option<PartValue>> {
    values::read_part(File::Api, part, field, value)
}

pub fn read_setting(field: LayerField, value: &Value) -> Result<Option<LayerValue>> {
    values::read_setting(field, value)
}

/// When a layer is on, as [`setup_json`] has it.
pub fn when_json(when: &When) -> Value {
    match when {
        When::Always => json!("always"),
        When::Key => json!("key"),
        When::Trackball => json!("trackball"),
        When::App(App { matches, shortcuts_url }) => {
            let mut out = Map::from_iter([("match".into(), values::write_matches(matches))]);
            out.extend(shortcuts_url.iter().map(|url| ("shortcutsUrl".into(), json!(url))));
            out.into()
        }
    }
}
