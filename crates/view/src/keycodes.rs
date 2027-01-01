//! The keycodes under a name of their own, and what can be set on one. The keyboard's own and QMK's can have a led and a
//! line of words there too.

use model::{Device, Does, Keycode, Kind, LayerOp, Led, Lookup, NamedKeycode, OneShot, Place, Step};
use serde::Serialize;
use serde_json::{Value, json};
use wire::files::{name_from, named_json, place_json, read_named_keycode, why_kept};

use crate::editor::{Choice, DEFAULT, Editor, Field, Input, Removal, Row, Shape, Use, View, Way, plain, shape};
use crate::qmk;
use crate::settings::hold_modes;
use crate::words;

/// The one that's open to be changed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Made {
    pub name: String,
    /// a free name that says what it does
    pub suggested: String,
    /// whether the user has made it, so it can have another name or go
    #[serde(rename = "isOwn")]
    pub is_own: bool,
    pub editor: Editor,
}

/// What a kind is called, with what it does.
fn title(kind: Kind) -> &'static str {
    match kind {
        Kind::Combo => "Shortcut: key with modifiers",
        Kind::ModTap => "Mod-tap: tap key, hold modifiers",
        Kind::LayerTap => "Layer-tap: tap key, hold layer",
        Kind::Layer => "Layer key: turns a layer on",
        Kind::OneShot => "One-shot: for the next key",
        Kind::Alias => "Alias: a second name",
        Kind::Text => "Text: types text",
        Kind::Macro => "Macro: keys, text, pauses",
        Kind::TapHold => "Tap dance: tap, hold, double tap",
    }
}

const TAPPED_ONCE: &str = "Tapped once. Only modifiers, layers and the keyboard's own keycodes stay on while held.";
const PASSWORD: &str = "Looks like a password. Stored as plain text on the keyboard and in backups.";

/// 8 letters or more without a space, in both cases or with something that isn't a letter.
fn is_like_a_password(text: &str) -> bool {
    let has = |is: fn(&char) -> bool| text.chars().any(|c| is(&c));
    let (lower, upper) = (has(char::is_ascii_lowercase), has(char::is_ascii_uppercase));
    let others = text.chars().any(|c| !c.is_ascii_alphabetic());
    text.chars().count() >= 8 && !text.contains(char::is_whitespace) && (lower && upper || (lower || upper) && others)
}

fn mods() -> Input {
    let of = |right: bool| {
        let all = [("cmd", "⌘ Command"), ("shift", "⇧ Shift"), ("ctrl", "⌃ Control"), ("option", "⌥ Option")];
        let choice = |(name, title): (&str, &str)| Choice {
            value: json!(if right { format!("r{name}") } else { name.into() }),
            title: title.into(),
        };
        all.map(choice).into()
    };
    Input::Mods { left: of(false), right: of(true) }
}

/// The modifiers' signs in a Mac's order.
pub fn said_mods(value: &Value) -> String {
    let has = |name: &str| value.as_array().into_iter().flatten().any(|one| one == name);
    let all = [("ctrl", "⌃"), ("option", "⌥"), ("shift", "⇧"), ("cmd", "⌘")];
    let left: String = all.iter().filter(|(name, _)| has(name)).map(|(_, sign)| *sign).collect();
    let right: String = all.iter().filter(|(name, _)| has(&format!("r{name}"))).map(|(_, sign)| *sign).collect();
    match (left.is_empty(), right.is_empty()) {
        (true, true) => "none".into(),
        (_, true) => left,
        (true, _) => format!("right {right}"),
        _ => format!("{left} and right {right}"),
    }
}

fn keycode() -> Input {
    Input::Keycode { pedals: false }
}

fn hold_mode() -> Shape {
    shape(&["holdMode"], "Permissive hold", Input::Choice { options: hold_modes() }, DEFAULT)
}

/// How a layer key turns its layer on.
fn ways() -> Input {
    let title = |op: LayerOp| match op {
        LayerOp::Mo => "Hold",
        LayerOp::Tg => "Toggle",
        LayerOp::To => "Switch to",
        LayerOp::Tt => "Hold or multi-tap",
        LayerOp::Df => "Bottom layer until restart",
        LayerOp::Osl => "Next key only",
    };
    let option = |(name, op): (&str, LayerOp)| Choice { value: json!(name), title: title(op).into() };
    Input::Choice { options: LayerOp::ALL.map(option).into() }
}

fn layers(look: &Lookup) -> Input {
    let layers = look.board.layers.iter().filter(|layer| !layer.is_app_place);
    let title = |name: &str| look.setup.layer(name).map_or_else(|| name.to_string(), words::layer);
    Input::Choice { options: layers.map(|one| Choice { value: json!(one.name), title: title(&one.name) }).collect() }
}

/// What a step of a macro can be, and what a new one is.
fn step_ways() -> Vec<Way> {
    let way = |name, title, now, input| Way { name, title, now, input };
    let nothing = || json!(Keycode::nothing().0);
    let wait = Input::Number { least: 10, most: 5000, step: 10, unit: "ms" };
    vec![
        way("tap", "Key", nothing(), keycode()),
        way("text", "Text", json!(""), Input::Lines),
        way("wait", "Pause", json!(100), wait),
        way("down", "Key down", nothing(), keycode()),
        way("up", "Key up", nothing(), keycode()),
    ]
}

/// The rows for what a keycode does. All of it is under one place, so it's one field.
fn shapes(look: &Lookup, does: &Does) -> Vec<Shape> {
    let key = |path, title| shape(path, title, keycode(), "nothing").needed();
    let action = |path, title| shape(path, title, keycode(), "nothing of its own");
    match does {
        Does::Combo { .. } => {
            vec![shape(&["mods"], "With", mods(), "").needed(), key(&["key"], "Key")]
        }
        Does::ModTap { .. } => {
            vec![key(&["tap"], "Tap"), shape(&["mods"], "Hold", mods(), "").needed(), hold_mode()]
        }
        Does::LayerTap { .. } => {
            vec![key(&["tap"], "Tap"), shape(&["layer"], "Layer", layers(look), "").needed(), hold_mode()]
        }
        Does::LayerKey { .. } => {
            vec![shape(&["layer"], "Layer", layers(look), "").needed(), shape(&["op"], "Mode", ways(), "").needed()]
        }
        Does::OneShot(OneShot::Mods(_)) => vec![shape(&["mods"], "Modifiers", mods(), "").needed()],
        Does::OneShot(OneShot::Layer(_)) => vec![shape(&["layer"], "Layer", layers(look), "").needed()],
        Does::Alias(_) => vec![key(&["keycode"], "Same as")],
        Does::Text(_) => vec![shape(&["text"], "Text", Input::Lines, "nothing").needed()],
        Does::Macro(_) => {
            vec![shape(&["steps"], "Steps", Input::Steps { ways: step_ways(), steps: vec![] }, "").needed()]
        }
        Does::TapHold(_) => {
            let term = Input::Number { least: 50, most: 1000, step: 5, unit: "ms" };
            vec![
                action(&["tap"], "Tap"),
                action(&["hold"], "Hold"),
                action(&["doubleTap"], "Double tap"),
                action(&["tapThenHold"], "Tap, then hold"),
                shape(&["term"], "Hold after", term, DEFAULT),
                hold_mode(),
            ]
        }
        Does::Action | Does::Qmk => vec![],
    }
}

/// What the leds of its keys get.
fn colour(look: &Lookup, named: &NamedKeycode) -> Option<String> {
    match named.led.as_ref()? {
        Led::Colour(colour) => look.colour(colour).ok().map(words::hex),
        Led::Off | Led::Base => None,
    }
}

/// Why it doesn't work.
fn problem(view: &View, name: &str) -> Option<String> {
    let known = view.problems.iter().find(|problem| problem.at == Place::Keycode(name.into()));
    let known = known.or_else(|| view.stack.look.problems.iter().find(|one| one.at == Place::Keycode(name.into())));
    known.map(|problem| problem.why.clone()).or_else(|| {
        let is_ours = view.stack.look.setup.keycodes.contains_key(name);
        let found = view.stack.look.keycode(&Keycode(name.into()), Device::Keyboard);
        found.err().filter(|_| is_ours)
    })
}

/// A macro's steps, a row each.
fn steps(view: &View, does: &Does) -> Vec<Row> {
    let Does::Macro(steps) = does else { return vec![] };
    let step = |(at, step): (usize, &Step)| {
        let (way, value) = match step {
            Step::Tap(keycode) => ("tap", json!(keycode.0)),
            Step::Down(keycode) => ("down", json!(keycode.0)),
            Step::Up(keycode) => ("up", json!(keycode.0)),
            Step::Text(text) => ("text", json!(text)),
            Step::Wait(ms) => ("wait", json!(ms)),
        };
        let Way { name, title, input, .. } = step_ways().into_iter().find(|one| one.name == way).expect("it's listed");
        let shape = shape(&[name], title, input, "").needed();
        let mut row = view.rows(vec![shape], &[(json!({way: value}), String::new())]).swap_remove(0);
        row.path = vec!["steps".into(), at.to_string(), name.into()];
        if let Step::Text(text) = step {
            row.warning = is_like_a_password(text).then(|| PASSWORD.into());
        }
        row
    };
    steps.iter().enumerate().map(step).collect()
}

/// What a keycode could be called, after what it does.
fn suggested(look: &Lookup, name: &str, does: &Does) -> String {
    let own = |keycode: &Option<Keycode>| {
        keycode.as_ref().filter(|keycode| **keycode != Keycode::nothing()).map(|keycode| keycode.0.replace("KC_", " "))
    };
    let nothing = Keycode::nothing();
    let is_nothing = |step: &Step| matches!(step, Step::Tap(key) | Step::Down(key) | Step::Up(key) if *key == nothing);
    let text = match does {
        Does::Text(text) => text.clone(),
        Does::TapHold(all) => format!("TD {}", own(&all.tap).or(own(&all.hold)).unwrap_or_default()),
        Does::Macro(steps) => match steps.iter().find(|step| !matches!(step, Step::Wait(_)) && !is_nothing(step)) {
            Some(Step::Text(text)) => format!("MACRO {text}"),
            Some(Step::Tap(key) | Step::Down(key) | Step::Up(key)) => format!("MACRO {}", key.0.replace("KC_", " ")),
            _ => "MACRO".into(),
        },
        // such as LGUI(KC_Z), which is LGUI_Z then
        _ => does.expression().ok().flatten().unwrap_or_default().replace("KC_", " ").replace("MOD_", " "),
    };
    name_from(look, &text, name)
}

/// A keycode to be changed. None if there's no such one.
pub fn made(view: &View, name: &str) -> Option<Made> {
    let editor = editor(view, name)?;
    let look = view.stack.look;
    let own = look.setup.keycodes.get(name).filter(|named| named.does.kind().is_some());
    let suggested = own.map_or_else(|| name.into(), |named| suggested(look, name, &named.does));
    Some(Made { name: name.into(), suggested, is_own: own.is_some(), editor })
}

/// Whether a keycode can be opened to be changed: one that has a name, and not one that's made of others.
pub fn can_open(look: &Lookup, name: &str) -> bool {
    look.setup.keycodes.contains_key(name)
        || look.board.keycodes.contains_key(name)
        || look.keycode(&Keycode(name.into()), Device::Keyboard).is_ok_and(|number| is_qmks(name, number))
}

/// What can be set on it.
fn editor(view: &View, name: &str) -> Option<Editor> {
    let look = view.stack.look;
    let at = Place::Keycode(name.into());
    let theirs = view.templates.base().keycodes.get(name);
    let ours = look.setup.keycodes.get(name);
    let number = look.keycode(&Keycode(name.into()), Device::Keyboard).ok();
    let reset = json!({"do": "reset", "at": place_json(&at)});
    if !can_open(look, name) {
        return None;
    }
    let kind = ours.and_then(|named| named.does.kind());
    let own = ours.map_or(Value::Null, |named| named_json(look, named));

    let mut shapes = Vec::new();
    if let (Some(_), Some(named)) = (kind, ours) {
        let options = Kind::ALL.iter().map(|(name, kind)| Choice { value: json!(name), title: title(*kind).into() });
        let what = shape(&["kind"], "Type", Input::Choice { options: options.collect() }, "").needed();
        shapes.push(what);
        shapes.extend(self::shapes(look, &named.does));
    }
    shapes.push(shape(&["detail"], "Description", Input::Text, ""));
    shapes.push(shape(&["led"], "Default colour", Input::Led { cannot: vec![] }, "none of its own"));
    let sources = [(own, String::new()), (json!({"detail": words::unnamed(look, name)}), String::new())];
    let mut rows = view.rows(shapes, &sources);
    if kind.is_some() {
        let title = shape(&[], "Name", Input::Name, "").needed();
        rows.splice(0..0, view.rows(vec![title], &[(json!(name), String::new())]));
    }
    for row in &mut rows {
        match (&mut row.input, ours.map(|named| &named.does)) {
            (Input::Steps { steps, .. }, Some(does)) => {
                *steps = self::steps(view, does);
                row.words = match steps.len() {
                    0 => "none yet".into(),
                    1 => "1".into(),
                    many => many.to_string(),
                };
            }
            (Input::Lines, Some(Does::Text(text))) => {
                row.warning = is_like_a_password(text).then(|| PASSWORD.into());
            }
            (Input::Led { .. }, _) => {
                row.colour = ours.and_then(|named| colour(look, named));
            }
            (Input::Keycode { .. }, Some(Does::TapHold(_)))
                if ["hold", "tapThenHold"].contains(&row.path[0].as_str()) =>
            {
                let first = look.board.first_behaviour();
                let is_tapped = row.number.is_some_and(|number| !qmk::stays_down(number, first));
                row.note = is_tapped.then(|| TAPPED_ONCE.into()).or(row.note.take());
            }
            _ => {}
        }
    }
    let field = Field { problem: problem(view, name), ..view.field(at.clone(), "", rows) };

    let all = match number.and_then(qmk::code).filter(|_| kind.is_none()) {
        // it's the same by its other names
        Some(code) => code.names().flat_map(|name| look.setup.uses(name)).collect(),
        None => look.setup.uses(name),
    };
    let keys = all.iter().filter(|at| at.layer().is_some()).count();
    let remove = Removal {
        title: match keys {
            0 => "Delete".into(),
            1 => "Delete, also from its key".into(),
            many => format!("Delete, also from its {many} keys"),
        },
        edit: json!({"do": "remove", "at": place_json(&at)}),
        cannot: why_kept(&all).map(|why| words::upper_first(&why)),
    };
    let is_changed = ours != theirs && (theirs.is_some() || kind.is_none());
    Some(Editor {
        title: name.into(),
        words: Some(words::named(look, name, Device::Keyboard).title),
        sections: vec![plain(vec![field])],
        reset: is_changed.then_some(reset),
        remove: kind.map(|_| remove),
        uses: all.iter().map(|at| Use { at: place_json(at), title: words::used_at(look, at) }).collect(),
    })
}

/// Whether it's one of QMK's by one of its names, and not a number or something with more in it.
fn is_qmks(name: &str, number: u16) -> bool {
    qmk::code(number).is_some_and(|code| code.names().any(|one| one == name))
}

/// Everything about a keycode in a line, for a change.
pub fn said(look: &Lookup, value: &Value) -> String {
    let Ok(named) = read_named_keycode(value) else { return value.to_string() };
    let led = named.led.as_ref().map(|led| match led {
        Led::Colour(colour) => format!("led {}", words::colour(look, colour)),
        Led::Off => format!("led {}", words::OFF),
        Led::Base => format!("led {}", words::BASE),
    });
    let mut all = vec![words::said_named(look, &NamedKeycode { detail: None, ..named.clone() })];
    all.extend(led);
    all.extend(named.detail.map(|detail| format!("called “{detail}”")));
    all.retain(|one| !one.is_empty());
    all.join(", ")
}
