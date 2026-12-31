//! What there is to choose from for a setup, and what a typed or recorded keycode means.

use std::collections::BTreeMap;

use model::{Colour, Device, HapticEffect, Hs, Keycode, Led, Lookup, VOLUME};
use serde::Serialize;
use serde_json::{Value, json};
use wire::files::{BASE, OFF};

use crate::editor::Choice;
use crate::words;
use crate::{qmk, stack};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    /// what the keyboard's keys and the pedals can do
    pub keycodes: Vec<Group>,
    pub pedal_keycodes: Vec<Group>,
    pub colours: Vec<Swatch>,
    pub animations: Vec<Preset>,
    /// the haptic effects, those that feel alike together
    pub haptics: Vec<Family>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    pub title: String,
    pub codes: Vec<Code>,
}

/// A keycode to choose. One that needs another in it has a … where that goes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Code {
    /// what a change writes
    pub name: String,
    #[serde(flatten)]
    pub words: words::Words,
    /// what it is, as a layer's file can have it under a name that isn't here. None while something has still to go in it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u16>,
    /// what the key does held, for one that has another keycode in it for a tap
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold: Option<String>,
    /// its other names, to find it by
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<&'static str>,
    /// a colour that the setup gives it, for the leds of its keys
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Swatch {
    pub value: Value,
    pub title: String,
    /// none for off and the base effect, which are only for a led
    pub colour: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preset {
    pub name: String,
    pub moves: Option<stack::Moves>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Family {
    pub title: &'static str,
    pub effects: Vec<Choice>,
}

/// What a keycode is, for the app to show before a key gets it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Typed {
    pub name: String,
    #[serde(flatten)]
    pub words: words::Words,
    pub number: u16,
    pub note: Option<&'static str>,
}

const MORE: &str = "…";

fn layers_keys(look: &Lookup) -> Group {
    let mut codes = Vec::new();
    for (number, layer) in look.board.layers.iter().enumerate().filter(|(_, layer)| !layer.is_app_place) {
        let name = &layer.name;
        let ways: &[&str] = if number == 0 { &["TO", "DF"] } else { &["MO", "LT", "TG", "OSL", "TT", "TO", "LM"] };
        for way in ways {
            let (name, tap) = match *way {
                "LT" => (format!("LT({name}, {MORE})"), "KC_A"),
                "LM" => (format!("LM({name}, {MORE})"), "MOD_LSFT"),
                _ => (format!("{way}({name})"), ""),
            };
            let words = words::keycode(look, &Keycode(name.replace(MORE, tap)), Device::Keyboard);
            let number = look.keycode(&Keycode(name.clone()), Device::Keyboard).ok();
            let hold = (*way == "LT").then(|| words::layer_named(look, &layer.name));
            codes.push(Code { words: unfilled(words, way), name, number, hold, also: Vec::new(), colour: None });
        }
    }
    Group { title: "Layers".into(), codes }
}

/// The words of a keycode that something has still to go in, without what stood in for it.
fn unfilled(mut words: words::Words, way: &str) -> words::Words {
    match way {
        "LT" => {
            words.cap = MORE.into();
            words.title = words.title.replacen('A', "a key", 1);
        }
        "LM" => {
            words.title = words.title.replacen('⇧', "modifiers", 1);
        }
        _ => {}
    }
    words
}

fn held_keys() -> Group {
    let hold = |name: &str, glyphs: &str| Code {
        name: format!("{name}({MORE})"),
        words: words::Words { cap: MORE.into(), title: format!("Tap for a key, hold for {glyphs}") },
        number: None,
        hold: Some(glyphs.into()),
        also: Vec::new(),
        colour: None,
    };
    let with = |name: &str, glyphs: &str| Code {
        name: format!("{name}({MORE})"),
        words: words::Words { cap: format!("{glyphs}{MORE}"), title: format!("{glyphs} with another key") },
        number: None,
        hold: None,
        also: Vec::new(),
        colour: None,
    };
    let codes = vec![
        with("LGUI", "⌘"),
        with("LSFT", "⇧"),
        with("LCTL", "⌃"),
        with("LALT", "⌥"),
        with("LSG", "⇧⌘"),
        with("LAG", "⌥⌘"),
        with("LCAG", "⌃⌥⌘"),
        with("MEH", "⌃⌥⇧"),
        with("HYPR", "⌃⌥⇧⌘"),
        hold("LGUI_T", "⌘"),
        hold("LSFT_T", "⇧"),
        hold("LCTL_T", "⌃"),
        hold("LALT_T", "⌥"),
        hold("MEH_T", "⌃⌥⇧"),
        hold("HYPR_T", "⌃⌥⇧⌘"),
    ];
    Group { title: "With modifiers".into(), codes }
}

fn keycodes(look: &Lookup, on: Device) -> Vec<Group> {
    let named = |name: &str| {
        let keycode = Keycode(name.into());
        let number = look.keycode(&keycode, on).ok()?;
        let led = look.setup.keycodes.get(name).and_then(|named| named.led.as_ref());
        let colour = led.and_then(|led| match led {
            Led::Colour(colour) => look.colour(colour).ok().map(words::hex),
            Led::Off | Led::Base => None,
        });
        // one of QMK's that the setup says something about: it's in QMK's groups too
        let qmks = qmk::code(number).filter(|code| code.names().any(|one| one == name));
        let also = qmks.into_iter().flat_map(qmk::Code::names).filter(|one| *one != name).collect();
        Some(Code {
            name: name.into(),
            words: words::keycode(look, &keycode, on),
            number: Some(number),
            hold: None,
            also,
            colour,
        })
    };
    let group = |title: &str, names: Vec<&String>| Group {
        title: title.into(),
        codes: names.into_iter().filter_map(|name| named(name)).collect(),
    };
    let own = |name: &&String| !look.setup.keycodes.contains_key(*name);
    let boards = match on {
        Device::Keyboard => Some(&look.board.keycodes),
        Device::Pedals => look.board.pedals.as_ref().map(|pedals| &pedals.keycodes),
    };
    let boards = boards.into_iter().flat_map(|all| all.keys()).filter(own).collect();
    let defines = look.names.defines.iter().map(|(name, _)| name).filter(own).collect();
    // a key that's left out does what the layer below has, so this is the only way to have it do nothing
    let nothing = group("", vec![&"KC_NO".into()]);
    let mine = group("Custom", look.setup.keycodes.keys().collect());
    let boards = group(if on == Device::Keyboard { "Keyboard" } else { "Pedals" }, boards);
    let defines = group("Firmware", defines);
    let mut groups = vec![nothing, mine, layers_keys(look), boards, defines, held_keys()];
    groups.extend(qmk::CODES.iter().map(|(title, codes)| {
        Group {
            title: (*title).into(),
            codes: codes
                .iter()
                .map(|code| Code {
                    name: code.name.into(),
                    words: words::Words { cap: code.cap.clone(), title: code.title.clone() },
                    number: Some(code.number),
                    hold: None,
                    also: code.also.clone(),
                    colour: None,
                })
                .collect(),
        }
    }));
    groups.retain(|group| !group.codes.is_empty());
    groups
}

/// Off, the base effect and every colour. White goes in numbers, as its name is how the keyboard says base effect.
fn colours(look: &Lookup) -> Vec<Swatch> {
    let not_one = |value: &str, title: &str| Swatch { value: json!(value), title: title.into(), colour: None };
    let colours = words::colours(look).into_iter().map(|(name, hs)| Swatch {
        title: words::colour(look, &Colour::Named(name.clone())),
        value: if hs == Hs(0, 0) { json!([1, 0]) } else { json!(name) },
        colour: Some(words::hex(hs)),
    });
    [not_one(OFF, words::OFF), not_one(BASE, words::BASE)].into_iter().chain(colours).collect()
}

fn animations(look: &Lookup) -> Vec<Preset> {
    let own = look.setup.animations.keys().map(String::as_str);
    let presets = own.chain((!look.setup.animations.contains_key(VOLUME)).then_some(VOLUME));
    let moves = |preset| {
        look.animation(preset, &Default::default()).ok().and_then(|own| stack::moves(&own, Some(Hs(128, 255)), false))
    };
    presets.map(|name| Preset { name: name.into(), moves: moves(name) }).collect()
}

fn haptics() -> Vec<Family> {
    let order = [
        "Clicks",
        "Ticks",
        "Bumps",
        "Double and triple clicks",
        "Buzzes and alerts",
        "Pulsing",
        "Transitions",
        "Hums",
        "Ramps",
    ];
    let mut by_family = BTreeMap::<&str, Vec<Choice>>::new();
    for name in HapticEffect::names().filter(|name| *name != HapticEffect::OFF) {
        let choice = Choice { value: json!(name), title: words::effect(&HapticEffect(name.into())) };
        by_family.entry(words::family(name)).or_default().push(choice);
    }
    let off = Choice { value: json!(HapticEffect::OFF), title: "Off".into() };
    let families = order.into_iter().filter_map(|title| Some(Family { title, effects: by_family.remove(title)? }));
    [Family { title: "", effects: vec![off] }].into_iter().chain(families).collect()
}

pub fn about(look: &Lookup) -> About {
    About {
        keycodes: keycodes(look, Device::Keyboard),
        pedal_keycodes: keycodes(look, Device::Pedals),
        colours: colours(look),
        animations: animations(look),
        haptics: haptics(),
    }
}

/// What a keycode does, or why there's no such one.
pub fn typed(look: &Lookup, name: &str, on: Device) -> Result<Typed, String> {
    let keycode = Keycode(name.trim().into());
    let number = look.keycode(&keycode, on)?;
    Ok(Typed { words: words::keycode(look, &keycode, on), number, note: qmk::warning(number), name: keycode.0 })
}

/// The keycode of a key that was pressed on any keyboard with these modifiers held, by the name that browsers have for it.
/// A modifier by itself is one too.
pub fn recorded(key: &str, mods: &[&str]) -> Result<String, String> {
    let code = qmk::typed(key).ok_or_else(|| format!("no keycode types {key}"))?;
    let around = [("control", "LCTL"), ("option", "LALT"), ("shift", "LSFT"), ("command", "LGUI")];
    let held = around.into_iter().filter(|(name, _)| mods.contains(name));
    Ok(held.rev().fold(code.name.to_string(), |inside, (_, around)| format!("{around}({inside})")))
}
