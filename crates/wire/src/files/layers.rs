use std::collections::BTreeMap;

use model::{
    AppPlace, FIRST_DPAD, Layer, LayerField, LayerValue, Lookup, PartField, PartId, PartKind, Place, Problem, Setup,
    TRACKBALL_LAYER, Template, When,
};
use serde_json::{Value, json};

use super::json::{field, line, sorted};
use super::values::{self, Entry, File, Object, SAME, SAME_KEY, Writer};
use super::{Fields, document, read_settings, stays, unknown, write_settings};
use crate::numbers::Field;
use crate::packet::crc32;

const FILE: &str = "layers.json";

/// `layers.json`: every layer but the apps', the named keycodes and the animations. `layers-factory.json`, what the
/// firmware was built from, is the same.
#[derive(Clone, Debug)]
pub struct LayersFile {
    document: Fields,
    /// of the text it was read from or last written as: `layers.bin` has it, to say which file it was made from
    pub crc: u32,
}

/// Some of a layer's cells: a list of rows, where each cell is one field of one part.
struct Rows {
    name: &'static str,
    lengths: &'static [usize],
    /// whether every layer has to have it. Without one of the others, its cells are the layer below's
    needed: bool,
    /// what the cell at this place is, counting through the rows
    at: fn(usize) -> (PartKind, usize, PartField),
}

/// All of them, in the file's order.
#[rustfmt::skip]
const ROWS: [Rows; 15] = {
    use PartField::*;
    use PartKind::{Encoder, Panel, Pedal};
    const KEYS: &[usize] = &[12, 12, 12, 12, 10, 6, 10];
    const LEDS: &[usize] = &[12, 12, 12, 12, 10];
    const FEET: &[usize] = &[4, 4];
    [
        Rows { name: "keys", lengths: KEYS, needed: true, at: |i| (PartKind::Key, i, Key) },
        Rows { name: "leds", lengths: LEDS, needed: true, at: |i| (PartKind::Key, i, Led) },
        Rows { name: "dpad", lengths: &[4, 4], needed: true, at: |i| (PartKind::Key, dpad_key(i), Led) },
        Rows { name: "encoders", lengths: &[2; 6], needed: true, at: |i| (Encoder, i / 2, [Ccw, Cw][i % 2]) },
        Rows { name: "encoderLeds", lengths: &[3; 6], needed: false, at: |i| (Encoder, i / 3, [Led, CcwLed, CwLed][i % 3]) },
        Rows { name: "pedalKeys", lengths: FEET, needed: false, at: |i| (Pedal, i, Key) },
        Rows { name: "pedalLeds", lengths: FEET, needed: false, at: |i| (Pedal, i, Led) },
        Rows { name: "panelLeds", lengths: &[2, 2], needed: false, at: |i| (Panel, i, Led) },
        Rows { name: "ledAnims", lengths: LEDS, needed: false, at: |i| (PartKind::Key, i, Animation) },
        Rows { name: "dpadAnims", lengths: &[4, 4], needed: false, at: |i| (PartKind::Key, dpad_key(i), Animation) },
        Rows { name: "encoderAnims", lengths: &[6], needed: false, at: |i| (Encoder, i, Animation) },
        Rows { name: "encoderTurns", lengths: &[6], needed: false, at: |i| (Encoder, i, Turn) },
        Rows { name: "pedalAnims", lengths: FEET, needed: false, at: |i| (Pedal, i, Animation) },
        Rows { name: "haptics", lengths: KEYS, needed: false, at: |i| (PartKind::Key, i, Haptic) },
        Rows { name: "encoderHaptics", lengths: &[2; 6], needed: false, at: |i| (Encoder, i / 2, [CcwHaptic, CwHaptic][i % 2]) },
    ]
};

/// A dpad's leds go up, left, down, right. Its keys go up, right, down, left, press.
fn dpad_key(led: usize) -> usize {
    FIRST_DPAD + led / 4 * 5 + [0, 3, 2, 1][led % 4]
}

impl Rows {
    fn cells(&self) -> impl Iterator<Item = (PartId, PartField)> {
        (0..self.lengths.iter().sum()).map(|i| {
            let (kind, index, field) = (self.at)(i);
            (PartId::new(kind, index).expect("a row's cells are parts"), field)
        })
    }

    /// How a cell says "the layer below's".
    fn same(&self) -> &'static str {
        match (self.at)(0).2 {
            PartField::Key | PartField::Ccw | PartField::Cw => SAME_KEY,
            _ => SAME,
        }
    }

    fn fits(&self, value: &Value) -> bool {
        value.as_array().is_some_and(|rows| {
            rows.iter().map(|r| r.as_array().map(Vec::len)).eq(self.lengths.iter().map(|n| Some(*n)))
        })
    }
}

fn text_of<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    value.get(name)?.as_str()
}

fn is_app_place(layer: &Value) -> bool {
    layer.get("host") == Some(&json!(true))
}

impl Default for LayersFile {
    fn default() -> Self {
        let document = Fields::from_iter([("version".into(), json!(1)), ("layers".into(), json!([]))]);
        LayersFile { document, crc: 0 }
    }
}

impl LayersFile {
    /// Fails if the file isn't laid out as it should be. A single value that can't be read is in the setup's `unread`.
    pub fn read(text: &[u8]) -> Result<(LayersFile, Setup), String> {
        let document = Value::Object(document(FILE, text)?);
        let mut setup = Setup::default();
        let mut fields = Object::new(&document)?;
        for known in ["version", "homeBase"] {
            fields.take(known);
        }
        setup.template = fields.take("template").and_then(|template| {
            Some(Template { id: text_of(template, "id")?.into(), version: text_of(template, "version")?.into() })
        });
        let layers = fields.take("layers").and_then(Value::as_array).ok_or(format!("{FILE} has no list of layers"))?;
        for layer in layers {
            read_layer(layer, &mut setup).map_err(|why| format!("{FILE}: {why}"))?;
        }
        let (keycodes, animations) = (fields.take("keycodes"), fields.take("animations"));
        setup.unread.extend(fields.left().map(|field| unknown(&Place::File(FILE.into()), field)));
        setup.keycodes = read_section(keycodes, Place::Keycode, values::read_named, &mut setup.unread)?;
        setup.animations = read_section(animations, Place::Animation, values::read_preset, &mut setup.unread)?;
        let Value::Object(document) = document else { unreachable!("it was one") };
        Ok((LayersFile { document, crc: crc32(text) }, setup))
    }

    /// Puts a setup's layers but the apps', its keycodes and its animations in, and gives the file's text. The boards are
    /// given what the text says, so read it again for that: a few values are written as the one next to them.
    pub fn write(&mut self, look: &Lookup) -> String {
        let writer = Writer { look, file: File::Layers };
        let setup = look.setup;
        if let Some(Template { id, version }) = &setup.template {
            let old = self.document.get("template");
            if old.is_none_or(|t| (text_of(t, "id"), text_of(t, "version")) != (Some(id), Some(version))) {
                self.document.insert("template".into(), json!({"id": id, "version": version}));
            }
        }

        let layers = self.document.entry("layers").or_insert_with(|| json!([])).as_array_mut().expect("read made sure");
        layers.retain(|old| {
            let name = text_of(old, "name").unwrap_or_default();
            match is_app_place(old) {
                true => setup.app_place.as_ref().is_some_and(|place| place.name == name),
                false => setup.layer(name).is_some_and(|layer| !layer.when.is_app()),
            }
        });
        for layer in setup.layers.iter().filter(|l| !l.when.is_app()) {
            let fields = find(layers, &layer.name, json!({"name": layer.name}));
            let settings = LayerField::ALL.iter().map(|f| (*f, layer.settings.get(*f)));
            write_settings(fields, &layer.name, settings, &writer);
            write_rows(fields, layer, &writer);
        }
        if let Some(AppPlace { name, label, colour }) = &setup.app_place {
            let settings = [
                (LayerField::Label, label.clone().map(LayerValue::Label)),
                (LayerField::Colour, colour.clone().map(LayerValue::Colour)),
            ];
            write_settings(find(layers, name, json!({"name": name, "host": true})), name, settings, &writer);
        }

        let unread = |place: Place| setup.is_unread(&place);
        let (named, preset) = (|n: &_| writer.named(n), |p: &_| writer.preset(p));
        let keycode_unread = |name: &str| unread(Place::Keycode(name.into()));
        write_section(&mut self.document, "keycodes", &setup.keycodes, keycode_unread, values::read_named, named);
        let animation_unread = |name: &str| unread(Place::Animation(name.into()));
        write_section(
            &mut self.document,
            "animations",
            &setup.animations,
            animation_unread,
            values::read_preset,
            preset,
        );
        let text = self.text();
        self.crc = crc32(text.as_bytes());
        text
    }

    /// Whether the file has these for a layer, even if they all say "the layer below's".
    pub fn has(&self, layer: &str, rows: &str) -> bool {
        let mut layers = self.document["layers"].as_array().into_iter().flatten();
        layers.any(|l| text_of(l, "name") == Some(layer) && l.get(rows).is_some())
    }

    /// The same text as the firmware's `gen-layers.py` and the old host write, a row to a line. What they'd drop comes
    /// after what they know.
    pub fn text(&self) -> String {
        let order = ["version", "template", "homeBase", "layers", "keycodes", "animations"];
        let fields = in_order(&self.document, &order).into_iter().map(|(name, value)| match (name, value) {
            ("template", Value::Object(template)) => format!("{name:?}: {}", one_line(template, &["id", "version"])),
            ("homeBase", Value::Object(home)) => format!("{name:?}: {}", one_line(home, &["name", "id"])),
            ("layers", Value::Array(layers)) => {
                format!("{name:?}: [\n{}\n  ]", layers.iter().map(layer_text).collect::<Vec<_>>().join(",\n"))
            }
            ("keycodes" | "animations", Value::Object(entries)) if !entries.is_empty() => {
                let entries: Vec<_> =
                    sorted(entries).into_iter().map(|(n, e)| format!("    {}", field(n, e))).collect();
                format!("{name:?}: {{\n{}\n  }}", entries.join(",\n"))
            }
            _ => field(name, value),
        });
        format!("{{\n  {}\n}}\n", fields.collect::<Vec<_>>().join(",\n  "))
    }
}

/// The row part that a part's field is in, with its row and column.
fn row_place(part: PartId, field: PartField) -> Option<(&'static str, usize, usize)> {
    ROWS.iter().find_map(|rows| {
        let mut column = rows.cells().position(|cell| cell == (part, field))?;
        let mut row = 0;
        while column >= rows.lengths[row] {
            column -= rows.lengths[row];
            row += 1;
        }
        Some((rows.name, row, column))
    })
}

/// What the old host calls a field's cell in this file: `_NAV.leds.0.11`.
pub fn cell_name(layer: &str, field: Field) -> String {
    match field {
        Field::Own(field) => format!("{layer}.{}", field.name()),
        Field::Of(part, field) => match row_place(part, field) {
            Some((rows, row, column)) => format!("{layer}.{rows}.{row}.{column}"),
            None => format!("{layer}.{part}.{}", field.name()),
        },
    }
}

/// An object's fields: these first, then the others by name.
fn in_order<'a>(fields: &'a Fields, first: &[&'a str]) -> Vec<(&'a str, &'a Value)> {
    let known = first.iter().filter_map(|name| Some((*name, fields.get(*name)?)));
    let others = sorted(fields).into_iter().map(|(name, value)| (name.as_str(), value));
    known.chain(others.filter(|(name, _)| !first.contains(name))).collect()
}

fn one_line(fields: &Fields, first: &[&str]) -> String {
    let fields: Vec<_> = in_order(fields, first).into_iter().map(|(name, value)| field(name, value)).collect();
    format!("{{{}}}", fields.join(", "))
}

fn layer_text(layer: &Value) -> String {
    let settings = LayerField::ALL.iter().map(|f| f.name());
    let order: Vec<&str> = ["name", "host"].into_iter().chain(settings).chain(ROWS.iter().map(|r| r.name)).collect();
    let fields = in_order(layer.as_object().expect("a layer is an object"), &order).into_iter().map(|(name, value)| {
        match (ROWS.iter().any(|r| r.name == name), value) {
            (true, Value::Array(rows)) => {
                let rows: Vec<_> = rows.iter().map(|row| format!("        {}", line(row))).collect();
                format!("{name:?}: [\n{}\n      ]", rows.join(",\n"))
            }
            _ => field(name, value),
        }
    });
    format!("    {{\n      {}\n    }}", fields.collect::<Vec<_>>().join(",\n      "))
}

fn read_layer(value: &Value, setup: &mut Setup) -> Result<(), String> {
    let mut fields = Object::new(value).map_err(|_| "a layer isn't an object")?;
    let name = fields.take("name").and_then(Value::as_str).ok_or("a layer has no name")?;
    if setup.layer(name).is_some() || setup.app_place.as_ref().is_some_and(|place| place.name == name) {
        return Err(format!("two layers are called {name}"));
    }
    fields.take("host");
    if is_app_place(value) {
        if setup.app_place.is_some() {
            return Err("it has two places for the app layers".into());
        }
        let which = [LayerField::Label, LayerField::Colour];
        let settings = read_settings(&mut fields, name, &which, &mut setup.unread);
        setup.app_place = Some(AppPlace { name: name.into(), label: settings.label, colour: settings.colour });
    } else {
        // what turns a layer on isn't in the file. The firmware's bottom layer is always the first one here
        let when = match name {
            _ if setup.layers.is_empty() => When::Always,
            TRACKBALL_LAYER => When::Trackball,
            _ => When::Key,
        };
        let mut layer = Layer::new(name, when);
        layer.settings = read_settings(&mut fields, name, LayerField::ALL, &mut setup.unread);
        for rows in &ROWS {
            let Some(value) = fields.take(rows.name) else {
                if rows.needed {
                    return Err(format!("{name} has no {}", rows.name));
                }
                continue;
            };
            if !rows.fits(value) {
                return Err(format!("{name}: {} isn't rows of {:?}", rows.name, rows.lengths));
            }
            let written = value.as_array().into_iter().flatten().flat_map(|row| row.as_array()).flatten();
            for ((part, field), cell) in rows.cells().zip(written) {
                match values::read_part(File::Layers, part, field, cell) {
                    Ok(value) => value.into_iter().try_for_each(|v| layer.set(part, v))?,
                    Err(why) => setup.unread.push(Problem::new(Place::Part(name.into(), part, field), why)),
                }
            }
        }
        setup.layers.push(layer);
    }
    setup.unread.extend(fields.left().map(|field| unknown(&Place::Layer(name.into()), field)));
    Ok(())
}

/// A layer's object, or a new one at the end.
fn find<'a>(layers: &'a mut Vec<Value>, name: &str, new: Value) -> &'a mut Fields {
    let at = layers.iter().position(|l| text_of(l, "name") == Some(name)).unwrap_or(layers.len());
    if at == layers.len() {
        layers.push(new);
    }
    layers[at].as_object_mut().expect("a layer is an object")
}

fn write_rows(fields: &mut Fields, layer: &Layer, writer: &Writer) {
    for rows in &ROWS {
        if !fields.contains_key(rows.name) {
            if !rows.needed && rows.cells().all(|(part, field)| layer.get(part, field).is_none()) {
                continue;
            }
            let empty: Value = rows.lengths.iter().map(|n| vec![rows.same(); *n]).collect();
            fields.insert(rows.name.into(), empty);
        }
        let written =
            fields[rows.name].as_array_mut().into_iter().flatten().flat_map(|row| row.as_array_mut()).flatten();
        for ((part, field), cell) in rows.cells().zip(written) {
            let now = layer.get(part, field);
            let unread = || writer.look.setup.is_unread(&Place::Part(layer.name.clone(), part, field));
            if !stays(values::read_part(File::Layers, part, field, cell), &now, unread) {
                *cell = now.and_then(|value| writer.part(part, &value)).unwrap_or_else(|| json!(rows.same()));
            }
        }
    }
}

/// The named keycodes or the animations.
pub(super) fn read_section<T>(
    section: Option<&Value>,
    place: fn(String) -> Place,
    read: fn(&Value) -> Entry<'_, T>,
    unread: &mut Vec<Problem>,
) -> Result<BTreeMap<String, T>, String> {
    let mut out = BTreeMap::new();
    let Some(section) = section else { return Ok(out) };
    let entries = section.as_object().ok_or("the keycodes and the animations are objects")?;
    for (name, entry) in sorted(entries) {
        let place = place(name.clone());
        match read(entry) {
            Ok((value, left)) => {
                unread.extend(left.into_iter().map(|field| unknown(&place, field)));
                out.insert(name.clone(), value);
            }
            Err(why) => unread.push(Problem::new(place, why)),
        }
    }
    Ok(out)
}

pub(super) fn write_section<T: PartialEq>(
    document: &mut Fields,
    section: &str,
    now: &BTreeMap<String, T>,
    unread: impl Fn(&str) -> bool,
    read: fn(&Value) -> Entry<'_, T>,
    write: impl Fn(&T) -> Value,
) {
    if now.is_empty() && !document.contains_key(section) {
        return;
    }
    let entries = document.entry(section).or_insert_with(|| json!({})).as_object_mut().expect("read made sure");
    entries.retain(|name, _| now.contains_key(name) || unread(name));
    for (name, value) in now {
        let old = entries.get(name).map(|entry| (entry, read(entry)));
        let mut new = match &old {
            Some((_, Ok((was, _)))) if was == value => continue,
            _ => write(value),
        };
        if let (Some((entry, Ok((_, left)))), Some(new)) = (old, new.as_object_mut()) {
            for field in left {
                new.entry(field).or_insert_with(|| entry[field].clone());
            }
        }
        entries.insert(name.clone(), new);
    }
}
