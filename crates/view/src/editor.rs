//! What can be set on a part, a trackball or a layer, as rows for the app to draw. The app knows a few kinds of input and
//! nothing about what they're for.

use model::{
    After, Animation, BallMode, Device, HapticEffect, HapticWhen, Hs, KeyboardField, KeyboardSettings, Keycode, Layer,
    LayerField, LayerHaptic, LayerValue, Led, Lookup, PartAnimation, PartField, PartId, PartKind, PartValue, Place,
    Problem, Rest, RestColour, Target, Tuning, Turn, VOLUME, When, screen_label,
};
use serde::Serialize;
use serde_json::{Value, json};
use wire::files::{
    BASE, Change, OFF, Templates, keyboard_json, part_json, place_json, read_matches, setting_json, when_json,
};
use wire::gaps::{Gap, Of, gap as gap_of};

use crate::keycodes::{can_open, said_mods};
use crate::stack::{LEDS, Stack};
use crate::{device, qmk, settings, words};

/// What's open in the app: a part or a trackball on the layer, or the layer itself. The others are the same on every
/// layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Open {
    Part(PartId),
    Ball {
        is_left: bool,
    },
    Layer,
    /// the keyboard's own settings
    Keyboard,
    /// which trackballs are recorded
    Motion,
    /// where WLED is
    Wled,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Editor {
    pub title: String,
    /// what it does, if the page doesn't say so already
    pub words: Option<String>,
    pub sections: Vec<Section>,
    /// the edit that puts back all of it as the template has it, if that would change anything
    pub reset: Option<Value>,
    /// for something that can go as a whole
    pub remove: Option<Removal>,
    /// everything that has it
    pub uses: Vec<Use>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Removal {
    pub title: String,
    pub edit: Value,
    /// why it can't go
    pub cannot: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Use {
    pub at: Value,
    pub title: String,
}

/// Fields that belong together, on one tab or on a few.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Section {
    pub title: &'static str,
    /// where it goes beside the picture of what's edited: "left", "middle" or "right". Empty where there's no picture
    pub column: &'static str,
    pub tabs: Vec<Tab>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tab {
    pub title: &'static str,
    pub fields: Vec<Field>,
}

/// One thing that a change is about.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub at: Value,
    pub title: &'static str,
    pub rows: Vec<Row>,
    /// why this layer can't have it
    pub cannot: Option<String>,
    /// what keeps its value from working
    pub problem: Option<String>,
    pub is_edited: bool,
    /// whether Reset would change it
    pub is_changed: bool,
    /// the motor to play an effect with whenever this changes, so that the user feels what it does
    pub feel: Option<Value>,
}

/// A value, or something in one.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    /// where it is in the field's value
    pub path: Vec<String>,
    pub title: &'static str,
    pub input: Input,
    /// what the layer itself says, or null
    pub own: Value,
    /// what counts, whether the layer says so or not. Null if only the board knows
    pub now: Value,
    /// that in words
    pub words: String,
    /// and as short as it is on a key
    pub cap: Option<String>,
    /// and as a colour
    pub colour: Option<String>,
    /// which keycode the layer itself has, to find it in the list if its name isn't there
    pub number: Option<u16>,
    /// the keycode that it is, if that can be changed
    pub named: Option<String>,
    /// whether it can be the tap of a key that does something else while it's held
    #[serde(rename = "canHold")]
    pub can_hold: bool,
    /// where it's from, if the layer doesn't say it
    pub from: Option<String>,
    /// what it would be if this didn't say it, if it can do without
    pub clear: Option<String>,
    /// the value of that, if it's known
    pub otherwise: Value,
    /// something to know about it
    pub note: Option<String>,
    /// something that the user can't be let miss
    pub warning: Option<String>,
    /// what would do what the user means, if this doesn't
    pub instead: Option<Choice>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    pub value: Value,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Input {
    Keycode {
        /// whether it's for the pedals, which know fewer
        pedals: bool,
    },
    /// a colour, off or the base effect
    Led {
        /// which of them the layer can't have here, each with the reason
        cannot: Vec<Choice>,
    },
    Colour,
    /// a colour or off
    ColourOrOff,
    /// one of these animations
    Animation {
        names: Vec<String>,
    },
    Haptic {
        /// the half to play it on; both without one
        half: Option<&'static str>,
    },
    Choice {
        options: Vec<Choice>,
    },
    /// some of these, and at least one
    Choices {
        options: Vec<Choice>,
    },
    Number {
        least: i32,
        most: i32,
        step: u32,
        unit: &'static str,
    },
    Text,
    /// a text of any length, with lines
    Lines,
    /// some modifiers, all from one side
    Mods {
        left: Vec<Choice>,
        right: Vec<Choice>,
    },
    /// things one after another, each of them one of these. A key that's recorded becomes the first
    Steps {
        ways: Vec<Way>,
        steps: Vec<Row>,
    },
    /// the apps and sites that the layer is for
    Matches,
    Address,
    /// where WLED is on the network
    Wled,
    /// an app layer's name, which it gets from an edit of its own
    Name,
    /// nothing that can be changed
    Fixed,
}

/// What a step can be: `{name: now}` is a new one.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Way {
    pub name: &'static str,
    pub title: &'static str,
    pub now: Value,
    #[serde(skip)]
    pub input: Input,
}

/// A row before anything is in it.
pub struct Shape {
    path: Vec<&'static str>,
    title: &'static str,
    input: Input,
    /// what counts when no layer says anything
    otherwise: &'static str,
    /// whether there's always a value
    is_needed: bool,
}

pub fn shape(path: &[&'static str], title: &'static str, input: Input, otherwise: &'static str) -> Shape {
    Shape { path: path.into(), title, input, otherwise, is_needed: false }
}

impl Shape {
    pub fn needed(self) -> Shape {
        Shape { is_needed: true, ..self }
    }
}

pub fn plain(fields: Vec<Field>) -> Section {
    Section { title: "", column: "", tabs: vec![Tab { title: "", fields }] }
}

/// What comes from the keyboard's own settings or its firmware.
pub const DEFAULT: &str = "Default";
const PRESET: &str = "preset";

pub fn options<T>(all: &[(&'static str, T)], titles: &[&str]) -> Vec<Choice> {
    all.iter().zip(titles).map(|((name, _), title)| Choice { value: json!(name), title: (*title).into() }).collect()
}

pub fn yes_or_no() -> Input {
    let option = |value: bool, title: &str| Choice { value: json!(value), title: title.into() };
    Input::Choice { options: vec![option(true, "On"), option(false, "Off")] }
}

fn haptic_when() -> Input {
    Input::Choice { options: options(&HapticWhen::ALL, &["Press", "Both", "Release"]) }
}

/// The name of what's after the volume.
fn volume_rest(animation: &Animation) -> Option<&'static str> {
    let rest = if animation.rest_colour().is_some() { Rest::Colour } else { Rest::Dim };
    animation.volume.and(Rest::ALL.iter().find(|(_, one)| *one == rest)).map(|(name, _)| *name)
}

/// An animation's rows. All but the first change something about the preset.
fn animation_shapes(look: &Lookup, own: Option<&PartAnimation>, is_layers: bool, has_volume: bool) -> Vec<Shape> {
    let presets = look.setup.animations.keys().map(String::as_str);
    let all = presets.chain((!look.setup.animations.contains_key(VOLUME)).then_some(VOLUME));
    let names = all.filter(|name| has_volume || !look.is_volume(name)).map(String::from).collect();
    let plays = shape(&[PRESET], "", Input::Animation { names }, "none");
    if let Some(own) = own.filter(|own| look.is_volume(&own.preset)) {
        let is_one_colour = look.has_volume_rest(own);
        let percent = |least| Input::Number { least, most: 100, step: 1, unit: "%" };
        let mut all = vec![
            plays,
            shape(&["colour"], "Quiet", Input::Colour, ""),
            shape(&["colour2"], "Louder", Input::Colour, ""),
            shape(&["colour3"], "Loudest", Input::Colour, ""),
            shape(&["brightness"], "Brightness", percent(1), ""),
        ];
        if look.board.has_volume_rest || is_one_colour {
            let options = options(&Rest::ALL, &["their own colours, dimmed", "one colour"]);
            all.push(shape(&["rest"], "After the volume", Input::Choice { options }, ""));
        }
        if is_one_colour {
            all.push(shape(&["restColour"], "In", Input::ColourOrOff, ""));
            let preset = look.setup.animations.get(&own.preset).and_then(|preset| preset.tuning.rest_colour.as_ref());
            if own.tuning.rest_colour.as_ref().or(preset) != Some(&RestColour::Off) {
                all.push(shape(&["restBrightness"], "Brightness after the volume", percent(0), ""));
            }
        } else {
            all.push(shape(&["dim"], "Dimmed to, after the volume", percent(0), ""));
        }
        return all;
    }
    let mut all = vec![
        plays,
        shape(&["period"], "One cycle", Input::Number { least: 200, most: 20_000, step: 100, unit: "ms" }, ""),
        shape(&["depth"], "Depth", Input::Number { least: 0, most: 100, step: 5, unit: "%" }, ""),
        shape(&["colour"], "In", Input::Colour, "the led's own colour"),
        shape(&["colour2"], "Towards", Input::Colour, "dark"),
        shape(&["stagger"], "One led after another", yes_or_no(), ""),
    ];
    if is_layers {
        let titles = ["leds that it leaves to the layer below", "its fin and the lights between the pedals", "WLED"];
        all.push(shape(&["targets"], "On", Input::Choices { options: options(&Target::ALL, &titles) }, ""));
    }
    all
}

fn part_shapes(stack: &Stack, part: PartId, field: PartField) -> Vec<Shape> {
    let one = |input, otherwise| vec![shape(&[], "", input, otherwise)];
    let half = Some(if side(part) { "left" } else { "right" });
    match field {
        PartField::Key | PartField::Ccw | PartField::Cw => {
            one(Input::Keycode { pedals: part.kind() == PartKind::Pedal }, "None")
        }
        PartField::Led | PartField::CcwLed | PartField::CwLed => {
            let cannot = [(Led::Off, OFF), (Led::Base, BASE)].into_iter().filter_map(|(led, value)| {
                let gap = gap_of(stack.look, &stack.layers[0].when, part, &led_value(field, led))?;
                Some(Choice { value: json!(value), title: gap.why.into() })
            });
            let otherwise = match part.kind() {
                PartKind::Encoder => "default colour",
                PartKind::Panel if part.name().ends_with("LOGO") => "the firmware's cyan",
                _ => words::BASE,
            };
            one(Input::Led { cannot: cannot.collect() }, otherwise)
        }
        PartField::Animation => {
            let own = stack.layers[0].get(part, field);
            let own = own.as_ref().and_then(|own| match own {
                PartValue::Animation(own) => Some(own),
                _ => None,
            });
            let has_volume =
                part.kind() == PartKind::Encoder && stack.changes_volume(part) && stack.look.board.shows_volume;
            animation_shapes(stack.look, own, false, has_volume)
        }
        PartField::Turn => one(Input::Choice { options: options(&Turn::ALL, &["Direction", "Meter"]) }, "Direction"),
        PartField::Haptic => vec![
            shape(&["effect"], "Effect", Input::Haptic { half }, DEFAULT),
            shape(&["when"], "Triggers", haptic_when(), DEFAULT),
        ],
        PartField::CcwHaptic | PartField::CwHaptic => one(Input::Haptic { half }, DEFAULT),
        PartField::Label => one(Input::Text, ""),
    }
}

/// Whether it's on the left half, or the left foot's.
fn side(part: PartId) -> bool {
    part.name().trim_start_matches("PEDAL_").starts_with('L')
}

fn led_value(field: PartField, led: Led) -> PartValue {
    match field {
        PartField::CcwLed => PartValue::CcwLed(led),
        PartField::CwLed => PartValue::CwLed(led),
        _ => PartValue::Led(led),
    }
}

fn ball_shapes(is_left: bool) -> Vec<Shape> {
    let side = if is_left { "left" } else { "right" };
    let moves = Input::Choice { options: options(&BallMode::ALL, &["Pointer", "Scroll", "Off"]) };
    let speed = || Input::Number { least: 100, most: 12_000, step: 100, unit: "CPI" };
    vec![
        shape(&[side, "mode"], "Controls", moves, DEFAULT),
        shape(&[side, "cpi"], "Pointer speed", speed(), DEFAULT),
        shape(&[side, "scrollCpi"], "Scroll speed", speed(), DEFAULT),
        shape(
            &[side, "divisor"],
            "Scroll distance per step",
            Input::Number { least: 1, most: 64, step: 1, unit: "" },
            DEFAULT,
        ),
        shape(&[side, "invertX"], "Invert horizontal", yes_or_no(), DEFAULT),
        shape(&[side, "invertY"], "Invert vertical", yes_or_no(), DEFAULT),
        shape(&[side, "swapXY"], "Rotate 90°", yes_or_no(), DEFAULT),
    ]
}

fn automouse_shapes() -> Vec<Shape> {
    let timeout = Input::Number { least: 100, most: 10_000, step: 50, unit: "ms" };
    vec![
        shape(&["automouse", "on"], "Turn on automatically", yes_or_no(), DEFAULT),
        shape(&["automouse", "timeout"], "Turn off after", timeout, DEFAULT),
    ]
}

pub fn haptic_shapes() -> Vec<Shape> {
    let effect = |name, title| shape(&[name], title, Input::Haptic { half: None }, DEFAULT);
    vec![
        effect("keys", "Keys"),
        shape(&["when"], "Keys trigger on", haptic_when(), DEFAULT),
        effect("ring", "Rings"),
        effect("upper", "Upper encoders"),
        effect("lower", "Lower encoders"),
    ]
}

pub fn layer_shapes(look: &Lookup, field: LayerField) -> Vec<Shape> {
    match field {
        LayerField::Label => vec![shape(&[], "", Input::Text, "")],
        LayerField::Colour => vec![shape(&[], "", Input::Colour, "white")],
        LayerField::Animation => animation_shapes(look, None, true, false),
        LayerField::Trackball => {
            [ball_shapes(true), ball_shapes(false), automouse_shapes()].into_iter().flatten().collect()
        }
        LayerField::Haptic => haptic_shapes(),
    }
}

/// What it's called where nothing around it says what it is.
pub fn title(field: PartField) -> &'static str {
    match field {
        PartField::Key => "Key",
        PartField::Ccw => "Turn left",
        PartField::Cw => "Turn right",
        PartField::Led => "LED",
        PartField::CcwLed => "LED, turn left",
        PartField::CwLed => "LED, turn right",
        PartField::Animation => "Animation",
        PartField::Turn => "Turn display",
        PartField::Haptic => "Haptic",
        PartField::CcwHaptic => "Haptic, turn left",
        PartField::CwHaptic => "Haptic, turn right",
        PartField::Label => "Name",
    }
}

pub fn layer_title(field: LayerField) -> &'static str {
    match field {
        LayerField::Label => "Name on keyboard screen",
        LayerField::Colour => "Colour",
        LayerField::Animation => "Animation",
        LayerField::Trackball => "Trackballs",
        LayerField::Haptic => "Haptics",
    }
}

/// A value in words, by the input it's for.
fn said(stack: &Stack, input: &Input, value: &Value) -> String {
    let look = stack.look;
    let text = value.as_str().unwrap_or_default();
    let option = |options: &[Choice], value: &Value| {
        options
            .iter()
            .find(|option| option.value == *value)
            .map_or_else(|| value.to_string(), |option| option.title.clone())
    };
    match input {
        Input::Keycode { pedals } => {
            let on = if *pedals { Device::Pedals } else { Device::Keyboard };
            words::keycode(look, &Keycode(text.into()), on).title
        }
        Input::Led { .. } | Input::ColourOrOff if text == OFF => words::OFF.into(),
        Input::Led { .. } if text == BASE => words::BASE.into(),
        Input::Led { .. } | Input::Colour | Input::ColourOrOff => {
            colour_of(value).map_or_else(|| value.to_string(), |of| words::colour(look, &of))
        }
        Input::Haptic { .. } => words::lower_first(&words::effect(&HapticEffect(text.into()))),
        Input::Choice { options } => option(options, value),
        Input::Choices { options } => {
            let some: Vec<_> = value.as_array().into_iter().flatten().map(|one| option(options, one)).collect();
            words::list(&some, "and")
        }
        Input::Number { unit, .. } => format!("{value} {unit}").trim_end().into(),
        Input::Matches => {
            let all: Vec<_> = read_matches(value).unwrap_or_default().iter().map(words::matched).collect();
            words::list(&all, "or")
        }
        Input::Mods { .. } => said_mods(value),
        Input::Steps { .. } => String::new(),
        Input::Animation { .. }
        | Input::Text
        | Input::Lines
        | Input::Address
        | Input::Wled
        | Input::Name
        | Input::Fixed => text.into(),
    }
}

fn colour_of(value: &Value) -> Option<model::Colour> {
    match wire::files::read_setting(LayerField::Colour, value) {
        Ok(Some(LayerValue::Colour(colour))) => Some(colour),
        _ => None,
    }
}

/// A field's whole value in words.
fn all_said(stack: &Stack, shapes: &[Shape], value: &Value) -> String {
    let some = shapes.iter().filter_map(|shape| {
        let one = within(value, &shape.path);
        let words = said(stack, &shape.input, one);
        let is_named = shape.title.is_empty() || shape.path == [PRESET];
        (!one.is_null()).then(|| if is_named { words } else { format!("{} {words}", words::lower_first(shape.title)) })
    });
    some.collect::<Vec<_>>().join(", ")
}

fn within<'v>(value: &'v Value, path: &[&str]) -> &'v Value {
    path.iter().fold(value, |value, name| &value[*name])
}

/// Something that a value could come from, and what that's called.
pub type Source = (Value, String);

/// A layer on show, and everything that its parts and editors look at.
pub struct View<'a> {
    /// with the changes that aren't saved
    pub stack: Stack<'a>,
    pub templates: Templates<'a>,
    pub has_settings: bool,
    pub changes: &'a [Change],
    pub problems: &'a [Problem],
}

impl View<'_> {
    pub fn layer(&self) -> &Layer {
        self.stack.layers[0]
    }

    pub fn is_edited(&self, at: &Place) -> bool {
        self.changes.iter().any(|change| change.at == *at)
    }

    /// The layer as the template has it, which is what Reset puts back.
    fn templates(&self) -> Option<&Layer> {
        self.templates.base().layer(&self.layer().name)
    }

    /// Whether Reset would change this.
    pub fn is_changed(&self, part: PartId, field: PartField) -> bool {
        self.layer().get(part, field) != self.templates().and_then(|layer| layer.get(part, field))
    }

    /// The same for one of the trackballs.
    pub fn is_ball_changed(&self, side: &str) -> bool {
        let of = |layer: &Layer| {
            let value = layer.settings.get(LayerField::Trackball);
            value.map_or(Value::Null, |value| setting_json(self.stack.look, &value)[side].take())
        };
        of(self.layer()) != self.templates().map_or(Value::Null, of)
    }

    /// The layers that a value can come from, and what each has.
    fn sources(&self, of: impl Fn(&Layer) -> Option<Value>) -> Vec<Source> {
        self.stack.layers.iter().map(|layer| (of(layer).unwrap_or_default(), words::layer(layer))).collect()
    }

    /// Rows with what's in them. The layer's own value is the first source.
    pub fn rows(&self, shapes: Vec<Shape>, sources: &[Source]) -> Vec<Row> {
        let row = |Shape { path, title, input, otherwise, is_needed }| {
            let own = sources.first().map(|(value, _)| within(value, &path).clone()).unwrap_or_default();
            let find = |from: usize| sources.iter().skip(from).find(|(value, _)| !within(value, &path).is_null());
            let found = find(0);
            let now = found.map(|(value, _)| within(value, &path).clone()).unwrap_or_default();
            let clear = (!own.is_null() && !is_needed).then(|| match find(1) {
                Some((value, from)) if from.is_empty() => said(&self.stack, &input, within(value, &path)),
                Some((value, from)) if from == DEFAULT => {
                    format!("{DEFAULT}: {}", said(&self.stack, &input, within(value, &path)))
                }
                Some((value, from)) => format!("{} from {from}", said(&self.stack, &input, within(value, &path))),
                None if otherwise.is_empty() => "nothing".into(),
                None => otherwise.into(),
            });
            let theirs = found.filter(|_| own.is_null()).map_or("", |(_, from)| from);
            let mut row = Row {
                words: match said(&self.stack, &input, &now) {
                    _ if now.is_null() => otherwise.into(),
                    words if theirs == DEFAULT => format!("{DEFAULT}: {words}"),
                    words => words,
                },
                from: Some(theirs.to_string()).filter(|from| !from.is_empty() && from != DEFAULT),
                otherwise: find(1).map(|(value, _)| within(value, &path).clone()).unwrap_or_default(),
                cap: None,
                colour: None,
                number: None,
                named: None,
                can_hold: false,
                clear,
                note: None,
                warning: None,
                instead: None,
                path: path.into_iter().map(String::from).collect(),
                title,
                own,
                now,
                input,
            };
            self.add_looks(&mut row);
            row
        };
        shapes.into_iter().map(row).collect()
    }

    /// A keycode's cap, and a colour's.
    fn add_looks(&self, row: &mut Row) {
        let look = self.stack.look;
        match (&row.input, &row.now) {
            (Input::Keycode { pedals }, Value::String(text)) => {
                let (keycode, on) = (Keycode(text.clone()), if *pedals { Device::Pedals } else { Device::Keyboard });
                let number = look.keycode(&keycode, on).ok();
                row.cap = Some(words::keycode(look, &keycode, on).cap);
                row.number = number.filter(|_| !row.own.is_null());
                row.named = Some(text.trim().to_string()).filter(|name| !pedals && can_open(look, name));
                row.can_hold = !pedals && look.is_plain_key(&keycode);
                row.note = number.and_then(qmk::warning).map(String::from);
            }
            (Input::Colour | Input::ColourOrOff, now) => {
                row.colour = colour_of(now).and_then(|colour| look.colour(&colour).ok()).map(words::hex);
            }
            _ => {}
        }
    }

    pub fn field(&self, at: Place, title: &'static str, rows: Vec<Row>) -> Field {
        let problem = self.problems.iter().find(|problem| problem.at == at);
        Field {
            at: place_json(&at),
            title,
            rows,
            cannot: None,
            problem: problem.map(|problem| problem.why.clone()),
            is_edited: self.is_edited(&at),
            is_changed: false,
            feel: None,
        }
    }

    pub fn part(&self, part: PartId, field: PartField) -> Field {
        let look = self.stack.look;
        let value = self.layer().get(part, field);
        let own = self.sources(|layer| layer.get(part, field).map(|value| part_json(look, part, &value)));
        let mut shapes = part_shapes(&self.stack, part, field);
        let sources = match (field, &value) {
            (PartField::Haptic | PartField::CcwHaptic | PartField::CwHaptic, _) => self.haptics(own, part),
            (_, Some(PartValue::Animation(PartAnimation { preset, .. }))) => self.tuned(own, preset),
            (PartField::Animation, _) => {
                shapes.truncate(1);
                vec![Source::default(), self.playing(part)]
            }
            _ => own,
        };
        let mut rows = self.rows(shapes, &sources);
        if let ([row, ..], Some(value)) = (&mut rows[..], &value) {
            self.add_note(row, part, value);
        }
        if LEDS.contains(&field) {
            rows[0].colour = self.stack.led(part, field).colour;
        }
        let gap = (field == PartField::Label).then(|| PartValue::Label(String::new()));
        let gap = gap.and_then(|any| gap_of(look, &self.layer().when, part, &any));
        Field {
            cannot: gap.map(|gap| gap.why.into()),
            is_changed: self.is_changed(part, field),
            ..self.field(Place::Part(self.layer().name.clone(), part, field), title(field), rows)
        }
    }

    /// What a layer has for a part comes before what it has for all of them.
    fn haptics(&self, own: Vec<Source>, part: PartId) -> Vec<Source> {
        let for_all = self.sources(|layer| {
            let LayerHaptic { ring, upper, lower, keys, when } = layer.settings.haptic.clone()?;
            // an encoder's place among a half's, in the keymap's order
            let effect = match (part.kind(), part.index() % 3) {
                (PartKind::Key, _) => {
                    return Some(json!({"effect": keys.map(|e| e.0), "when": when.map(name_of_when)}));
                }
                (_, 0) => lower,
                (_, 1) => upper,
                _ => ring,
            };
            effect.map(|effect| json!(effect.0))
        });
        let for_all = for_all.into_iter().enumerate().map(|(at, (value, layer))| {
            (value, if at == 0 { "the layer's haptics".into() } else { format!("{layer}'s haptics") })
        });
        let of_all = self.default_of(KeyboardField::Haptic);
        let of_all = match (part.kind(), part.index() % 3) {
            (PartKind::Key, _) => json!({"effect": of_all["keys"], "when": of_all["when"]}),
            (_, at) => of_all[["lower", "upper", "ring"][at]].clone(),
        };
        let own = own.into_iter().zip(for_all).flat_map(|(own, for_all)| [own, for_all]);
        own.chain([(of_all, DEFAULT.into())]).collect()
    }

    /// What the keyboard is set to, or its firmware has. Null if it hasn't said.
    fn default_of(&self, field: KeyboardField) -> Value {
        if !self.has_settings {
            return Value::Null;
        }
        let of = |settings: &KeyboardSettings| keyboard_json(settings)[field.name()].take();
        let mut all = of(&KeyboardSettings::built_in());
        match (of(&self.stack.look.setup.keyboard), &mut all) {
            (Value::Null, _) => {}
            (Value::Object(own), Value::Object(all)) => {
                all.extend(own.into_iter().filter(|(_, value)| !value.is_null()));
            }
            (own, all) => *all = own,
        }
        all
    }

    /// What the trackballs do where no layer says it: `arcboard_mk22.c` and its keymap's `config.h` have it.
    fn default_balls(&self, own: &[Source]) -> Value {
        if !self.has_settings {
            return Value::Null;
        }
        let first = |side: &str, name: &str| {
            own.iter().map(|(value, _)| &value[side][name]).find(|value| !value.is_null()).cloned()
        };
        let ball = |side: &str, mode: &str, [cpi, scroll]: [KeyboardField; 2], divisor: u32| {
            json!({
                "mode": mode, "cpi": self.default_of(cpi), "divisor": divisor,
                // without one of its own, a layer's other speed is for scrolling too
                "scrollCpi": first(side, "cpi").unwrap_or_else(|| self.default_of(scroll)),
                "invertX": false, "invertY": false, "swapXY": false,
            })
        };
        // the right one has a speed of its own for scrolling, which older firmware's one speed is too
        let is_scrolling = first("right", "mode").is_some_and(|mode| mode == "scroll");
        let has_one = !self.stack.look.board.has_scroll_speed;
        let right = if has_one && is_scrolling { KeyboardField::DragCpi } else { KeyboardField::RightCpi };
        json!({
            "left": ball("left", "scroll", [KeyboardField::LeftCpi; 2], 8),
            "right": ball("right", "pointer", [right, KeyboardField::DragCpi], 1),
            "automouse": {"on": true, "timeout": 650},
        })
    }

    /// An animation's tuning is over its preset's, and never over a lower layer's.
    fn tuned(&self, own: Vec<Source>, preset: &str) -> Vec<Source> {
        let with = |rest| self.stack.look.animation(preset, &Tuning { rest, ..Default::default() }).ok();
        // what each choice for the leds after the volume starts with
        let after = |rest| with(Some(rest)).and_then(|whole| whole.volume).map(|volume| volume.after);
        let dim = after(Rest::Dim).and_then(|after| if let After::Dim(percent) = after { Some(percent) } else { None });
        let (rest_colour, rest_brightness) = match after(Rest::Colour) {
            Some(After::Colour(hs, percent)) => (Some(hs), Some(percent)),
            _ => (None, None),
        };
        let hs = |colour: Option<Hs>| colour.map(|Hs(h, s)| [h, s]);
        let theirs = self.stack.look.setup.animations.get(preset).and_then(|preset| preset.tuning.rest_colour.as_ref());
        let rest_colour = if theirs == Some(&RestColour::Off) { json!(OFF) } else { json!(hs(rest_colour)) };
        let whole = with(None);
        let of = |whole: Animation| {
            let rest = volume_rest(&whole);
            let Animation { effect: _, period, depth, colour, colour2, stagger, volume } = whole;
            json!({
                "period": period, "depth": depth, "stagger": stagger, "colour": hs(colour), "colour2": hs(colour2),
                "targets": ["leds", "fin"], "colour3": hs(volume.map(|volume| volume.colour3)),
                "brightness": volume.map(|volume| volume.brightness), "dim": dim, "rest": rest,
                "restColour": rest_colour, "restBrightness": rest_brightness,
            })
        };
        let whole = whole.map(|whole| (of(whole), "the preset".into()));
        own.into_iter().take(1).chain(whole).collect()
    }

    /// The animation that a led plays without one of its own on this layer.
    fn playing(&self, part: PartId) -> Source {
        let Some(at) = self.stack.led(part, PartField::Led).animated_by else { return Source::default() };
        let layer = self.stack.layers[at];
        let (preset, from) = match (layer.get(part, PartField::Animation), &layer.settings.animation) {
            (Some(PartValue::Animation(theirs)), _) => (theirs.preset, words::layer(layer)),
            (_, Some(own)) => (own.preset.clone(), "the layer's own animation".into()),
            _ => return Source::default(),
        };
        (json!({PRESET: preset}), from)
    }

    /// What a value on a part does other than it says.
    fn add_note(&self, row: &mut Row, part: PartId, value: &PartValue) {
        let look = self.stack.look;
        if let Some(Gap { why, of: Of::Changed(_), .. }) = gap_of(look, &self.layer().when, part, value) {
            row.note = Some(format!("{}.", words::upper_first(why)));
            // white in numbers isn't the number that means base effect
            row.instead = Some(match &row.own {
                Value::String(name) if name == "BLACK" => Choice { value: json!(OFF), title: "Off".into() },
                _ => Choice { value: json!([1, 0]), title: "White as numbers".into() },
            });
        }
        let is_volume = matches!(value, PartValue::Animation(own) if look.is_volume(&own.preset));
        if is_volume && !self.stack.changes_volume(part) {
            row.note = Some("It doesn’t show: here the encoder does something else than the volume.".into());
        } else if matches!(value, PartValue::Animation(_))
            && self.stack.led(part, PartField::Led).animated_by != Some(0)
        {
            let why = "It doesn't play: an animation needs its layer to set the led's colour too.";
            row.note = Some(if self.stack.led(part, PartField::Led).colour.is_none() {
                "It doesn't play, as the led has no colour.".into()
            } else {
                why.into()
            });
        }
    }

    pub fn own(&self, field: LayerField) -> Field {
        let (look, layer) = (self.stack.look, self.layer());
        let value = layer.settings.get(field);
        let own = self.sources(|layer| layer.settings.get(field).map(|value| setting_json(look, &value)));
        let mut shapes = layer_shapes(look, field);
        let sources = match (field, &value) {
            (LayerField::Label, _) => {
                own.into_iter().take(1).chain([(json!(screen_label(&layer.name, None)), "its name".into())]).collect()
            }
            (LayerField::Colour, _) => {
                let place = look.setup.app_place.as_ref().filter(|_| layer.when.is_app());
                let colour = place.and_then(|place| place.colour.clone()).map(LayerValue::Colour);
                let theirs = colour.map(|colour| (setting_json(look, &colour), "app layers that have none".into()));
                own.into_iter().take(1).chain(theirs).collect()
            }
            (_, Some(LayerValue::Animation(own_one))) => self.tuned(own, &own_one.preset),
            (LayerField::Animation, _) => {
                shapes.truncate(1);
                vec![]
            }
            (LayerField::Trackball, _) => {
                let default = self.default_balls(&own);
                own.into_iter().chain([(default, DEFAULT.into())]).collect()
            }
            (LayerField::Haptic, _) => {
                own.into_iter().chain([(self.default_of(KeyboardField::Haptic), DEFAULT.into())]).collect()
            }
        };
        if field == LayerField::Trackball && !look.board.has_scroll_speed {
            // it has one speed for both. One for scrolling is there only to be taken out again
            let is_set = |side: &str| sources.first().is_some_and(|(value, _)| !value[side]["scrollCpi"].is_null());
            shapes.retain(|shape| shape.path.last() != Some(&"scrollCpi") || is_set(shape.path[0]));
            shapes.iter_mut().filter(|shape| shape.path.last() == Some(&"cpi")).for_each(|shape| shape.title = "Speed");
        }
        let mut rows = self.rows(shapes, &sources);
        // the speed that a ball has now comes first
        for side in ["left", "right"] {
            let at = |name: &str| rows.iter().position(|row| row.path == [side, name]);
            if let (Some(mode), Some(pointer), Some(scroll)) = (at("mode"), at("cpi"), at("scrollCpi"))
                && rows[mode].now == "scroll"
            {
                rows.swap(pointer, scroll);
            }
        }
        if let Some(LayerValue::Label(label)) = &value
            && *label != layer.screen_label()
        {
            rows[0].note = Some(format!("The keyboard's screens show “{}”.", layer.screen_label()));
        }
        Field {
            is_changed: value != self.templates().and_then(|layer| layer.settings.get(field)),
            ..self.field(Place::Setting(layer.name.clone(), field), layer_title(field), rows)
        }
    }

    /// The layer's name, and when it's on. The firmware has its own layers' built in.
    fn names(&self) -> [Field; 2] {
        let layer = self.layer();
        let is_app = layer.when.is_app();
        let name = shape(&[], "", if is_app { Input::Name } else { Input::Fixed }, "").needed();
        let when = if is_app {
            let matches = shape(&["match"], "In front", Input::Matches, "nothing yet").needed();
            let page = shape(&["shortcutsUrl"], "Shortcuts page", Input::Address, "");
            self.rows(vec![matches, page], &[(when_json(&layer.when), String::new())])
        } else {
            let words = words::when(self.stack.look, layer);
            self.rows(vec![shape(&[], "", Input::Fixed, "").needed()], &[(json!(words), String::new())])
        };
        [
            self.field(
                Place::Layer(layer.name.clone()),
                "Name",
                self.rows(vec![name], &[(json!(layer.name), String::new())]),
            ),
            self.field(Place::When(layer.name.clone()), "Active when", when),
        ]
        .map(|field| Field { cannot: (!is_app).then(|| "Set by firmware.".into()), ..field })
    }

    pub fn editor(&self, open: Open) -> Editor {
        let name = &self.layer().name;
        let reset = |is_changed: bool, at: Value, path: &[&str]| {
            is_changed.then(|| json!({"do": "reset", "at": at, "path": path}))
        };
        let tab = |title, fields| Tab { title, fields };
        let section = |title, column, tabs| Section { title, column, tabs };
        let one = |title, column, fields| section(title, column, vec![tab("", fields)]);
        // one of the trackballs, or what both have
        let only = |of: &str| {
            let mut field = self.own(LayerField::Trackball);
            field.title = "";
            field.rows.retain(|row| row.path[0] == of);
            field.is_changed = self.is_ball_changed(of);
            field
        };
        match open {
            Open::Keyboard => self.keyboard(),
            Open::Motion => self.motion(),
            Open::Wled => self.wled(),
            Open::Part(id) => {
                let of = |fields: &[PartField]| fields.iter().map(|field| self.part(id, *field)).collect();
                use PartField::*;
                let sections = match id.kind() {
                    PartKind::Encoder => {
                        // what's over them says which turn they're for
                        let turn = |fields: [PartField; 3]| {
                            let titles = [title(Key), title(Led), title(Haptic)];
                            let named = |(field, title)| Field { title, ..self.part(id, field) };
                            fields.into_iter().zip(titles).map(named).collect()
                        };
                        vec![
                            one("Turn left", "left", turn([Ccw, CcwLed, CcwHaptic])),
                            one("At rest", "middle", of(&[Led, Animation, Turn, Label])),
                            one("Turn right", "right", turn([Cw, CwLed, CwHaptic])),
                        ]
                    }
                    PartKind::Panel => vec![one("", "middle", of(id.fields()))],
                    _ => {
                        let more: Vec<_> = id.fields().iter().copied().filter(|field| *field != Key).collect();
                        vec![one("", "left", of(&[Key])), one("", "right", of(&more))]
                    }
                };
                let is_changed = id.fields().iter().any(|field| self.is_changed(id, *field));
                let reset = reset(is_changed, json!({"layer": name, "part": id.name()}), &[]);
                Editor { title: words::part(id), words: None, sections, reset, remove: None, uses: vec![] }
            }
            Open::Ball { is_left } => {
                let (side, title) = if is_left { ("left", "Left trackball") } else { ("right", "Right trackball") };
                let sections =
                    vec![one("", "middle", vec![only(side)]), one("Mouse layer", "middle", vec![only("automouse")])];
                let at = place_json(&Place::Setting(name.clone(), LayerField::Trackball));
                let reset = reset(self.is_ball_changed(side), at, &[side]);
                Editor { title: title.into(), words: None, sections, reset, remove: None, uses: vec![] }
            }
            Open::Layer => {
                let own = |fields: &[LayerField]| fields.iter().map(|field| self.own(*field)).collect();
                let names = self.names().into_iter();
                let first = names.chain([self.own(LayerField::Label)]);
                let balls = [("Left", "left"), ("Right", "right"), ("Mouse layer", "automouse")];
                let sections = vec![
                    one("", "left", first.collect()),
                    section("Trackballs", "left", balls.map(|(title, of)| tab(title, vec![only(of)])).into()),
                    one("", "right", own(&[LayerField::Colour, LayerField::Animation, LayerField::Haptic])),
                ];
                let theirs = |field: &LayerField| self.templates().and_then(|layer| layer.settings.get(*field));
                let is_changed = LayerField::ALL.iter().any(|field| self.layer().settings.get(*field) != theirs(field));
                let at = json!({"layer": name});
                let edit = json!({"do": "remove", "at": at});
                let remove = Removal { title: "Delete layer".into(), edit, cannot: None };
                Editor {
                    title: words::layer(self.layer()),
                    words: None,
                    sections,
                    reset: reset(is_changed, at, &[]),
                    remove: self.layer().when.is_app().then_some(remove),
                    uses: vec![],
                }
            }
        }
    }

    /// What's at a place in words, for a change.
    pub fn said_at(&self, at: &Place, value: Option<&Value>) -> String {
        let Some(value) = value else {
            let is_bottom =
                |layer: &str| self.stack.look.setup.layer(layer).is_some_and(|one| one.when == When::Always);
            return match at {
                Place::Part(layer, ..) if !is_bottom(layer) => "the layer below's".into(),
                Place::Keyboard(field) if !settings::built_in(*field).is_null() => "the firmware's".into(),
                _ => "nothing".into(),
            };
        };
        match at {
            Place::Part(_, part, field) => all_said(&self.stack, &part_shapes(&self.stack, *part, *field), value),
            Place::Setting(_, field) => all_said(&self.stack, &layer_shapes(self.stack.look, *field), value),
            Place::When(_) => said(&self.stack, &Input::Matches, &value["match"]),
            Place::Layer(_) => "an app layer".into(),
            Place::Keycode(_) => crate::keycodes::said(self.stack.look, value),
            Place::Keyboard(field) => all_said(&self.stack, &settings::shapes(*field, value), value),
            Place::Template => device::template_title(&value["id"], &value["version"]),
            Place::Animation(_) | Place::File(_) => value.to_string(),
        }
    }
}

fn name_of_when(when: HapticWhen) -> &'static str {
    HapticWhen::ALL.iter().find(|(_, one)| *one == when).expect("every one is listed").0
}
