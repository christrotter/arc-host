//! A made-up keyboard and pedals to start with. Their files are one of `wire`'s test cases, or a folder with the same ones.

use std::collections::BTreeMap;

use model::{Board, LayerName, Pedals as Known};
use serde_json::Value;

use crate::{Firmware, Keyboard, Pedals, Times};

/// Gives a case's file by its name.
pub type Case<'a> = &'a dyn Fn(&str) -> Vec<u8>;

fn ours(name: &str) -> Vec<u8> {
    macro_rules! files {
        ($($file:literal),*) => {
            match name {
                $($file => include_bytes!(concat!("../../wire/tests/cases/few-cells/", $file)).into(),)*
                _ => panic!("there's no {name}"),
            }
        };
    }
    files!("device.json", "layers-factory.json", "layer-names.json", "layers.json", "profiles.json")
}

fn device(case: Case, which: &str) -> Value {
    let mut device: Value = serde_json::from_slice(&case("device.json")).expect("it's JSON");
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
    keyboard_of(&ours, number, times)
}

pub fn keyboard_of(case: Case, number: u8, times: Times) -> Keyboard {
    let device = device(case, "keyboard");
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
        factory: case("layers-factory.json"),
        names: case("layer-names.json"),
        crc: 0xC0FF_EE01,
    };
    let mut keyboard = Keyboard::new(firmware, [chip(2 * number), chip(2 * number + 1)], times);
    for name in ["layers.json", "profiles.json"] {
        keyboard.storage_mut().put(name, case(name), 1, b"madeup");
    }
    keyboard
}

pub fn pedals(times: Times) -> Pedals {
    pedals_of(&ours, times)
}

pub fn pedals_of(case: Case, times: Times) -> Pedals {
    let device = device(case, "pedals");
    Pedals::new(Known { layout_id: layout_id(&device), keycodes: keycodes(&device) }, chip(0xF0), times)
}
