//! A setup's values as the files write them.
//!
//! The reading functions are the same for both files. They give `None` for a cell that says "what the layer below has",
//! and refuse a value with anything in it that this version doesn't know, as it might mean something else then.

use std::collections::BTreeMap;

use model::{
    Automouse, Ball, BallMode, Colour, Device, Does, Effect, HapticEffect, HapticMotor, HapticWhen, HoldMode, Hs,
    KeyHaptic, KeyboardField, KeyboardValue, Keycode, LayerAnimation, LayerField, LayerHaptic, LayerOp, LayerValue,
    Led, Lookup, MOTORS, Match, Mod, MotorKind, NamedKeycode, OWN_TIMING, OneShot, Os, PartAnimation, PartField,
    PartId, PartKind, PartValue, Preset, Recorded, Rest, RestColour, Step, TIMING, TapHold, Target, Trackball, Tuning,
    Turn, qmk_colour,
};
use serde_json::{Map, Value, json};

use super::old_host::wled_address;
use crate::gaps::takes_any_colour;
use crate::numbers::as_colour;

/// A key that does what the layer below's does, and any other cell that is the layer below's.
pub const SAME_KEY: &str = "_______";
pub const SAME: &str = "___t___";
pub const OFF: &str = "___o___";
pub const BASE: &str = "___b___";
/// An older name for the same.
const NONE: &str = "___n___";

type Result<T, E = String> = std::result::Result<T, E>;

/// A preset or a named keycode, and the fields in it that weren't understood.
pub type Entry<'a, T> = Result<(T, Vec<&'a str>)>;

/// An object's fields, taken out one by one. What's left at the end wasn't understood.
pub struct Object<'a>(BTreeMap<&'a str, &'a Value>);

impl<'a> Object<'a> {
    pub fn new(value: &'a Value) -> Result<Object<'a>> {
        let map = value.as_object().ok_or("it isn't an object")?;
        Ok(Object(map.iter().map(|(name, value)| (name.as_str(), value)).collect()))
    }

    pub fn take(&mut self, name: &str) -> Option<&'a Value> {
        self.0.remove(name)
    }

    fn read<T>(&mut self, name: &str, read: impl Fn(&'a Value) -> Result<T>) -> Result<Option<T>> {
        self.take(name).map(read).transpose().map_err(|why| format!("{name}: {why}"))
    }

    fn need<T>(&mut self, name: &str, read: impl Fn(&'a Value) -> Result<T>) -> Result<T> {
        self.read(name, read)?.ok_or_else(|| format!("it has no {name}"))
    }

    pub fn left(&self) -> impl Iterator<Item = &'a str> {
        self.0.keys().copied()
    }

    fn done(self) -> Result<()> {
        self.left().next().map_or(Ok(()), |name| Err(format!("this version doesn't know {name}")))
    }
}

/// An object of the fields that have a value.
fn object<const N: usize>(fields: [(&str, Option<Value>); N]) -> Value {
    fields.into_iter().filter_map(|(name, value)| Some((name.to_string(), value?))).collect::<Map<_, _>>().into()
}

fn by_name<T: Copy>(all: &[(&'static str, T)], value: &Value) -> Result<T> {
    let found = all.iter().find(|(name, _)| value == name).map(|(_, t)| *t);
    found.ok_or_else(|| {
        let names: Vec<_> = all.iter().map(|(name, _)| *name).collect();
        format!("{value} isn't one of {}", names.join(", "))
    })
}

fn name_of<T: PartialEq>(all: &[(&'static str, T)], value: &T) -> Value {
    json!(all.iter().find(|(_, t)| t == value).expect("every one is listed").0)
}

const EFFECTS: &[(&str, Effect)] = &Effect::ALL;
const OSES: &[(&str, Os)] = &[("macos", Os::MacOs), ("windows", Os::Windows), ("linux", Os::Linux)];

pub fn text(value: &Value) -> Result<String> {
    value.as_str().map(String::from).ok_or_else(|| format!("{value} isn't text"))
}

fn number(value: &Value) -> Result<u32> {
    value.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| format!("{value} isn't a whole number"))
}

pub fn boolean(value: &Value) -> Result<bool> {
    value.as_bool().ok_or_else(|| format!("{value} isn't true or false"))
}

fn keycode(value: &Value) -> Result<Keycode> {
    match value.as_str() {
        Some(text) if !text.trim().is_empty() => Ok(Keycode(text.into())),
        _ => Err(format!("{value} isn't a keycode")),
    }
}

fn effect(value: &Value) -> Result<HapticEffect> {
    text(value).map(HapticEffect)
}

fn hue_and_saturation(value: &Value) -> Option<Hs> {
    let [h, s] = value.as_array()?.as_slice() else { return None };
    let part = |v: &Value| v.as_u64().and_then(|n| u8::try_from(n).ok());
    Some(Hs(part(h)?, part(s)?))
}

/// `{h, s, v}`, which the template has on some pedals. Its brightness isn't used.
fn in_braces(text: &str) -> Option<Hs> {
    let inside = text.trim().strip_prefix('{')?.strip_suffix('}')?;
    let numbers: Option<Vec<u8>> = inside.split(',').map(|n| n.trim().parse().ok()).collect();
    match numbers?[..] {
        [h, s] | [h, s, _] => Some(Hs(h, s)),
        _ => None,
    }
}

fn colour(value: &Value) -> Result<Colour> {
    (value.as_str().map(|text| in_braces(text).map_or_else(|| Colour::Named(text.into()), Colour::Hs)))
        .or_else(|| hue_and_saturation(value).map(Colour::Hs))
        .ok_or_else(|| format!("{value} isn't a colour's name or a hue and saturation, 0-255 each"))
}

/// The three things that aren't a colour have a name in one file and only numbers in the other. On some parts, two of
/// those numbers are a colour like any other.
fn led(value: &Value, is_any_colour: bool) -> Result<Option<Led>> {
    Ok(Some(match colour(value)? {
        Colour::Named(name) if name == SAME => return Ok(None),
        Colour::Hs(Hs(255, 255)) => return Ok(None),
        Colour::Named(name) if name == OFF => Led::Off,
        Colour::Hs(Hs(254, 255)) if !is_any_colour => Led::Off,
        Colour::Named(name) if name == BASE || name == NONE => Led::Base,
        Colour::Hs(Hs(0, 0)) if !is_any_colour => Led::Base,
        colour => Led::Colour(colour),
    }))
}

fn rest_colour(value: &Value) -> Result<RestColour> {
    Ok(match colour(value)? {
        Colour::Named(name) if name == OFF => RestColour::Off,
        colour => RestColour::Colour(colour),
    })
}

fn numbers(hs: Hs) -> Value {
    let Hs(h, s) = as_colour(hs);
    json!([h, s])
}

fn tuning(fields: &mut Object) -> Result<Tuning> {
    Ok(Tuning {
        period: fields.read("period", number)?,
        depth: fields.read("depth", number)?,
        colour: fields.read("colour", colour)?,
        colour2: fields.read("colour2", colour)?,
        stagger: fields.read("stagger", boolean)?,
        colour3: fields.read("colour3", colour)?,
        brightness: fields.read("brightness", number)?,
        dim: fields.read("dim", number)?,
        rest: fields.read("rest", |v| by_name(&Rest::ALL, v))?,
        rest_colour: fields.read("restColour", rest_colour)?,
        rest_brightness: fields.read("restBrightness", number)?,
    })
}

fn layer_animation(value: &Value) -> Result<LayerAnimation> {
    if let Some(preset) = value.as_str() {
        return Ok(LayerAnimation { preset: preset.into(), tuning: Tuning::default(), targets: None });
    }
    let mut fields = Object::new(value)?;
    let targets = |v: &Value| match v.as_array() {
        Some(list) => list.iter().map(|t| by_name(&Target::ALL, t)).collect(),
        None => Err(format!("{v} isn't a list")),
    };
    let animation = LayerAnimation {
        preset: fields.need("preset", text)?,
        tuning: tuning(&mut fields)?,
        targets: fields.read("targets", targets)?,
    };
    fields.done()?;
    Ok(animation)
}

fn part_animation(value: &Value) -> Result<PartAnimation> {
    match layer_animation(value)? {
        LayerAnimation { targets: Some(_), .. } => Err("only a layer's own animation has targets".into()),
        LayerAnimation { preset, tuning, targets: None } => Ok(PartAnimation { preset, tuning }),
    }
}

fn key_haptic(value: &Value) -> Result<KeyHaptic> {
    if value.is_string() {
        return Ok(KeyHaptic { effect: Some(effect(value)?), when: None });
    }
    let mut fields = Object::new(value)?;
    let haptic = KeyHaptic {
        effect: fields.read("effect", effect)?,
        when: fields.read("when", |v| by_name(&HapticWhen::ALL, v))?,
    };
    fields.done()?;
    Ok(haptic)
}

const MOTOR: &str = "motor";

/// What [`write_haptic_motor`] writes, or only the name.
pub fn haptic_motor(value: &Value) -> Result<Option<HapticMotor>> {
    let of_kinds = MotorKind::ALL.map(|(name, kind)| (name, HapticMotor::only(kind)));
    let known =
        MOTORS.map(|motor| (motor.name, HapticMotor { kind: motor.kind, drive: Some(motor.drive), timing: None }));
    let all: Vec<_> = known.into_iter().chain(of_kinds).collect();
    let name = value.get(MOTOR).unwrap_or(value);
    // nothing but the values of one, after its name was cleared
    if name.is_object() {
        return Ok(None);
    }
    let motor = by_name(&all, name)?;
    let Some(values) = name.as_str().and_then(|name| value.get(name)) else { return Ok(Some(motor)) };
    let mut fields = Object::new(values)?;
    let mut drive = motor.drive.unwrap_or(motor.kind.built_in());
    let read = |value: &Value| {
        let number = value.as_i64().and_then(|number| i32::try_from(number).ok());
        number.ok_or_else(|| format!("{value} isn't a whole number"))
    };
    for (knob, value) in motor.kind.knobs().iter().zip(&mut drive) {
        *value = fields.read(knob.name, read)?.unwrap_or(*value);
    }
    let (mut timing, mut is_timed) = (OWN_TIMING, false);
    for (knob, value) in TIMING.iter().zip(&mut timing).filter(|_| motor.kind == MotorKind::Lra) {
        if let Some(own) = fields.read(knob.name, read)? {
            (*value, is_timed) = (own, true);
        }
    }
    fields.done()?;
    HapticMotor { drive: Some(drive), timing: is_timed.then_some(timing), ..motor }.check().map(Some)
}

fn layer_haptic(value: &Value) -> Result<LayerHaptic> {
    let mut fields = Object::new(value)?;
    let haptic = LayerHaptic {
        ring: fields.read("ring", effect)?,
        upper: fields.read("upper", effect)?,
        lower: fields.read("lower", effect)?,
        keys: fields.read("keys", effect)?,
        when: fields.read("when", |v| by_name(&HapticWhen::ALL, v))?,
    };
    fields.done()?;
    Ok(haptic)
}

fn ball(value: &Value) -> Result<Ball> {
    let mut fields = Object::new(value)?;
    let ball = Ball {
        mode: fields.read("mode", |v| by_name(&BallMode::ALL, v))?,
        cpi: fields.read("cpi", number)?,
        scroll_cpi: fields.read("scrollCpi", number)?,
        divisor: fields.read("divisor", number)?,
        invert_x: fields.read("invertX", boolean)?,
        invert_y: fields.read("invertY", boolean)?,
        swap_xy: fields.read("swapXY", boolean)?,
    };
    fields.done()?;
    Ok(ball)
}

fn automouse(value: &Value) -> Result<Automouse> {
    let mut fields = Object::new(value)?;
    let automouse = Automouse { on: fields.read("on", boolean)?, timeout: fields.read("timeout", number)? };
    fields.done()?;
    Ok(automouse)
}

fn trackball(value: &Value) -> Result<Trackball> {
    let mut fields = Object::new(value)?;
    let trackball = Trackball {
        right: fields.read("right", ball)?.unwrap_or_default(),
        left: fields.read("left", ball)?.unwrap_or_default(),
        automouse: fields.read("automouse", automouse)?.unwrap_or_default(),
    };
    fields.done()?;
    Ok(trackball)
}

/// `None` for one that sets nothing.
fn unless_empty<T: Default + PartialEq>(value: T) -> Option<T> {
    (value != T::default()).then_some(value)
}

pub fn read_part(file: File, part: PartId, field: PartField, value: &Value) -> Result<Option<PartValue>> {
    let same = match field {
        PartField::Key | PartField::Ccw | PartField::Cw => value == SAME_KEY,
        PartField::Label => false,
        _ => value == SAME,
    };
    if same {
        return Ok(None);
    }
    let led = |value| led(value, takes_any_colour(file == File::Apps, part.kind()));
    Ok(match field {
        PartField::Key => Some(PartValue::Key(keycode(value)?)),
        PartField::Ccw => Some(PartValue::Ccw(keycode(value)?)),
        PartField::Cw => Some(PartValue::Cw(keycode(value)?)),
        PartField::Led => led(value)?.map(PartValue::Led),
        PartField::CcwLed => led(value)?.map(PartValue::CcwLed),
        PartField::CwLed => led(value)?.map(PartValue::CwLed),
        PartField::Animation => Some(PartValue::Animation(part_animation(value)?)),
        PartField::Turn => Some(PartValue::Turn(by_name(&Turn::ALL, value)?)),
        PartField::Haptic => unless_empty(key_haptic(value)?).map(PartValue::Haptic),
        PartField::CcwHaptic => Some(PartValue::CcwHaptic(effect(value)?)),
        PartField::CwHaptic => Some(PartValue::CwHaptic(effect(value)?)),
        PartField::Label => Some(PartValue::Label(text(value)?)),
    })
}

pub fn read_setting(field: LayerField, value: &Value) -> Result<Option<LayerValue>> {
    Ok(match field {
        LayerField::Label => Some(LayerValue::Label(text(value)?)),
        LayerField::Colour => Some(LayerValue::Colour(colour(value)?)),
        LayerField::Animation => Some(LayerValue::Animation(layer_animation(value)?)),
        LayerField::Trackball => unless_empty(trackball(value)?).map(LayerValue::Trackball),
        LayerField::Haptic => unless_empty(layer_haptic(value)?).map(LayerValue::Haptic),
    })
}

/// Which trackballs are recorded. `true` or `false` is both, as versions before 0.4 wrote it.
pub fn recorded(value: &Value) -> Result<Recorded> {
    if let Some(is_on) = value.as_bool() {
        return Ok(if is_on { Recorded::BOTH } else { Recorded::NONE });
    }
    let mut fields = Object::new(value)?;
    let mut ball = |name| fields.take(name).map_or(Ok(false), boolean);
    Ok(Recorded { right: ball("right")?, left: ball("left")? })
}

/// The keyboard has no room for one that isn't right, so there's none in a setup.
pub fn read_keyboard(field: KeyboardField, value: &Value) -> Result<Option<KeyboardValue>> {
    let in_range = |value: &Value| field.range().expect("it's a number").check(number(value)?);
    Ok(match field {
        KeyboardField::HoldMode => Some(KeyboardValue::HoldMode(by_name(&HoldMode::ALL, value)?)),
        KeyboardField::Term => Some(KeyboardValue::Term(in_range(value)?)),
        KeyboardField::OneShot => Some(KeyboardValue::OneShot(in_range(value)?)),
        KeyboardField::RightCpi => Some(KeyboardValue::RightCpi(in_range(value)?)),
        KeyboardField::LeftCpi => Some(KeyboardValue::LeftCpi(in_range(value)?)),
        KeyboardField::DragCpi => Some(KeyboardValue::DragCpi(in_range(value)?)),
        KeyboardField::RecordMotion => Some(KeyboardValue::RecordMotion(recorded(value)?)),
        KeyboardField::Haptic => {
            let haptic = layer_haptic(value)?;
            haptic.numbers()?;
            unless_empty(haptic).map(KeyboardValue::Haptic)
        }
        KeyboardField::HapticMotor => haptic_motor(value)?.map(KeyboardValue::HapticMotor),
        KeyboardField::Wled => {
            let typed = text(value)?;
            let address = (!typed.trim().is_empty()).then(|| wled_address(&typed)).transpose()?;
            address.map(KeyboardValue::Wled)
        }
    })
}

pub fn read_preset(value: &Value) -> Entry<'_, Preset> {
    let mut fields = Object::new(value)?;
    let preset = Preset { effect: fields.need("effect", |v| by_name(EFFECTS, v))?, tuning: tuning(&mut fields)? };
    Ok((preset, fields.left().collect()))
}

pub fn read_named(value: &Value) -> Entry<'_, NamedKeycode> {
    let mut fields = Object::new(value)?;
    let does = does(&mut fields)?;
    let mut left = Vec::new();
    // the keycode works without these
    let mut lenient = |name: &'static str, value: Option<&Value>, ok: bool| {
        if value.is_some() && !ok {
            left.push(name);
        }
    };
    let (led_text, detail_text, on_text) = (fields.take("led"), fields.take("detail"), fields.take("on"));
    let led = led_text.map(|value| led(value, false)).and_then(Result::ok).flatten();
    lenient("led", led_text, led.is_some());
    let detail = detail_text.and_then(Value::as_str).map(String::from);
    lenient("detail", detail_text, detail.is_some());
    let on = on_text.map(on_other_oses).and_then(Result::ok);
    lenient("on", on_text, on.is_some());
    left.extend(fields.left());
    Ok((NamedKeycode { does, on: on.unwrap_or_default(), led, detail }, left))
}

fn on_other_oses(value: &Value) -> Result<BTreeMap<Os, Does>> {
    let map = value.as_object().ok_or("it isn't an object")?;
    map.iter()
        .map(|(os, value)| {
            let mut fields = Object::new(value)?;
            let does = does(&mut fields)?;
            fields.done()?;
            Ok((by_name(OSES, &json!(os))?, does))
        })
        .collect()
}

fn does(fields: &mut Object) -> Result<Does> {
    let mods = |v: &Value| match v.as_array() {
        Some(list) => list.iter().map(|m| by_name(&Mod::ALL, m)).collect::<Result<Vec<_>>>(),
        None => Err(format!("{v} isn't a list")),
    };
    // as in the old host, null is the same as no keycode here
    let action = |v: &Value| (!v.is_null()).then(|| keycode(v)).transpose();
    let hold_mode = |v: &Value| by_name(&HoldMode::ALL, v);
    Ok(match fields.need("kind", text)?.as_str() {
        "combo" => Does::Combo { mods: fields.need("mods", mods)?, key: fields.need("key", keycode)? },
        "modTap" => Does::ModTap {
            mods: fields.need("mods", mods)?,
            tap: fields.need("tap", keycode)?,
            hold_mode: fields.read("holdMode", hold_mode)?,
        },
        "layerTap" => Does::LayerTap {
            layer: fields.need("layer", text)?,
            tap: fields.need("tap", keycode)?,
            hold_mode: fields.read("holdMode", hold_mode)?,
        },
        "layer" => {
            Does::LayerKey { op: fields.need("op", |v| by_name(&LayerOp::ALL, v))?, layer: fields.need("layer", text)? }
        }
        "oneShot" => Does::OneShot(match fields.read("layer", text)? {
            Some(layer) => OneShot::Layer(layer),
            None => OneShot::Mods(fields.need("mods", mods)?),
        }),
        "alias" => Does::Alias(fields.need("keycode", keycode)?),
        "text" => Does::Text(fields.need("text", text)?),
        "macro" => Does::Macro(fields.need("steps", |v| match v.as_array() {
            Some(list) => list.iter().map(step).collect(),
            None => Err(format!("{v} isn't a list")),
        })?),
        "tapHold" => Does::TapHold(TapHold {
            tap: fields.read("tap", action)?.flatten(),
            hold: fields.read("hold", action)?.flatten(),
            double_tap: fields.read("doubleTap", action)?.flatten(),
            tap_then_hold: fields.read("tapThenHold", action)?.flatten(),
            term: fields.read("term", number)?,
            hold_mode: fields.read("holdMode", hold_mode)?,
        }),
        "action" => Does::Action,
        "qmk" => Does::Qmk,
        other => return Err(format!("this version doesn't know the kind {other}")),
    })
}

fn step(value: &Value) -> Result<Step> {
    let mut fields = Object::new(value)?;
    let steps = [
        fields.read("text", text)?.map(Step::Text),
        fields.read("tap", keycode)?.map(Step::Tap),
        fields.read("down", keycode)?.map(Step::Down),
        fields.read("up", keycode)?.map(Step::Up),
        fields.read("wait", number)?.map(Step::Wait),
    ];
    fields.done()?;
    let mut steps = steps.into_iter().flatten();
    match (steps.next(), steps.next()) {
        (Some(step), None) => Ok(step),
        _ => Err("a step is one of text, tap, down, up and wait".into()),
    }
}

pub fn read_matches(value: &Value) -> Result<Vec<Match>> {
    let list = value.as_array().ok_or("it isn't a list")?;
    Ok(list.iter().map(read_match).collect())
}

fn read_match(value: &Value) -> Match {
    let only = value.as_object().filter(|o| o.len() == 1).and_then(|o| o.iter().next());
    match only.and_then(|(kind, v)| Some((kind.as_str(), v.as_str()?))) {
        Some(("bundleId", id)) => Match::BundleId(id.into()),
        Some(("name", name)) => Match::Name(name.into()),
        Some(("domain", site)) => Match::Site(site.into()),
        _ => Match::Other(value.clone()),
    }
}

pub fn write_matches(matches: &[Match]) -> Value {
    let write = |m: &Match| match m {
        Match::BundleId(id) => json!({"bundleId": id}),
        Match::Name(name) => json!({"name": name}),
        Match::Site(site) => json!({"domain": site}),
        Match::Other(value) => value.clone(),
    };
    matches.iter().map(write).collect()
}

/// Writes values for the app as they are, or for one of the files in words that the old host understands there, as it
/// could read both. That stays for as long as firmware before 6.0 is supported. Its reader of `layers.json`'s leds and animations knows the firmware's colour names.
/// Everywhere else it only knows QMK's, and in `profiles.json` it doesn't know the firmware's keycode names or a
/// layer's.
pub struct Writer<'a> {
    pub look: &'a Lookup<'a>,
    pub file: File,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum File {
    /// `layers.json`
    Layers,
    /// `profiles.json`
    Apps,
    /// not a file: what goes between the service and the app, where an animation or a haptic is always an object
    Api,
}

impl Writer<'_> {
    /// `None` for what this file can't say on this part. A gap stops it.
    pub fn part(&self, part: PartId, value: &PartValue) -> Option<Value> {
        let device = if part.kind() == PartKind::Pedal { Device::Pedals } else { Device::Keyboard };
        let only_colours = self.file == File::Apps && takes_any_colour(true, part.kind());
        // the old host doesn't know these names there, but it doesn't know such pedals either
        let has_names = self.file == File::Apps && device == Device::Pedals && !self.look.board.has_older_pedals();
        Some(match value {
            PartValue::Led(Led::Off) if has_names => json!(OFF),
            PartValue::Led(Led::Base) if has_names => json!(BASE),
            PartValue::Led(Led::Colour(Colour::Named(name))) if has_names => json!(name),
            PartValue::Key(k) | PartValue::Ccw(k) | PartValue::Cw(k) => json!(self.keycode(k, device)),
            PartValue::Led(Led::Off | Led::Base)
            | PartValue::CcwLed(Led::Off | Led::Base)
            | PartValue::CwLed(Led::Off | Led::Base)
                if only_colours =>
            {
                return None;
            }
            PartValue::Led(l) | PartValue::CcwLed(l) | PartValue::CwLed(l) => self.led(l, |name| self.led_colour(name)),
            // the older files are for firmware that can't
            PartValue::Animation(own) if self.file != File::Api && self.look.is_volume(&own.preset) => return None,
            PartValue::Animation(PartAnimation { preset, tuning }) => self.animation(preset, tuning, &None),
            PartValue::Turn(turn) => name_of(&Turn::ALL, turn),
            PartValue::Haptic(KeyHaptic { effect: Some(effect), when: None }) if self.file != File::Api => {
                json!(effect.0)
            }
            PartValue::Haptic(KeyHaptic { effect, when }) => object([
                ("effect", effect.as_ref().map(|e| json!(e.0))),
                ("when", when.map(|w| name_of(&HapticWhen::ALL, &w))),
            ]),
            PartValue::CcwHaptic(effect) | PartValue::CwHaptic(effect) => json!(effect.0),
            PartValue::Label(label) => json!(label),
        })
    }

    pub fn setting(&self, value: &LayerValue) -> Value {
        match value {
            LayerValue::Label(label) => json!(label),
            LayerValue::Colour(colour) => self.colour(colour, qmk_colour),
            LayerValue::Animation(LayerAnimation { preset, tuning, targets }) => {
                self.animation(preset, tuning, targets)
            }
            LayerValue::Trackball(Trackball { right, left, automouse }) => {
                let some = |fields: Value| (fields != json!({})).then_some(fields);
                let ball = |ball: &Ball| {
                    let Ball { mode, cpi, scroll_cpi, divisor, invert_x, invert_y, swap_xy } = ball;
                    some(object([
                        ("mode", mode.map(|m| name_of(&BallMode::ALL, &m))),
                        ("cpi", cpi.map(Value::from)),
                        ("scrollCpi", scroll_cpi.map(Value::from)),
                        ("divisor", divisor.map(Value::from)),
                        ("invertX", invert_x.map(Value::from)),
                        ("invertY", invert_y.map(Value::from)),
                        ("swapXY", swap_xy.map(Value::from)),
                    ]))
                };
                let Automouse { on, timeout } = automouse;
                let automouse = object([("on", on.map(Value::from)), ("timeout", timeout.map(Value::from))]);
                object([("right", ball(right)), ("left", ball(left)), ("automouse", some(automouse))])
            }
            LayerValue::Haptic(haptic) => write_haptic(haptic),
        }
    }

    pub fn preset(&self, preset: &Preset) -> Value {
        let mut fields = self.tuning(&preset.tuning);
        fields.insert("effect".into(), name_of(EFFECTS, &preset.effect));
        fields.into()
    }

    pub fn named(&self, named: &NamedKeycode) -> Value {
        let mut fields = write_does(&named.does);
        if !named.on.is_empty() {
            let name = |os| name_of(OSES, os).as_str().expect("a name is text").to_string();
            let on: Map<_, _> = named.on.iter().map(|(os, does)| (name(os), write_does(does).into())).collect();
            fields.insert("on".into(), on.into());
        }
        if let Some(led) = &named.led {
            let either = |name: &str| self.look.firmware_colour(name).or_else(|| qmk_colour(name));
            fields.insert("led".into(), self.led(led, either));
        }
        if let Some(detail) = &named.detail {
            fields.insert("detail".into(), json!(detail));
        }
        fields.into()
    }

    fn keycode(&self, keycode: &Keycode, on: Device) -> String {
        if self.file != File::Apps {
            return keycode.0.clone();
        }
        let known = |name: &str| match on {
            // it knows the setup's own names here
            Device::Keyboard => self.look.setup.keycodes.contains_key(name),
            // a pedal can't do what only the keyboard runs, and as a number it would be something else there
            Device::Pedals => self.look.behaviours.iter().any(|(behaviour, _)| *behaviour == name),
        };
        self.look.expand(&keycode.0, known)
    }

    /// A colour the old host knows by name for a led or an animation in this file.
    fn led_colour(&self, name: &str) -> Option<Hs> {
        match self.file {
            File::Layers | File::Api => self.look.firmware_colour(name),
            File::Apps => qmk_colour(name),
        }
    }

    fn led(&self, led: &Led, known: impl Fn(&str) -> Option<Hs>) -> Value {
        match (led, self.file) {
            (Led::Off, File::Apps) => json!([254, 255]),
            (Led::Base, File::Apps) => json!([0, 0]),
            (Led::Off, _) => json!(OFF),
            (Led::Base, _) => json!(BASE),
            (Led::Colour(colour), _) => self.colour(colour, known),
        }
    }

    /// A colour by its name if the old host gets the same from that name, else as numbers.
    fn colour(&self, colour: &Colour, known: impl Fn(&str) -> Option<Hs>) -> Value {
        match (colour, self.look.colour(colour)) {
            (Colour::Hs(hs), _) => numbers(*hs),
            (Colour::Named(name), _) if self.file == File::Api => json!(name),
            (Colour::Named(name), Ok(hs)) if known(name) != Some(hs) => json!([hs.0, hs.1]),
            (Colour::Named(name), _) => json!(name),
        }
    }

    fn tuning(&self, tuning: &Tuning) -> Map<String, Value> {
        let Tuning { period, depth, colour, colour2, stagger, colour3, brightness, dim, .. } = tuning;
        let Tuning { rest, rest_colour, rest_brightness, .. } = tuning;
        let colour_of = |c: &Option<Colour>| c.as_ref().map(|c| self.colour(c, |name| self.led_colour(name)));
        let rest_colour = rest_colour.as_ref().and_then(|rest| match rest {
            RestColour::Off => Some(json!(OFF)),
            RestColour::Colour(colour) => colour_of(&Some(colour.clone())),
        });
        let fields = object([
            ("period", period.map(Value::from)),
            ("depth", depth.map(Value::from)),
            ("colour", colour_of(colour)),
            ("colour2", colour_of(colour2)),
            ("stagger", stagger.map(Value::from)),
            ("colour3", colour_of(colour3)),
            ("brightness", brightness.map(Value::from)),
            ("dim", dim.map(Value::from)),
            ("rest", rest.as_ref().map(|rest| name_of(&Rest::ALL, rest))),
            ("restColour", rest_colour),
            ("restBrightness", rest_brightness.map(Value::from)),
        ]);
        let Value::Object(fields) = fields else { unreachable!("it's an object") };
        fields
    }

    fn animation(&self, preset: &str, tuning: &Tuning, targets: &Option<Vec<Target>>) -> Value {
        let mut fields = self.tuning(tuning);
        if let Some(targets) = targets {
            fields.insert("targets".into(), targets.iter().map(|t| name_of(&Target::ALL, t)).collect());
        }
        if fields.is_empty() && self.file != File::Api {
            return json!(preset);
        }
        fields.insert("preset".into(), json!(preset));
        fields.into()
    }
}

fn write_haptic(LayerHaptic { ring, upper, lower, keys, when }: &LayerHaptic) -> Value {
    let effect = |e: &Option<HapticEffect>| e.as_ref().map(|e| json!(e.0));
    object([
        ("ring", effect(ring)),
        ("upper", effect(upper)),
        ("lower", effect(lower)),
        ("keys", effect(keys)),
        ("when", when.map(|w| name_of(&HapticWhen::ALL, &w))),
    ])
}

/// Its values are under its name, so that another name brings its own: `{"motor": "lra", "lra": {"rated": 1500, …}}`. One
/// that's on the list has its name there, and one with values of its own the name of its kind. Without any values it's
/// for firmware that has them built in.
fn write_haptic_motor(motor: &HapticMotor) -> Value {
    let name = motor.known().map_or_else(|| name_of(&MotorKind::ALL, &motor.kind), |known| json!(known.name));
    let mut fields = Map::from_iter([(MOTOR.to_string(), name.clone())]);
    if let Some(drive) = motor.drive {
        let timing = motor.timing.filter(|_| motor.kind == MotorKind::Lra);
        let knobs = motor.kind.knobs().iter().zip(drive).chain(TIMING.iter().zip(timing.into_iter().flatten()));
        let values: Map<_, _> = knobs.map(|(knob, value)| (knob.name.to_string(), json!(value))).collect();
        fields.insert(name.as_str().expect("it's text").into(), values.into());
    }
    fields.into()
}

/// None of these depends on what the setup calls things.
pub fn write_keyboard(value: &KeyboardValue) -> Value {
    match value {
        KeyboardValue::HoldMode(mode) => name_of(&HoldMode::ALL, mode),
        KeyboardValue::Term(number)
        | KeyboardValue::OneShot(number)
        | KeyboardValue::RightCpi(number)
        | KeyboardValue::LeftCpi(number)
        | KeyboardValue::DragCpi(number) => json!(number),
        KeyboardValue::RecordMotion(Recorded { right, left }) => json!({"right": right, "left": left}),
        KeyboardValue::Haptic(haptic) => write_haptic(haptic),
        KeyboardValue::HapticMotor(motor) => write_haptic_motor(motor),
        KeyboardValue::Wled(address) => json!(address),
    }
}

fn write_does(does: &Does) -> Map<String, Value> {
    let mods = |mods: &Vec<Mod>| Some(mods.iter().map(|m| name_of(&Mod::ALL, m)).collect());
    let mode = |mode: &Option<HoldMode>| mode.map(|m| name_of(&HoldMode::ALL, &m));
    let kind = |kind: &str| Some(json!(kind));
    let fields = match does {
        Does::Combo { mods: m, key } => {
            object([("kind", kind("combo")), ("mods", mods(m)), ("key", Some(json!(key.0)))])
        }
        Does::ModTap { mods: m, tap, hold_mode } => object([
            ("kind", kind("modTap")),
            ("mods", mods(m)),
            ("tap", Some(json!(tap.0))),
            ("holdMode", mode(hold_mode)),
        ]),
        Does::LayerTap { layer, tap, hold_mode } => object([
            ("kind", kind("layerTap")),
            ("layer", Some(json!(layer))),
            ("tap", Some(json!(tap.0))),
            ("holdMode", mode(hold_mode)),
        ]),
        Does::LayerKey { op, layer } => {
            object([("kind", kind("layer")), ("op", Some(name_of(&LayerOp::ALL, op))), ("layer", Some(json!(layer)))])
        }
        Does::OneShot(OneShot::Mods(m)) => object([("kind", kind("oneShot")), ("mods", mods(m))]),
        Does::OneShot(OneShot::Layer(layer)) => object([("kind", kind("oneShot")), ("layer", Some(json!(layer)))]),
        Does::Alias(keycode) => object([("kind", kind("alias")), ("keycode", Some(json!(keycode.0)))]),
        Does::Text(text) => object([("kind", kind("text")), ("text", Some(json!(text)))]),
        Does::Macro(steps) => {
            let step = |step: &Step| match step {
                Step::Text(text) => json!({"text": text}),
                Step::Tap(k) => json!({"tap": k.0}),
                Step::Down(k) => json!({"down": k.0}),
                Step::Up(k) => json!({"up": k.0}),
                Step::Wait(ms) => json!({"wait": ms}),
            };
            object([("kind", kind("macro")), ("steps", Some(steps.iter().map(step).collect()))])
        }
        Does::TapHold(TapHold { tap, hold, double_tap, tap_then_hold, term, hold_mode }) => {
            let action = |k: &Option<Keycode>| k.as_ref().map(|k| json!(k.0));
            object([
                ("kind", kind("tapHold")),
                ("tap", action(tap)),
                ("hold", action(hold)),
                ("doubleTap", action(double_tap)),
                ("tapThenHold", action(tap_then_hold)),
                ("term", term.map(Value::from)),
                ("holdMode", mode(hold_mode)),
            ])
        }
        Does::Action => object([("kind", kind("action"))]),
        Does::Qmk => object([("kind", kind("qmk"))]),
    };
    let Value::Object(fields) = fields else { unreachable!("it's an object") };
    fields
}
