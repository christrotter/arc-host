//! What everything is called in the app: parts, layers, keycodes, colours and haptics.

use model::{
    AppPlace, Colour, Device, Does, HapticEffect, Hs, Keycode, Layer, Lookup, Match, NamedKeycode, PartField, PartId,
    PartKind, Place, QMK_COLOURS, Step, TapHold, When,
};
use serde::Serialize;

use crate::qmk;

/// What a key does, in words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Words {
    /// on the key itself, as short as it can be
    pub cap: String,
    pub title: String,
}

impl Words {
    fn new(cap: impl Into<String>, title: impl Into<String>) -> Words {
        Words { cap: cap.into(), title: title.into() }
    }
}

pub fn part(part: PartId) -> String {
    let name = part.name();
    if let Some((foot, pedal)) = name.strip_prefix("PEDAL_").and_then(|rest| rest.split_once('_')) {
        let foot = if foot == "L" { "Left" } else { "Right" };
        return match pedal {
            "LEFT" | "RIGHT" => format!("{foot} foot, {} side", pedal.to_lowercase()),
            _ => format!("{foot} foot, {}", pedal.to_lowercase()),
        };
    }
    let (side, rest) = name.split_once('_').expect("a part's name starts with its side");
    let side = if side == "L" { "Left" } else { "Right" };
    let on_it = match rest {
        "TOP_LOWER" => "lower encoder".into(),
        "TOP_UPPER" => "upper encoder".into(),
        "RING" => "ring".into(),
        "PANEL_LOGO" => "wing's logo".into(),
        "PANEL_SURROUND" => "wing, around the logo".into(),
        _ => match rest.split_once('_') {
            // R1_C4
            Some((row, column)) if column.starts_with('C') => format!("row {}, column {}", &row[1..], &column[1..]),
            Some(("DPAD", way)) => format!("dpad, {}", way.to_lowercase()),
            _ => rest.replace('_', " ").to_lowercase(),
        },
    };
    format!("{side} {on_it}")
}

/// What a layer is called: its label, or its name.
pub fn layer(layer: &Layer) -> String {
    layer.settings.label.clone().unwrap_or_else(|| layer.name.trim_start_matches('_').into())
}

pub fn layer_named(look: &Lookup, name: &str) -> String {
    look.setup.layer(name).map_or_else(|| name.trim_start_matches('_').into(), layer)
}

fn layer_at(look: &Lookup, number: u16) -> String {
    look.board
        .layers
        .get(usize::from(number))
        .map_or_else(|| format!("layer {number}"), |at| layer_named(look, &at.name))
}

/// Modifiers as QMK's bits have them, in a Mac's order.
fn mods(bits: u16) -> String {
    let all = [(1, "⌃"), (4, "⌥"), (2, "⇧"), (8, "⌘")];
    all.into_iter().filter(|(bit, _)| bits & bit != 0).map(|(_, glyph)| glyph).collect()
}

/// A keycode by its number, as QMK lays them out. The rest are the board's own.
fn number(look: &Lookup, number: u16, on: Device) -> Words {
    let inner = |bits: u16| self::number(look, bits, on);
    let layer = |bits: u16| layer_at(look, bits);
    match number {
        0 => Words::new("·", "Nothing"),
        1 => Words::new("", "What the layer below has"),
        _ if let Some(code) = qmk::code(number) => Words::new(&code.cap, &code.title),
        0x0100..=0x1FFF => {
            let (mods, key) = (mods(number >> 8 & 0xF), inner(number & 0xFF));
            match number & 0xFF {
                0 => Words::new(&mods, format!("{mods} held")),
                _ => Words::new(format!("{mods}{}", key.cap), format!("{mods} {}", key.title)),
            }
        }
        0x2000..=0x3FFF => {
            let tap = inner(number & 0xFF);
            Words::new(tap.cap, format!("Tap for {}, hold for {}", tap.title, mods(number >> 8 & 0xF)))
        }
        0x4000..=0x4FFF => {
            let tap = inner(number & 0xFF);
            Words::new(tap.cap, format!("Tap for {}, hold for {}", tap.title, layer(number >> 8 & 0xF)))
        }
        0x5000..=0x51FF => {
            let (layer, mods) = (layer(number >> 5 & 0xF), mods(number & 0xF));
            Words::new(format!("LM {layer}"), format!("{layer} with {mods} while it's held"))
        }
        0x5200..=0x521F => {
            Words::new(format!("TO {}", layer(number & 0x1F)), format!("Switch to {}", layer(number & 0x1F)))
        }
        0x5220..=0x523F => {
            let layer = layer(number & 0x1F);
            Words::new(format!("MO {layer}"), format!("Hold for {layer}"))
        }
        0x5240..=0x525F => {
            let layer = layer(number & 0x1F);
            Words::new(format!("DF {layer}"), format!("Make {layer} the bottom layer until restart"))
        }
        0x5260..=0x527F => {
            Words::new(format!("TG {}", layer(number & 0x1F)), format!("Toggle {}", layer(number & 0x1F)))
        }
        0x5280..=0x529F => {
            let layer = layer(number & 0x1F);
            Words::new(format!("OSL {layer}"), format!("{layer} for one key"))
        }
        0x52A0..=0x52BF => {
            let mods = mods(number & 0xF);
            Words::new(format!("OSM {mods}"), format!("{mods} for one key"))
        }
        0x52C0..=0x52DF => {
            let layer = layer(number & 0x1F);
            Words::new(format!("TT {layer}"), format!("Hold for {layer}, multi-tap to toggle"))
        }
        0x52E0..=0x52FF => {
            let layer = layer(number & 0x1F);
            Words::new(format!("PDF {layer}"), format!("Make {layer} the bottom layer from now on"))
        }
        _ => own(look, number, on)
            .unwrap_or_else(|| Words::new(format!("{number:04X}"), format!("Keycode {number:04X}"))),
    }
}

/// One of the board's own keycodes, or of the setup's that it runs.
fn own(look: &Lookup, number: u16, on: Device) -> Option<Words> {
    let all = match on {
        Device::Keyboard => &look.board.keycodes,
        Device::Pedals => &look.board.pedals.as_ref()?.keycodes,
    };
    let by_number = |all: &std::collections::BTreeMap<String, u16>| {
        all.iter().find(|(_, own)| **own == number).map(|(name, _)| name.clone())
    };
    let name = by_number(all).or_else(|| {
        let at = number.checked_sub(look.board.first_behaviour()).filter(|_| on == Device::Keyboard)?;
        look.behaviours.get(usize::from(at)).map(|(name, _)| name.to_string())
    });
    Some(named(look, &name?, on))
}

fn cap_of(name: &str) -> String {
    name.trim_start_matches("KC_").replace('_', " ")
}

/// What a named keycode does, if a number doesn't say it.
fn does(look: &Lookup, does: &Does, on: Device) -> Option<String> {
    const NOTHING: &str = "Does nothing yet";
    // one of these inside another is only named, or two that have each other would never end
    let title = |k: &Keycode| match look.setup.keycodes.get(k.0.trim()) {
        Some(inner) if inner.does_on(look.os).is_behaviour() => cap_of(k.0.trim()),
        _ => keycode(look, k, on).title,
    };
    match does {
        Does::Text(text) if text.is_empty() => Some(NOTHING.into()),
        Does::Text(text) => Some(format!("Types “{}”", text.replace('\n', "⏎"))),
        Does::Macro(steps) if steps.is_empty() => Some(NOTHING.into()),
        Does::Macro(steps) => {
            let step = |step: &Step| match step {
                Step::Text(text) => format!("types “{}”", text.replace('\n', "⏎")),
                Step::Tap(k) => title(k),
                Step::Down(k) => format!("{} down", title(k)),
                Step::Up(k) => format!("{} up", title(k)),
                Step::Wait(ms) => format!("waits {ms} ms"),
            };
            Some(upper_first(&steps.iter().map(step).collect::<Vec<_>>().join(", then ")))
        }
        Does::TapHold(TapHold { tap, hold, double_tap, tap_then_hold, .. }) => {
            let ways = [(tap, "tap"), (hold, "hold"), (double_tap, "double tap"), (tap_then_hold, "tap, then hold")];
            let ways = ways.into_iter().filter_map(|(k, way)| {
                let title = title(k.as_ref()?);
                let title = title.trim_start_matches("Hold for ").trim_end_matches(" held");
                Some(format!("{way} for {title}"))
            });
            let ways: Vec<_> = ways.collect();
            Some(if ways.is_empty() { NOTHING.into() } else { upper_first(&ways.join(", ")) })
        }
        _ => None,
    }
}

/// What a named keycode does, whatever it's called and whatever the setup has by its name.
pub fn said_named(look: &Lookup, named: &NamedKeycode) -> String {
    let what = named.does_on(look.os);
    does(look, what, Device::Keyboard).unwrap_or_else(|| match what.expression() {
        Ok(Some(expression)) => keycode(look, &Keycode(expression), Device::Keyboard).title,
        Ok(None) => String::new(),
        Err(why) => why,
    })
}

/// What the firmware's list says about a keycode that its keymap says nothing about.
const NOTHING_SAID: &str = "the keymap's own keycode";

/// A keycode under a name of its own: the setup's, or one of the board's.
pub fn named(look: &Lookup, name: &str, on: Device) -> Words {
    named_as(look, name, look.setup.keycodes.get(name), on)
}

/// What a keycode would be called if the setup had no words for it.
pub fn unnamed(look: &Lookup, name: &str) -> String {
    let setups = look.setup.keycodes.get(name).map(|named| NamedKeycode { detail: None, ..named.clone() });
    named_as(look, name, setups.as_ref(), Device::Keyboard).title
}

fn named_as(look: &Lookup, name: &str, setups: Option<&NamedKeycode>, on: Device) -> Words {
    let stands_for = look.keycode(&Keycode(name.into()), on).ok().filter(|number| *number < 0x7E00);
    let stands_for = stands_for.map(|found| number(look, found, on));
    // or it says only how it's defined, which can be said better
    let is_said = |detail: &String| {
        let is_definition = look.names.defines.iter().any(|(own, text)| own == name && text == detail);
        on == Device::Keyboard && !is_definition && detail != NOTHING_SAID
    };
    let boards = look.names.keycodes.iter().find(|(own, _)| own == name).map(|(_, detail)| detail.clone());
    let title = (setups.and_then(|named| named.detail.clone()))
        .or_else(|| does(look, setups?.does_on(look.os), on))
        .or(boards.filter(is_said))
        .or_else(|| stands_for.as_ref().map(|words| words.title.clone()));
    // a setup can have something to say about one of QMK's too, such as a led for it
    let is_qmks = setups.is_some_and(|named| *named.does_on(look.os) == Does::Qmk);
    let cap = stands_for.filter(|_| is_qmks).map_or_else(|| cap_of(name), |words| words.cap);
    Words::new(cap, title.unwrap_or_else(|| cap_of(name)))
}

pub fn keycode(look: &Lookup, keycode: &Keycode, on: Device) -> Words {
    let text = keycode.0.trim();
    let is_name = look.setup.keycodes.contains_key(text)
        || look.names.keycodes.iter().any(|(name, _)| name == text)
        || look.names.defines.iter().any(|(name, _)| name == text);
    match look.keycode(keycode, on) {
        Err(why) => Words::new("?", why),
        Ok(_) if is_name => named(look, text, on),
        Ok(found) => number(look, found, on),
    }
}

/// A colour as a screen has it, at its brightest.
pub fn hex(Hs(hue, saturation): Hs) -> String {
    let (at, pale) = (f32::from(hue) * 6.0 / 255.0, 1.0 - f32::from(saturation) / 255.0);
    let one = |shift: f32| {
        let from_peak = (at + shift).rem_euclid(6.0);
        let full = (from_peak.min(4.0 - from_peak)).clamp(0.0, 1.0);
        (255.0 * (1.0 - full * (1.0 - pale))).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", one(5.0), one(3.0), one(1.0))
}

/// What the leds do that isn't a colour.
pub const OFF: &str = "off";
pub const BASE: &str = "default effect";

/// Every colour with a name once, QMK's first: its teal is the same as its cyan. The layers' own colours aren't among them,
/// as they're other ones under another name, and neither is what the firmware has for no colour, such as `___o___`.
pub fn colours(look: &Lookup) -> Vec<(String, Hs)> {
    let mut all: Vec<(String, Hs)> = Vec::new();
    let firmwares = look.names.colours.iter().map(|(name, _)| name.as_str());
    for name in QMK_COLOURS.iter().map(|(name, _)| *name).chain(firmwares) {
        let is_other = name != "TEAL" && !["LAYER_", "_"].iter().any(|start| name.starts_with(start));
        if let Some(hs) = look.colour(&Colour::Named(name.into())).ok().filter(|_| is_other)
            && !all.iter().any(|(_, one)| *one == hs)
        {
            all.push((name.into(), hs));
        }
    }
    all
}

/// A colour by its name, also if it's saved as numbers: an app layer's are, until the old host is gone.
pub fn colour(look: &Lookup, colour: &Colour) -> String {
    let spoken = |name: &str| name.replace('_', " ").to_lowercase();
    match colour {
        Colour::Named(name) => spoken(name),
        Colour::Hs(Hs(_, 0)) => "white".into(),
        Colour::Hs(hs) => {
            let named = colours(look).into_iter().find(|(_, one)| one == hs);
            named.map_or_else(|| hex(*hs), |(name, _)| spoken(&name))
        }
    }
}

/// `STRONG_CLICK_1_100` as "Strong click 1, 100%".
pub fn effect(effect: &HapticEffect) -> String {
    let words = effect.0.replace('_', " ").to_lowercase();
    let words = match words.rsplit_once(' ') {
        Some((words, percent)) if percent.bytes().all(|b| b.is_ascii_digit()) => format!("{words}, {percent}%"),
        _ => words,
    };
    upper_first(&words)
}

/// Which effects an effect is listed with.
pub fn family(effect: &str) -> &'static str {
    let families = [
        ("RAMP", "Ramps"),
        ("TRANSITION", "Transitions"),
        ("HUM", "Hums"),
        ("PULSING", "Pulsing"),
        ("BUZZ", "Buzzes and alerts"),
        ("ALERT", "Buzzes and alerts"),
        ("DOUBLE", "Double and triple clicks"),
        ("TRIPLE", "Double and triple clicks"),
        ("TICK", "Ticks"),
        ("BUMP", "Bumps"),
        ("FUZZ", "Bumps"),
    ];
    families.into_iter().find(|(word, _)| effect.contains(word)).map_or("Clicks", |(_, family)| family)
}

/// What an app layer is for, without the names that only the computer knows.
pub fn matched(one: &Match) -> String {
    match one {
        Match::BundleId(id) | Match::Name(id) => id.clone(),
        Match::Site(site) => site.clone(),
        Match::Other(value) => format!("{value}, which this version doesn't know"),
    }
}

/// Where a keycode is used.
pub fn used_at(look: &Lookup, at: &Place) -> String {
    match at {
        Place::Part(layer, id, field) => {
            let turned = match field {
                PartField::Ccw => ", turn left",
                PartField::Cw => ", turn right",
                _ => "",
            };
            format!("{}, {}{turned}", layer_named(look, layer), lower_first(&part(*id)))
        }
        Place::Keycode(name) => name.clone(),
        _ => place(look, at),
    }
}

/// Where a problem or a change is.
pub fn place(look: &Lookup, at: &Place) -> String {
    let on = |name: &str| match &look.setup.app_place {
        Some(AppPlace { name: place, .. }) if place == name => "app layers".into(),
        _ => layer_named(look, name),
    };
    match at {
        Place::Keycode(name) => format!("Keycode {name}"),
        Place::Animation(name) => format!("animation {name}"),
        Place::Layer(name) => on(name),
        Place::When(name) => format!("{}, when it's on", on(name)),
        Place::Setting(name, field) => {
            format!("{}, {}", on(name), lower_first(crate::editor::layer_title(*field)))
        }
        Place::Part(name, id, field) => {
            let field = crate::editor::title(*field);
            format!("{}, {}: {}", on(name), lower_first(&part(*id)), lower_first(field))
        }
        Place::Keyboard(field) => crate::settings::title(*field).into(),
        Place::Template => "Template".into(),
        Place::File(what) => what.clone(),
    }
}

/// For a name that comes after others. One like LED stays as it is.
pub fn lower_first(text: &str) -> String {
    if text.chars().nth(1).is_some_and(char::is_uppercase) {
        return text.into();
    }
    let mut all = text.chars();
    all.next().map_or_else(String::new, |first| first.to_lowercase().chain(all).collect())
}

pub fn upper_first(text: &str) -> String {
    let mut all = text.chars();
    all.next().map_or_else(String::new, |first| first.to_uppercase().chain(all).collect())
}

/// Texts as a sentence has them: "a, b or c".
pub fn list(all: &[String], last: &str) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., one] => format!("{} {last} {one}", most.join(", ")),
    }
}

/// When a layer is on.
pub fn when(look: &Lookup, layer: &Layer) -> String {
    match &layer.when {
        When::Always => "Always on".into(),
        When::App(app) if app.matches.is_empty() => "No app assigned".into(),
        When::App(app) => list(&app.matches.iter().map(matched).collect::<Vec<_>>(), "or"),
        When::Key | When::Trackball => {
            let moves = (layer.when == When::Trackball).then(|| "On when a trackball moves".into());
            let all: Vec<_> = moves.into_iter().chain(ways_to(look, &layer.name)).collect();
            let all: Vec<_> =
                all.iter().enumerate().map(|(at, way)| if at == 0 { way.clone() } else { lower_first(way) }).collect();
            match all.len() {
                0 => "No key assigned".into(),
                1..=3 => list(&all, "or"),
                more => format!("{}, {} or {} others", all[0], all[1], more - 2),
            }
        }
    }
}

/// Every key that turns a layer on, and how: "Hold left thumb 2".
fn ways_to(look: &Lookup, name: &str) -> Vec<String> {
    let Some(to) = look.board.layer(name) else { return Vec::new() };
    let mut layers: Vec<_> = look.setup.layers.iter().filter(|layer| layer.name != name).collect();
    layers.sort_by_key(|layer| (layer.when.is_app(), look.board.layer(&layer.name)));
    let mut ways = Vec::new();
    for from in layers {
        for (id, set) in from.parts() {
            let on = if id.kind() == PartKind::Pedal { Device::Pedals } else { Device::Keyboard };
            let keys = [(&set.key, ""), (&set.ccw, " left"), (&set.cw, " right")];
            for (keycode, turned) in keys {
                let Some(how) = keycode.as_ref().and_then(|keycode| way_to(look, keycode, on, to.into())) else {
                    continue;
                };
                let how = if turned.is_empty() { how } else { "Turn" };
                let where_ =
                    if from.when == When::Always { String::new() } else { format!(" on {}", self::layer(from)) };
                ways.push(format!("{how} {}{turned}{where_}", lower_first(&part(id))));
            }
        }
    }
    ways
}

/// How a keycode turns a layer on, if it does.
fn way_to(look: &Lookup, keycode: &Keycode, on: Device, to: u16) -> Option<&'static str> {
    if let Some(Does::TapHold(ways)) = look.setup.keycodes.get(keycode.0.trim()).map(|named| named.does_on(look.os)) {
        let TapHold { tap, hold, double_tap, tap_then_hold, .. } = ways;
        let all = [(hold, "Hold"), (tap, "Tap"), (double_tap, "Double tap"), (tap_then_hold, "Tap, then hold")];
        // a tap / hold can't have another in it
        let is_to = |inner: &Keycode| {
            look.keycode(inner, on).is_ok_and(|number| layer_of(number).is_some_and(|(at, _)| at == to))
        };
        return all.into_iter().find(|(inner, _)| inner.as_ref().is_some_and(is_to)).map(|(_, how)| how);
    }
    layer_of(look.keycode(keycode, on).ok()?).filter(|(at, _)| *at == to).map(|(_, how)| how)
}

/// The layer that a keycode is about, and how the key turns it on.
fn layer_of(number: u16) -> Option<(u16, &'static str)> {
    match number {
        0x4000..=0x4FFF => Some((number >> 8 & 0xF, "Hold")),
        0x5000..=0x51FF => Some((number >> 5 & 0xF, "Hold")),
        0x5220..=0x523F | 0x52C0..=0x52DF => Some((number & 0x1F, "Hold")),
        0x5200..=0x521F | 0x5240..=0x529F | 0x52E0..=0x52FF => Some((number & 0x1F, "Press")),
        _ => None,
    }
}
