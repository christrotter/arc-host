//! A made-up keyboard and pedals to start with. Their files are one of `wire`'s test cases.

use std::collections::BTreeMap;

use model::{Board, LayerName, Pedals as Known};
use serde_json::Value;

use crate::{Firmware, Keyboard, Pedals, Times};

macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("../../wire/tests/cases/few-cells/", $name)).as_slice()
    };
}

fn device(which: &str) -> Value {
    let mut device: Value = serde_json::from_slice(file!("device.json")).expect("it's JSON");
    device[which].take()
}

fn keycodes(device: &Value) -> BTreeMap<String, u16> {
    let all = device["keycodes"].as_object().expect("it lists its keycodes");
    all.iter().map(|(name, number)| (name.clone(), number.as_u64().expect("it's a number") as u16)).collect()
}

fn layout_id(device: &Value) -> u32 {
    device["layout_id"].as_u64().expect("it's a number") as u32
}

/// A chip that's like no other's.
fn chip(number: u8) -> [u8; 12] {
    [0xA0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, number]
}

/// A keyboard with some layers and app layers of its own. Each number gives another one.
pub fn keyboard(number: u8, times: Times) -> Keyboard {
    let device = device("keyboard");
    let layer = |layer: &Value| LayerName {
        name: layer["name"].as_str().expect("it has a name").into(),
        is_app_place: layer["host"] == true,
    };
    let firmware = Firmware {
        version: [5, 48, 1],
        board: Board {
            layout_id: layout_id(&device),
            layers: device["layers"].as_array().expect("it lists its layers").iter().map(layer).collect(),
            keycodes: keycodes(&device),
            pedals: None,
        },
        factory: file!("layers-factory.json").into(),
        names: file!("layer-names.json").into(),
    };
    let mut keyboard = Keyboard::new(firmware, [chip(2 * number), chip(2 * number + 1)], times);
    for (name, bytes) in [("layers.json", file!("layers.json")), ("profiles.json", file!("profiles.json"))] {
        keyboard.storage_mut().put(name, bytes.into(), 1, b"madeup");
    }
    keyboard
}

pub fn pedals(times: Times) -> Pedals {
    let device = device("pedals");
    Pedals::new(Known { layout_id: layout_id(&device), keycodes: keycodes(&device) }, chip(0xF0), times)
}
