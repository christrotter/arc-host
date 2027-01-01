//! A made-up keyboard and pedals to start with. Their files are one of `wire`'s test cases, or a folder with the same ones.

use std::collections::BTreeMap;

use engine::Loaded;
use model::{Board, LayerName, Os, Pedals as Known};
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

fn layers(device: &Value) -> Vec<LayerName> {
    let layer = |layer: &Value| LayerName {
        name: layer["name"].as_str().expect("it has a name").into(),
        is_app_place: layer["host"] == true,
    };
    device["layers"].as_array().expect("it lists its layers").iter().map(layer).collect()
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
    let firmware = Firmware {
        version: [5, 48, 1],
        board: Board {
            layout_id: layout_id(&device),
            layers: layers(&device),
            keycodes: keycodes(&device),
            has_layer_files: false,
            shows_volume: false,
            has_volume_rest: false,
            has_scroll_speed: false,
            has_motor_timing: false,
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

/// The same keyboard with firmware 6.0, and its setup in the files for that.
pub fn new_keyboard(number: u8, times: Times) -> Keyboard {
    let mut keyboard = just_flashed(number, times);
    let Firmware { board, factory, names, .. } = keyboard.firmware.clone();
    let board = Board { has_layer_files: true, ..board };
    let old = ["layers.json", "profiles.json"].map(|name| (name.to_string(), ours(name)));
    let setup = Loaded::read(&names, &factory, &[], old.into(), board, Os::MacOs).expect("they can be read");
    for (name, bytes) in setup.texts {
        keyboard.storage_mut().put(&name, bytes, 1, b"madeup");
    }
    keyboard
}

/// The same with firmware 6.8, whose encoders can show the computer's volume and which can say how its trackballs move.
pub fn newest_keyboard(number: u8, times: Times) -> Keyboard {
    let mut keyboard = new_keyboard(number, times);
    keyboard.firmware.version = [6, 8, 0];
    keyboard.other_version = Some(keyboard.firmware.version);
    keyboard
}

/// The same with only the files that it had before it got firmware 6.0.
pub fn just_flashed(number: u8, times: Times) -> Keyboard {
    let mut keyboard = keyboard(number, times);
    keyboard.firmware.version = [6, 0, 0];
    keyboard.other_version = Some(keyboard.firmware.version);
    keyboard
}

pub fn pedals(times: Times) -> Pedals {
    pedals_of(&ours, times)
}

pub fn pedals_of(case: Case, times: Times) -> Pedals {
    let [keyboard, device] = ["keyboard", "pedals"].map(|which| device(case, which));
    let known = Known { layout_id: layout_id(&device), keycodes: keycodes(&device), takes_layers: false };
    Pedals::new(known, layers(&keyboard), chip(0xF0), times)
}

/// The same with firmware 2.0.
pub fn new_pedals(times: Times) -> Pedals {
    let mut pedals = pedals(times);
    pedals.version = [2, 0, 0];
    pedals
}
