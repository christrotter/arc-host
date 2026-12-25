//! The keyboard's files that hold a setup: `layers.json` (and the factory's copy of it), `profiles.json` and
//! `layer-names.json`.
//!
//! Reading one gives what the model has room for. The rest stays in the file's own document: fields from another
//! version, `homeBase`, how a cell says "the layer below's". Writing goes over that document and changes only the
//! values that are different, so nothing is lost and a save changes no more than it has to.

mod apps;
mod changes;
mod edits;
mod json;
mod layers;
mod names;
mod values;

pub use apps::AppsFile;
pub use changes::{
    Change, Refused, apply, part_json, place_json, read_part, read_setting, setting_json, settle, setup_json, when_json,
};
pub use edits::{as_written, edit, not_there, rebase};
pub use layers::LayersFile;
pub(crate) use layers::cell_name;
pub use names::{names_text, read_names};
pub use values::{BASE, OFF, read_matches};

use model::{LayerField, LayerValue, Place, Problem, Settings};
use serde_json::{Map, Value};
use values::{Object, Writer};

type Fields = Map<String, Value>;

/// A file's object, if it's version 1 of its format.
fn document(file: &str, text: &[u8]) -> Result<Fields, String> {
    let value: Value = serde_json::from_slice(text).map_err(|why| format!("{file} isn't JSON: {why}"))?;
    let Value::Object(document) = value else { return Err(format!("{file} isn't an object")) };
    match document.get("version") {
        Some(version) if *version == 1 => Ok(document),
        Some(version) => Err(format!("{file} is version {version}, and this app only reads version 1")),
        None => Err(format!("{file} has no version")),
    }
}

/// A field from another version, or a typing mistake.
fn unknown(place: &Place, field: &str) -> Problem {
    Problem::new(Place::File(format!("{place}, {field}")), "this version doesn't know it")
}

/// Whether a value can stay as it's written: it says what the setup has, or it can't be read and nothing has been put in
/// its place.
fn stays<T: PartialEq>(written: Result<Option<T>, String>, now: &Option<T>, unread: impl FnOnce() -> bool) -> bool {
    match written {
        Ok(was) => was == *now,
        Err(_) => now.is_none() && unread(),
    }
}

/// Puts a value in an object, or takes it out, if it isn't what's there.
fn put<T: PartialEq>(
    fields: &mut Fields,
    name: &str,
    now: Option<T>,
    unread: impl FnOnce() -> bool,
    read: impl FnOnce(&Value) -> Result<Option<T>, String>,
    write: impl FnOnce(&T) -> Option<Value>,
) {
    if stays(fields.get(name).map_or(Ok(None), read), &now, unread) {
        return;
    }
    match now.as_ref().and_then(write) {
        Some(value) => _ = fields.insert(name.into(), value),
        None => _ = fields.remove(name),
    }
}

fn read_settings(fields: &mut Object, layer: &str, which: &[LayerField], unread: &mut Vec<Problem>) -> Settings {
    let mut settings = Settings::default();
    for field in which {
        match fields.take(field.name()).map_or(Ok(None), |value| values::read_setting(*field, value)) {
            Ok(value) => value.into_iter().for_each(|v| settings.set(v)),
            Err(why) => unread.push(Problem::new(Place::Setting(layer.into(), *field), why)),
        }
    }
    settings
}

fn write_settings(
    fields: &mut Fields,
    layer: &str,
    settings: impl IntoIterator<Item = (LayerField, Option<LayerValue>)>,
    writer: &Writer,
) {
    for (field, now) in settings {
        let unread = || writer.look.setup.is_unread(&Place::Setting(layer.into(), field));
        put(fields, field.name(), now, unread, |v| values::read_setting(field, v), |v| Some(writer.setting(v)));
    }
}
