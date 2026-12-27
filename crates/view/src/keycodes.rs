//! The keycodes under a name of their own: the list of them, and what can be set on one. The keyboard's own and QMK's
//! can have a led and a line of words there too.

use std::collections::{BTreeMap, BTreeSet};

use model::{Device, Does, Keycode, Kind, LayerOp, Led, Lookup, NamedKeycode, OneShot, Place, Step, names_in};
use serde::Serialize;
use serde_json::{Value, json};
use wire::files::{named_json, place_json, read_named_keycode, why_kept};

use crate::editor::{Choice, Editor, Field, Input, Removal, Row, SETTINGS, Shape, Use, View, Way, plain, shape};
use crate::qmk;
use crate::settings::hold_modes;
use crate::words::{self, Words};

/// The list, and what a new one can be.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Keycodes {
    pub groups: Vec<Group>,
    pub kinds: Vec<New>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    pub title: &'static str,
    pub all: Vec<Named>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub name: String,
    #[serde(flatten)]
    pub words: Words,
    /// what the leds of its keys get
    pub colour: Option<String>,
    /// how many keys and other keycodes have it
    pub uses: usize,
    /// whether Reset would change it
    pub is_changed: bool,
    pub is_edited: bool,
    pub has_problem: bool,
}

/// A kind of keycode that can be made.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct New {
    pub kind: &'static str,
    pub title: &'static str,
    pub words: &'static str,
}

/// What a kind is called, several of it, and what it does.
fn about(kind: Kind) -> [&'static str; 3] {
    match kind {
        Kind::Combo => ["Combination", "Combinations", "A key with modifiers, such as ⇧⌘K"],
        Kind::ModTap => ["Mod-tap", "Mod-taps", "A key when it's tapped, modifiers while it's held"],
        Kind::LayerTap => ["Layer-tap", "Layer-taps", "A key when it's tapped, a layer while it's held"],
        Kind::Layer => ["Layer", "Layers", "Turns a layer on"],
        Kind::OneShot => ["One-shot", "One-shots", "Modifiers for the next key"],
        Kind::Alias => ["Alias", "Aliases", "Another name for any keycode"],
        Kind::Text => ["Text", "Texts", "Types a text"],
        Kind::Macro => ["Macro", "Macros", "Keys, texts and waits, one after another"],
        Kind::TapHold => {
            ["Tap / hold", "Taps and holds", "Something else tapped, held, tapped twice, or tapped and then held"]
        }
    }
}

const BOARDS: &str = "The keyboard's own";
const QMKS: &str = "QMK's, with a led or words of yours";
const GONE: &str = "In the template, not here";
const PLAIN_TEXT: &str = "It's kept as plain text, on the keyboard and in the backups.";
const TAPPED_ONCE: &str = "It's tapped once. Only modifiers, layers and the keyboard's own stay on while it's held.";
const PASSWORD: &str = "This looks like a password. It's kept as plain text, on the keyboard and in the backups.";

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
    shape(&["holdMode"], "Counts as held", Input::Choice { options: hold_modes() }, SETTINGS)
}

/// How a layer key turns its layer on.
fn ways() -> Input {
    let title = |op: LayerOp| match op {
        LayerOp::Mo => "while it's held",
        LayerOp::Tg => "on or off",
        LayerOp::To => "on, and all others off",
        LayerOp::Tt => "while it's held, or on or off with a few taps",
        LayerOp::Df => "as the bottom layer, until a restart",
        LayerOp::Osl => "for the next key",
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
        way("tap", "Tap a key", nothing(), keycode()),
        way("text", "Type a text", json!(""), Input::Lines),
        way("wait", "Wait", json!(100), wait),
        way("down", "Press a key down", nothing(), keycode()),
        way("up", "Let a key go", nothing(), keycode()),
    ]
}

/// The rows for what a keycode does. All of it is under one place, so it's one field.
fn shapes(look: &Lookup, does: &Does) -> Vec<Shape> {
    let key = |path, title| shape(path, title, keycode(), "nothing").needed();
    let action = |path, title| shape(path, title, keycode(), "nothing of its own");
    match does {
        Does::Combo { .. } => {
            vec![shape(&["mods"], "Modifiers", mods(), "").needed(), key(&["key"], "Key")]
        }
        Does::ModTap { .. } => {
            vec![key(&["tap"], "Tapped"), shape(&["mods"], "Held", mods(), "").needed(), hold_mode()]
        }
        Does::LayerTap { .. } => {
            vec![key(&["tap"], "Tapped"), shape(&["layer"], "Held", layers(look), "").needed(), hold_mode()]
        }
        Does::LayerKey { .. } => {
            vec![shape(&["layer"], "Layer", layers(look), "").needed(), shape(&["op"], "It's on", ways(), "").needed()]
        }
        Does::OneShot(OneShot::Mods(_)) => vec![shape(&["mods"], "For the next key", mods(), "").needed()],
        Does::OneShot(OneShot::Layer(_)) => vec![shape(&["layer"], "For the next key", layers(look), "").needed()],
        Does::Alias(_) => vec![key(&["keycode"], "Stands for")],
        Does::Text(_) => vec![shape(&["text"], "Types", Input::Lines, "nothing").needed()],
        Does::Macro(_) => {
            vec![shape(&["steps"], "Steps", Input::Steps { ways: step_ways(), steps: vec![] }, "").needed()]
        }
        Does::TapHold(_) => {
            let term = Input::Number { least: 50, most: 1000, step: 5, unit: "ms" };
            vec![
                action(&["tap"], "Tapped"),
                action(&["hold"], "Held"),
                action(&["doubleTap"], "Tapped twice"),
                action(&["tapThenHold"], "Tapped, then held"),
                shape(&["term"], "Held after", term, SETTINGS),
                hold_mode(),
            ]
        }
        Does::Action | Does::Qmk => vec![],
    }
}

/// How many keys and other keycodes have each.
fn count_uses(look: &Lookup) -> BTreeMap<String, usize> {
    let mut all = BTreeMap::new();
    for (_, keycode) in look.setup.keycodes_in_use() {
        // some are still in the file as the number that they have
        let names: BTreeSet<_> = names_in(&keycode.0).collect();
        names.into_iter().for_each(|name| *all.entry(name.to_string()).or_default() += 1);
    }
    all
}

/// What the leds of its keys get.
fn colour(look: &Lookup, named: &NamedKeycode) -> Option<String> {
    match named.led.as_ref()? {
        Led::Colour(colour) => look.colour(colour).ok().map(words::hex),
        Led::Off | Led::Base => None,
    }
}

pub fn list(view: &View) -> Keycodes {
    let look = view.stack.look;
    let (ours, theirs) = (&look.setup.keycodes, &view.templates.base().keycodes);
    let uses = count_uses(look);
    let named = |name: &String, words: Words| Named {
        words,
        colour: ours.get(name).or(theirs.get(name)).and_then(|named| colour(look, named)),
        uses: uses.get(name).copied().unwrap_or_default(),
        is_changed: ours.get(name) != theirs.get(name),
        is_edited: view.is_edited(&Place::Keycode(name.clone())),
        has_problem: problem(view, name).is_some(),
        name: name.clone(),
    };
    let here = |name: &String| named(name, words::named(look, name, Device::Keyboard));
    let of_kind = |kind| ours.iter().filter(move |(_, named)| named.does.kind() == kind).map(|(name, _)| name);
    let mut groups: Vec<_> = Kind::ALL
        .iter()
        .map(|(_, kind)| Group { title: about(*kind)[1], all: of_kind(Some(*kind)).map(here).collect() })
        .collect();
    groups.push(Group { title: BOARDS, all: look.board.keycodes.keys().map(here).collect() });
    let qmks = of_kind(None).filter(|name| !look.board.keycodes.contains_key(*name));
    groups.push(Group { title: QMKS, all: qmks.map(here).collect() });
    let gone = theirs.iter().filter(|(name, theirs)| !ours.contains_key(*name) && theirs.does.kind().is_some());
    let gone = gone
        .map(|(name, theirs)| named(name, Words { cap: String::new(), title: words::said_named(look, name, theirs) }));
    groups.push(Group { title: GONE, all: gone.collect() });
    groups.retain(|group| !group.all.is_empty());
    let new = |(name, kind): &(&'static str, Kind)| New { kind: name, title: about(*kind)[0], words: about(*kind)[2] };
    Keycodes { groups, kinds: Kind::ALL.iter().map(new).collect() }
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

/// What can be set on a keycode. None if there's no such one.
pub fn editor(view: &View, name: &str) -> Option<Editor> {
    let look = view.stack.look;
    let at = Place::Keycode(name.into());
    let theirs = view.templates.base().keycodes.get(name);
    let ours = look.setup.keycodes.get(name);
    let number = look.keycode(&Keycode(name.into()), Device::Keyboard).ok();
    let reset = json!({"do": "reset", "at": place_json(&at)});
    if ours.is_none() && !look.board.keycodes.contains_key(name) && !number.is_some_and(|n| is_qmks(name, n)) {
        // the template's own, that somebody took out
        let words = Some(words::said_named(look, name, theirs?));
        return Some(Editor {
            title: name.into(),
            words,
            sections: vec![],
            reset: Some(reset),
            remove: None,
            uses: vec![],
        });
    }
    let kind = ours.and_then(|named| named.does.kind());
    let own = ours.map_or(Value::Null, |named| named_json(look, named));

    let mut shapes = Vec::new();
    if let (Some(kind), Some(named)) = (kind, ours) {
        let options = Kind::ALL.iter().map(|(name, kind)| Choice { value: json!(name), title: about(*kind)[0].into() });
        let what = shape(&["kind"], "Kind", Input::Choice { options: options.collect() }, about(kind)[2]).needed();
        shapes.push(what);
        shapes.extend(self::shapes(look, &named.does));
    }
    shapes.push(shape(&["led"], "Led", Input::Led { cannot: vec![] }, "none of its own"));
    shapes.push(shape(&["detail"], "Described as", Input::Text, ""));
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
                row.note = steps.iter().any(|step| step.input == Input::Lines).then(|| PLAIN_TEXT.into());
            }
            (Input::Lines, Some(Does::Text(text))) => match is_like_a_password(text) {
                true => row.warning = Some(PASSWORD.into()),
                false => row.note = Some(PLAIN_TEXT.into()),
            },
            (Input::Led { .. }, _) => {
                row.colour = ours.and_then(|named| colour(look, named));
                row.note = Some("A key that's given this keycode gets this led too.".into());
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
            0 => "Remove this keycode".into(),
            1 => "Remove it, also from its key".into(),
            many => format!("Remove it, also from its {many} keys"),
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
pub fn said(look: &Lookup, name: &str, value: &Value) -> String {
    let Ok(named) = read_named_keycode(value) else { return value.to_string() };
    let led = named.led.as_ref().map(|led| match led {
        Led::Colour(colour) => format!("led {}", words::colour(look, colour)),
        Led::Off => format!("led {}", words::OFF),
        Led::Base => format!("led {}", words::BASE),
    });
    let mut all = vec![words::said_named(look, name, &NamedKeycode { detail: None, ..named.clone() })];
    all.extend(led);
    all.extend(named.detail.map(|detail| format!("called “{detail}”")));
    all.retain(|one| !one.is_empty());
    all.join(", ")
}
