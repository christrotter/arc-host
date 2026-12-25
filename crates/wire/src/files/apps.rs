use model::{App, Layer, LayerField, Lookup, PartField, PartId, Place, Problem, Setup, When};
use serde_json::{Value, json};

use super::json::{Style, pretty, sorted};
use super::values::{self, File, Object, Writer};
use super::{Fields, document, put, read_settings, unknown, write_settings};

const FILE: &str = "profiles.json";

/// `profiles.json`: the app layers. The file calls them profiles.
#[derive(Clone, Debug)]
pub struct AppsFile {
    document: Fields,
    style: Style,
}

/// A part's field as the file calls it.
fn name_of(field: PartField) -> &'static str {
    match field {
        PartField::Key => "keycode",
        PartField::Animation => "anim",
        other => other.name(),
    }
}

impl Default for AppsFile {
    fn default() -> Self {
        let document = Fields::from_iter([("version".into(), json!(1)), ("profiles".into(), json!({}))]);
        AppsFile { document, style: Style::Swift }
    }
}

impl AppsFile {
    /// Adds the file's layers to a setup, by name. Fails, and adds none, if the file isn't laid out as it should be.
    pub fn read(text: &[u8], setup: &mut Setup) -> Result<AppsFile, String> {
        let document = Value::Object(document(FILE, text)?);
        let mut fields = Object::new(&document)?;
        fields.take("version");
        let none = Fields::new();
        let profiles = match fields.take("profiles") {
            Some(profiles) => profiles.as_object().ok_or(format!("{FILE}: its profiles aren't an object"))?,
            None => &none,
        };
        setup.unread.extend(fields.left().map(|field| unknown(&Place::File(FILE.into()), field)));
        for (name, profile) in sorted(profiles) {
            match read_layer(name, profile, setup) {
                Ok(layer) => setup.layers.push(layer),
                Err(why) => setup.unread.push(Problem::new(Place::Layer(name.clone()), why)),
            }
        }
        let style = match pretty(&document, Style::Serde).as_bytes() == text {
            true => Style::Serde,
            false => Style::Swift,
        };
        let Value::Object(document) = document else { unreachable!("it was one") };
        Ok(AppsFile { document, style })
    }

    /// Puts a setup's app layers in, and gives the file's text. As with `layers.json`, the boards are given what it says.
    pub fn write(&mut self, look: &Lookup) -> String {
        let writer = Writer { look, file: File::Apps };
        let setup = look.setup;
        let profiles = self.document.entry("profiles").or_insert_with(|| json!({}));
        let profiles = profiles.as_object_mut().expect("read made sure");
        profiles.retain(|name, _| {
            setup.layer(name).is_some_and(|l| l.when.is_app()) || setup.is_unread(&Place::Layer(name.clone()))
        });
        for layer in &setup.layers {
            let When::App(app) = &layer.when else { continue };
            // the old host needs a match, even an empty one
            let profile = profiles.entry(&layer.name).or_insert_with(|| json!({"match": [], "slots": {}}));
            write_layer(profile.as_object_mut().expect("read made sure"), layer, app, &writer);
        }
        self.text()
    }

    pub fn text(&self) -> String {
        pretty(&Value::Object(self.document.clone()), self.style)
    }
}

fn read_layer(name: &str, profile: &Value, setup: &mut Setup) -> Result<Layer, String> {
    let mut fields = Object::new(profile)?;
    let taken = |setup: &Setup| setup.app_place.as_ref().is_some_and(|place| place.name == name);
    if setup.layer(name).is_some() || taken(setup) {
        return Err("another layer has this name".into());
    }
    let matches = fields.take("match").map_or(Err("it has no match".into()), values::read_matches)?;
    let shortcuts_url = fields.take("shortcutsUrl").and_then(Value::as_str).map(String::from);
    fields.take("actions"); // the old host's, for later. It doesn't use it either
    let mut layer = Layer::new(name, When::App(App { matches, shortcuts_url }));
    layer.settings = read_settings(&mut fields, name, LayerField::ALL, &mut setup.unread);

    let no_slots = json!({});
    let slots = fields.take("slots").unwrap_or(&no_slots).as_object().ok_or("its slots aren't an object")?;
    for (slot, value) in sorted(slots) {
        let at = Place::File(format!("layer {name}, {slot}"));
        let (Some(part), Ok(mut fields)) = (PartId::from_name(slot), Object::new(value)) else {
            setup.unread.push(Problem::new(at, "it isn't a part of the keyboard or the pedals"));
            continue;
        };
        for field in part.fields() {
            match fields.take(name_of(*field)).map_or(Ok(None), |v| values::read_part(File::Apps, part, *field, v)) {
                Ok(value) => value.into_iter().try_for_each(|v| layer.set(part, v))?,
                Err(why) => setup.unread.push(Problem::new(Place::Part(name.into(), part, *field), why)),
            }
        }
        setup.unread.extend(fields.left().map(|field| unknown(&at, field)));
    }
    setup.unread.extend(fields.left().map(|field| unknown(&Place::Layer(name.into()), field)));
    Ok(layer)
}

fn write_layer(profile: &mut Fields, layer: &Layer, App { matches, shortcuts_url }: &App, writer: &Writer) {
    let some = |list: Vec<_>| Ok(Some(list));
    put(
        profile,
        "match",
        Some(matches.clone()),
        || false,
        |v| values::read_matches(v).and_then(some),
        |m| Some(values::write_matches(m)),
    );
    put(profile, "shortcutsUrl", shortcuts_url.clone(), || true, |v| values::text(v).map(Some), |url| Some(json!(url)));
    let settings = LayerField::ALL.iter().map(|f| (*f, layer.settings.get(*f)));
    write_settings(profile, &layer.name, settings, writer);

    if layer.parts().next().is_none() && !profile.contains_key("slots") {
        return;
    }
    let slots = profile.entry("slots").or_insert_with(|| json!({})).as_object_mut().expect("read made sure");
    for part in PartId::all() {
        let old = slots.get(part.name()).and_then(Value::as_object);
        let mut new = old.cloned().unwrap_or_default();
        for field in part.fields() {
            let unread = || writer.look.setup.is_unread(&Place::Part(layer.name.clone(), part, *field));
            let read = |v: &Value| values::read_part(File::Apps, part, *field, v);
            put(&mut new, name_of(*field), layer.get(part, *field), unread, read, |v| writer.part(part, v));
        }
        match old {
            Some(old) if *old == new => {}
            // the old host doesn't take a slot with nothing in it
            Some(_) if new.is_empty() => _ = slots.remove(part.name()),
            None if new.is_empty() => {}
            _ => _ = slots.insert(part.name().into(), new.into()),
        }
    }
}
