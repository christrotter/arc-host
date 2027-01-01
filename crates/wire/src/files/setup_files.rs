//! A setup as a keyboard with firmware 6.0 keeps it (`layer_files`). Every layer's file is written and read the same way.
//! As with the older files, what this version doesn't know stays in the file.

use std::collections::BTreeMap;

use model::{
    AppPlace, Colour, Hs, KeyboardValue, Layer, LayerField, LayerValue, Led, Lookup, Names, Os, PartField, PartId,
    PartKind, PartValue, Place, Problem, Recorded, Setup, When,
};
use serde_json::{Value, json};

use super::apps::{read_parts, write_parts};
use super::changes::{read_template, read_when, template_json, when_json};
use super::layers::{read_section, write_section};
use super::values::{self, File, Object, Writer};
use super::{Fields, document, read_settings, unknown, wled_address, write_settings};
use crate::ident::Product;
use crate::keycodes::keycode_section;
use crate::layer_cells::layer_cells;
use crate::layer_files::{FileKind, Files, KEYCODES, MAX_FILES, SETUP, file, layer_file, list, parts};
use crate::numbers::Built;

/// Which trackballs are recorded, if it's only one of them.
const RECORD: &str = "recordMotion";

/// The files' JSON.
#[derive(Clone, Debug)]
pub struct SetupFiles {
    setup: Fields,
    keycodes: Fields,
    /// by the layer's name
    layers: BTreeMap<String, Fields>,
    /// layers that this version can't read, as they are
    unread: Files,
}

const PARTS: &str = "parts";
const SETTINGS: &str = "settings";

fn empty() -> Fields {
    Fields::from_iter([("version".into(), json!(1))])
}

impl Default for SetupFiles {
    fn default() -> Self {
        SetupFiles { setup: empty(), keycodes: empty(), layers: BTreeMap::new(), unread: Files::new() }
    }
}

/// The names of the layers that a file `setup` lists.
pub fn layers_in(setup: &[u8]) -> Result<Vec<String>, String> {
    let (_, _, json) = parts(FileKind::Setup, setup).map_err(|why| format!("{SETUP}: {why}"))?;
    names_in(&document(SETUP, json)?)
}

fn names_in(setup: &Fields) -> Result<Vec<String>, String> {
    let names = setup.get("layers").and_then(Value::as_array).ok_or("setup has no list of layers")?;
    names.iter().map(values::text).collect()
}

impl SetupFiles {
    /// A layer whose file isn't there or can't be read isn't in the setup, and is among what's unread.
    pub fn read(files: &Files) -> Result<(SetupFiles, Setup), String> {
        let json = |name: &str, kind: FileKind| -> Result<&[u8], String> {
            let bytes = files.get(name).ok_or_else(|| format!("there's no {name}"))?;
            Ok(parts(kind, bytes).map_err(|why| format!("{name}: {why}"))?.2)
        };
        let mut out = SetupFiles { setup: document(SETUP, json(SETUP, FileKind::Setup)?)?, ..Default::default() };
        let mut setup = Setup::default();
        for name in names_in(&out.setup)? {
            let file = layer_file(&name);
            match json(&file, FileKind::Layer).and_then(|json| document(&file, json)) {
                Ok(layer) => _ = out.layers.insert(name, layer),
                Err(why) => {
                    out.unread.extend(files.get(&file).map(|bytes| (file, bytes.clone())));
                    setup.unread.push(Problem::new(Place::Layer(name), why));
                }
            }
        }
        match json(KEYCODES, FileKind::Keycodes) {
            Ok(json) => out.keycodes = document(KEYCODES, json)?,
            Err(why) => setup.unread.push(Problem::new(Place::File(KEYCODES.into()), why)),
        }
        out.read_into(setup).map(|setup| (out, setup))
    }

    /// All of it as one text, for a backup.
    pub fn json(&self) -> Value {
        json!({"version": 1, "setup": self.setup, "keycodes": self.keycodes, "layers": self.layers})
    }

    /// Which trackballs are recorded, while the keyboard records.
    pub fn recorded(&self) -> Recorded {
        self.setup.get(RECORD).and_then(|balls| values::recorded(balls).ok()).unwrap_or(Recorded::BOTH)
    }

    /// The other way.
    pub fn read_json(text: &[u8]) -> Result<Setup, String> {
        let mut all = document("the setup", text)?;
        let mut take = |name: &str| match all.remove(name) {
            Some(Value::Object(fields)) => Ok(fields),
            _ => Err(format!("it has no {name}")),
        };
        let (setup, keycodes) = (take("setup")?, take("keycodes")?);
        let layers = take("layers")?.into_iter().map(|(name, layer)| match layer {
            Value::Object(fields) => Ok((name, fields)),
            _ => Err(format!("{name} isn't a layer")),
        });
        let layers = layers.collect::<Result<_, _>>()?;
        SetupFiles { setup, keycodes, layers, unread: Files::new() }.read_into(Setup::default())
    }

    fn read_into(&self, mut setup: Setup) -> Result<Setup, String> {
        let document = Value::Object(self.setup.clone());
        let mut fields = Object::new(&document)?;
        fields.take("version");
        fields.take("layers");
        setup.template = fields.take("template").map(read_template).transpose()?;
        if let Some(place) = fields.take("appPlace") {
            let mut fields = Object::new(place)?;
            let name = values::text(fields.take("name").ok_or("the app layers' place has no name")?)?;
            let which = [LayerField::Label, LayerField::Colour];
            let settings = read_settings(&mut fields, &name, &which, &mut setup.unread);
            setup.unread.extend(fields.left().map(|field| unknown(&Place::Layer(name.clone()), field)));
            setup.app_place = Some(AppPlace { name, label: settings.label, colour: settings.colour });
        }
        setup.keyboard.wled = fields.take("wled").and_then(Value::as_str).and_then(|typed| wled_address(typed).ok());
        // it only counts while the keyboard records, which its memory says
        fields.take(RECORD);
        setup.unread.extend(fields.left().map(|field| unknown(&Place::File(SETUP.into()), field)));

        let document = Value::Object(self.keycodes.clone());
        let mut fields = Object::new(&document)?;
        fields.take("version");
        setup.keycodes = read_section(fields.take("keycodes"), Place::Keycode, values::read_named, &mut setup.unread)?;
        setup.animations =
            read_section(fields.take("animations"), Place::Animation, values::read_preset, &mut setup.unread)?;
        setup.unread.extend(fields.left().map(|field| unknown(&Place::File(KEYCODES.into()), field)));

        for name in names_in(&self.setup)? {
            let Some(layer) = self.layers.get(&name) else { continue };
            match read_layer(&name, layer, &mut setup.unread) {
                Ok(layer) => setup.layers.push(layer),
                Err(why) => setup.unread.push(Problem::new(Place::Layer(name), why)),
            }
        }
        Ok(setup)
    }

    /// Puts a setup in, and gives its files as this keyboard takes them. What it can't use is left out of the numbers.
    pub fn write(&mut self, look: &Lookup) -> Built<Files> {
        let (setup, writer) = (look.setup, Writer { look, file: File::Api });
        let mut problems = look.problems.clone();
        let (mut files, id) = (Files::new(), look.board.layout_id);
        let text = |fields: &Fields| Value::Object(fields.clone()).to_string();

        self.write_setup(look, &writer);
        self.write_keycodes(setup, &writer);
        self.layers.retain(|name, _| setup.layer(name).is_some());
        for layer in &setup.layers {
            let fields = self.layers.entry(layer.name.clone()).or_insert_with(empty);
            write_layer(fields, layer, &writer);
            let Built { made: cells, problems: theirs } = layer_cells(Product::Keyboard, look, layer);
            problems.extend(theirs);
            let bytes = file(FileKind::Layer, id, cells.as_flattened(), &text(fields));
            files.insert(layer_file(&layer.name), bytes);
        }
        for known in look.board.layers.iter().filter(|known| !known.is_app_place && setup.layer(&known.name).is_none())
        {
            let why = "the keyboard has it and this setup doesn't, so it stays as its firmware has it";
            problems.push(Problem::new(Place::Layer(known.name.clone()), why));
        }
        let section = keycode_section(look, None, &mut problems);
        files.insert(KEYCODES.into(), file(FileKind::Keycodes, id, &section, &text(&self.keycodes)));
        let is_unread = |file: &String| {
            setup.unread.iter().any(|problem| match &problem.at {
                Place::Layer(name) => layer_file(name) == *file,
                _ => false,
            })
        };
        let unread = self.unread.iter().filter(|(file, _)| is_unread(file));
        files.extend(unread.map(|(file, bytes)| (file.clone(), bytes.clone())));
        // the app layers come last: only the computer looks for those
        let mut names: Vec<&String> = files.keys().collect();
        let own: Vec<_> = look.board.layers.iter().map(|known| layer_file(&known.name)).collect();
        names.sort_by_key(|name| **name != KEYCODES && !own.contains(name));
        // its numbers are the other files' crcs, which are the same on any keyboard
        let list = list(names.into_iter().take(MAX_FILES).map(|name| (name.as_str(), &files[name][..])));
        files.insert(SETUP.into(), file(FileKind::Setup, 0, &list, &text(&self.setup)));
        Built { made: files, problems }
    }

    fn write_setup(&mut self, look: &Lookup, writer: &Writer) {
        let (setup, document) = (look.setup, &mut self.setup);
        let mut names: Vec<&str> = setup.layers.iter().map(|layer| layer.name.as_str()).collect();
        // one that couldn't be read isn't forgotten
        let old = names_in(document).unwrap_or_default();
        names.extend(
            old.iter()
                .map(String::as_str)
                .filter(|name| setup.layer(name).is_none() && setup.is_unread(&Place::Layer(name.to_string()))),
        );
        document.insert("layers".into(), json!(names));
        let mut set = |name: &str, value: Option<Value>| match value {
            Some(value) => _ = document.insert(name.into(), value),
            None => _ = document.remove(name),
        };
        set("template", setup.template.as_ref().map(template_json));
        set("wled", setup.keyboard.wled.as_ref().map(|address| json!(address)));
        let one = setup.keyboard.record_motion.filter(|balls| balls.is_on() && *balls != Recorded::BOTH);
        set(RECORD, one.map(|balls| values::write_keyboard(&KeyboardValue::RecordMotion(balls))));
        if let Some(AppPlace { name, label, colour }) = &setup.app_place {
            let place = document.entry("appPlace").or_insert_with(|| json!({}));
            if !place.is_object() {
                *place = json!({});
            }
            let fields = place.as_object_mut().expect("it is one now");
            fields.insert("name".into(), json!(name));
            let settings = [
                (LayerField::Label, label.clone().map(LayerValue::Label)),
                (LayerField::Colour, colour.clone().map(LayerValue::Colour)),
            ];
            write_settings(fields, name, settings, writer);
        }
    }

    fn write_keycodes(&mut self, setup: &Setup, writer: &Writer) {
        let keycode = |name: &str| setup.is_unread(&Place::Keycode(name.into()));
        let animation = |name: &str| setup.is_unread(&Place::Animation(name.into()));
        let document = &mut self.keycodes;
        write_section(document, "keycodes", &setup.keycodes, keycode, values::read_named, |named| writer.named(named));
        let preset = |preset: &_| writer.preset(preset);
        write_section(document, "animations", &setup.animations, animation, values::read_preset, preset);
    }
}

fn read_layer(name: &str, layer: &Fields, unread: &mut Vec<Problem>) -> Result<Layer, String> {
    let document = Value::Object(layer.clone());
    let mut fields = Object::new(&document)?;
    fields.take("version");
    if fields.take("name").and_then(Value::as_str) != Some(name) {
        return Err("it's another layer's file".into());
    }
    let when = match fields.take("when") {
        Some(Value::String(when)) => match when.as_str() {
            "always" => When::Always,
            "key" => When::Key,
            "trackball" => When::Trackball,
            other => return Err(format!("this version doesn't know when {other} is")),
        },
        Some(when) => read_when(when)?,
        None => return Err("it doesn't say when it's on".into()),
    };
    let mut layer = Layer::new(name, when);
    let nothing = json!({});
    if let Some(settings) = fields.take(SETTINGS) {
        let mut fields = Object::new(settings)?;
        layer.settings = read_settings(&mut fields, name, LayerField::ALL, unread);
        unread.extend(fields.left().map(|field| unknown(&Place::Layer(name.into()), field)));
    }
    let parts = fields.take(PARTS).unwrap_or(&nothing).as_object().ok_or("its parts aren't an object")?;
    read_parts(File::Api, parts, &mut layer, unread)?;
    unread.extend(fields.left().map(|field| unknown(&Place::Layer(name.into()), field)));
    Ok(layer)
}

fn write_layer(fields: &mut Fields, layer: &Layer, writer: &Writer) {
    fields.insert("name".into(), json!(layer.name));
    let when = when_json(&layer.when);
    if fields.get("when") != Some(&when) {
        fields.insert("when".into(), when);
    }
    let mut within = |name: &str, write: &dyn Fn(&mut Fields)| {
        let inner = fields.entry(name).or_insert_with(|| json!({}));
        write(inner.as_object_mut().expect("read made sure"));
    };
    within(SETTINGS, &|settings| {
        let all = LayerField::ALL.iter().map(|field| (*field, layer.settings.get(*field)));
        write_settings(settings, &layer.name, all, writer);
    });
    within(PARTS, &|parts| write_parts(parts, layer, writer));
}

/// A setup from the files of firmware before 6.0, or from its template of any version, where a colour with the numbers 0, 0
/// means the base effect, by whatever name. It's white in the files of 6.0, so those leds get the base effect by its own
/// name and look as they did.
pub fn with_real_colours(setup: Setup, names: &Names, os: Os) -> Setup {
    change_whites(setup, names, os, &Led::Base)
}

/// The other way, for a template: its whites get the numbers that the firmware shows as white.
pub fn with_white_as_numbers(setup: Setup, names: &Names, os: Os) -> Setup {
    change_whites(setup, names, os, &Led::Colour(Colour::Hs(Hs(1, 0))))
}

/// Gives the leds whose colour has the numbers 0, 0 something else. On an app layer's encoder and on the pedals that has
/// always been white.
fn change_whites(mut setup: Setup, names: &Names, os: Os, to: &Led) -> Setup {
    let (board, looked) = (Default::default(), setup.clone());
    let look = Lookup::new(&looked, names, &board, os);
    let is_white = |led: &Led| matches!(led, Led::Colour(name @ Colour::Named(_)) if look.colour(name) == Ok(Hs(0, 0)));
    for layer in &mut setup.layers {
        let is_app = layer.when.is_app();
        for part in PartId::all() {
            let is_real = match part.kind() {
                PartKind::Pedal => true,
                PartKind::Encoder => is_app,
                PartKind::Key | PartKind::Panel => false,
            };
            for field in [PartField::Led, PartField::CcwLed, PartField::CwLed] {
                let new = match layer.get(part, field) {
                    Some(PartValue::Led(led)) if !is_real && is_white(&led) => PartValue::Led(to.clone()),
                    Some(PartValue::CcwLed(led)) if !is_real && is_white(&led) => PartValue::CcwLed(to.clone()),
                    Some(PartValue::CwLed(led)) if !is_real && is_white(&led) => PartValue::CwLed(to.clone()),
                    _ => continue,
                };
                layer.set(part, new).expect("it had one there");
            }
        }
    }
    setup
}
