use std::fmt;

use model::{EncoderColours, LayerName, Names};
use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::{Value, json};

use super::json::field;

/// `layer-names.json`, which only the firmware writes.
#[derive(Deserialize)]
struct File {
    version: u32,
    layers: Vec<FileLayer>,
    colours: Vec<FileColour>,
    keycodes: Vec<FileKeycode>,
    #[serde(deserialize_with = "in_order")]
    defines: Vec<(String, String)>,
    encoders: Vec<FileEncoder>,
}

#[derive(Deserialize)]
struct FileLayer {
    name: String,
    #[serde(default)]
    host: bool,
}

#[derive(Deserialize)]
struct FileColour {
    name: String,
    values: Vec<u8>,
}

#[derive(Deserialize)]
struct FileKeycode {
    name: String,
    detail: String,
}

#[derive(Deserialize)]
struct FileEncoder {
    slot: String,
    still: [u8; 3],
    up: [u8; 3],
    down: [u8; 3],
}

/// An object's fields as they come, not by name.
fn in_order<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<(String, String)>, D::Error> {
    struct InOrder;
    impl<'de> Visitor<'de> for InOrder {
        type Value = Vec<(String, String)>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("an object of texts")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::new();
            while let Some(entry) = map.next_entry()? {
                out.push(entry);
            }
            Ok(out)
        }
    }
    from.deserialize_map(InOrder)
}

pub fn read_names(text: &[u8]) -> Result<Names, String> {
    let file: File = serde_json::from_slice(text).map_err(|why| format!("layer-names.json: {why}"))?;
    if file.version != 1 {
        return Err(format!("layer-names.json is version {}, and this app only reads version 1", file.version));
    }
    let encoder = |FileEncoder { slot, still, up, down }| EncoderColours { slot, still, up, down };
    Ok(Names {
        layers: file.layers.into_iter().map(|l| LayerName { name: l.name, is_app_place: l.host }).collect(),
        colours: file.colours.into_iter().map(|c| (c.name, c.values)).collect(),
        keycodes: file.keycodes.into_iter().map(|k| (k.name, k.detail)).collect(),
        defines: file.defines,
        encoders: file.encoders.into_iter().map(encoder).collect(),
    })
}

/// The file as the firmware's `gen-layers.py` writes it, for a pretend keyboard.
pub fn names_text(names: &Names) -> String {
    let object = |fields: &[(&str, Value)]| {
        let fields: Vec<_> = fields.iter().map(|(name, value)| field(name, value)).collect();
        format!("{{{}}}", fields.join(", "))
    };
    let list = |name: &str, lines: Vec<String>, open: char, close: char| {
        format!("  \"{name}\": {open}\n    {}\n  {close}", lines.join(",\n    "))
    };
    let layer = |l: &LayerName| match l.is_app_place {
        true => object(&[("name", json!(l.name)), ("host", json!(true))]),
        false => object(&[("name", json!(l.name))]),
    };
    let encoder = |e: &EncoderColours| {
        object(&[("slot", json!(e.slot)), ("still", json!(e.still)), ("up", json!(e.up)), ("down", json!(e.down))])
    };
    let colour = |(name, values): &(String, Vec<u8>)| object(&[("name", json!(name)), ("values", json!(values))]);
    let keycode = |(name, detail): &(String, String)| object(&[("name", json!(name)), ("detail", json!(detail))]);
    let parts = [
        "  \"version\": 1".to_string(),
        list("layers", names.layers.iter().map(layer).collect(), '[', ']'),
        list("colours", names.colours.iter().map(colour).collect(), '[', ']'),
        list("keycodes", names.keycodes.iter().map(keycode).collect(), '[', ']'),
        list("defines", names.defines.iter().map(|(name, text)| field(name, &json!(text))).collect(), '{', '}'),
        list("encoders", names.encoders.iter().map(encoder).collect(), '[', ']'),
    ];
    format!("{{\n{}\n}}\n", parts.join(",\n"))
}
