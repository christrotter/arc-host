//! The whole page for a layer: the list of layers, what every part does and shows, and the editor that's open.

use std::collections::BTreeMap;

use model::{KeyboardField, Layer, LayerField, Lookup, PartField, PartId, Place, Problem, When};
use serde::Serialize;
use serde_json::{Value, json};
use wire::files::{Change, Refused, Templates, keycode_name, place_json, when_json};

use crate::device::Made;
use crate::editor::{Editor, Open, View};
use crate::keycodes;
use crate::stack::{LEDS, Led, Stack};
use crate::words;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Look {
    /// the one on show
    pub layer: String,
    pub title: String,
    /// the bottom one first, then the board's others from low to high, then the apps' by name
    pub layers: Vec<Row>,
    pub parts: BTreeMap<&'static str, Part>,
    /// the left one and the right one
    pub balls: [Ball; 2],
    /// what the keyboard's screens call the layer. While the mouse layer is on they keep the name of the one below
    pub screen: String,
    /// from front to back
    pub fins: [Option<Led>; 4],
    /// the lights between the pedals
    pub posts: Led,
    pub editor: Option<Editor>,
    /// the one that's open to be changed, next to that
    pub keycode: Option<keycodes::Made>,
    /// what the setup was made from, next to the keyboard's settings
    pub template: Option<Made>,
    pub edits: Vec<Edit>,
    /// whether the keyboard starts again when they're saved
    pub restarts: bool,
    /// what a board couldn't use of the edits, so they can't be saved
    pub problems: Vec<Trouble>,
}

/// A layer in the list.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub name: String,
    pub title: String,
    /// when it's on
    pub words: String,
    pub colour: Option<String>,
    /// an app layer's apps and sites, null for the others
    pub matches: Value,
    pub is_edited: bool,
    pub has_problem: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub title: String,
    /// all that it does, in a line
    pub words: String,
    /// what a press does, or for an encoder a turn ⟲ and one ⟳
    pub caps: Vec<Cap>,
    /// what the app calls it on this layer
    pub label: Option<String>,
    /// for an encoder at rest, turned left and turned right
    pub leds: Vec<Led>,
    /// whether the layer has a haptic for it
    pub has_haptic: bool,
    /// whether Reset would change it
    pub is_changed: bool,
    pub is_edited: bool,
    pub has_problem: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cap {
    pub text: String,
    /// whether the layer leaves it to the one below
    pub is_below: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ball {
    pub title: String,
    pub words: String,
    pub is_changed: bool,
    pub is_edited: bool,
}

/// A change that isn't saved.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    pub at: Value,
    pub title: String,
    pub was: String,
    pub now: String,
    /// why it can't be saved as it is
    pub refused: Option<String>,
    /// what another computer has put there since, if that's why
    pub theirs: Option<String>,
    /// whether its layer or its keycode is there to look at
    pub is_there: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trouble {
    pub at: Value,
    pub title: String,
    pub why: String,
    pub is_there: bool,
}

/// What the page is made from.
pub struct Now<'a> {
    /// the setup with the changes in it that can go in
    pub look: &'a Lookup<'a>,
    pub templates: Templates<'a>,
    /// whether the keyboard has said what it's set to
    pub has_settings: bool,
    pub changes: &'a [Change],
    pub refused: &'a [(Place, Refused)],
    /// everything that a board can't use
    pub problems: &'a [Problem],
    /// those that the changes bring
    pub broken: &'a [Problem],
}

/// The layers as the app lists them.
fn in_order<'a>(look: &Lookup<'a>) -> Vec<&'a Layer> {
    let mut all: Vec<_> = look.setup.layers.iter().collect();
    all.sort_by_key(|layer| {
        let title = words::layer(layer).to_lowercase();
        (layer.when != When::Always, layer.when.is_app(), look.board.layer(&layer.name), title)
    });
    all
}

/// What's on show besides the layer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub open: Option<Open>,
    /// a keycode that's being changed
    pub keycode: Option<String>,
}

/// What couldn't come along with a copy, in words, each once. Null if it all did.
pub fn left_out(look: &Lookup, problems: &[Problem]) -> Value {
    let mut all: Vec<_> =
        problems.iter().map(|Problem { at, why }| format!("{}: {why}", words::place(look, at))).collect();
    all.dedup();
    if all.is_empty() { Value::Null } else { json!(all) }
}

/// The page for a layer, or for the bottom one if that's gone.
pub fn look(now: &Now, layer: &str, page: &Page) -> Result<Look, String> {
    let Now { look, templates, has_settings, changes, refused, problems, broken } = *now;
    let layers = in_order(look);
    let shown = layers.iter().find(|one| one.name == layer).or(layers.first()).ok_or("the keyboard has no layers")?;
    let view = View { stack: Stack::new(look, shown), templates, has_settings, changes, problems };
    let is_there = |at: &Place| match at {
        Place::Keycode(name) => look.setup.keycodes.contains_key(name),
        Place::Keyboard(_) | Place::Template => true,
        _ => at.layer().is_some_and(|name| look.setup.layer(name).is_some()),
    };
    let has_problem = |on: &str| problems.iter().any(|problem| problem.at.layer() == Some(on));
    let row = |layer: &&Layer| Row {
        name: layer.name.clone(),
        title: words::layer(layer),
        words: words::when(look, layer),
        colour: Stack::new(look, layer).colour(false).colour,
        matches: if layer.when.is_app() { when_json(&layer.when)["match"].take() } else { Value::Null },
        is_edited: changes.iter().any(|change| change.at.layer() == Some(&layer.name)),
        has_problem: has_problem(&layer.name),
    };
    let edit = |Change { at, was, now }: &Change| {
        let refused = refused.iter().find(|(place, _)| place == at).map(|(_, why)| why);
        Edit {
            at: place_json(at),
            title: words::place(look, at),
            was: view.said_at(at, was.as_ref()),
            now: view.said_at(at, now.as_ref()),
            refused: refused.map(|why| match why {
                Refused::Changed(_) => "It was changed on another computer too".into(),
                Refused::Wrong(why) => why.clone(),
            }),
            theirs: refused.and_then(|why| match why {
                Refused::Changed(there) => Some(view.said_at(at, there.as_ref())),
                Refused::Wrong(_) => None,
            }),
            is_there: is_there(at),
        }
    };
    let trouble = |Problem { at, why }: &Problem| Trouble {
        at: place_json(at),
        title: words::place(look, at),
        why: why.clone(),
        is_there: is_there(at),
    };
    Ok(Look {
        layer: shown.name.clone(),
        title: words::layer(shown),
        layers: layers.iter().map(row).collect(),
        parts: PartId::all().map(|id| (id.name(), view.look(id))).collect(),
        balls: [true, false].map(|is_left| view.ball(is_left)),
        screen: match shown.when {
            When::Trackball => view.stack.layers.last().map(|layer| layer.screen_label()).unwrap_or_default(),
            _ => shown.screen_label(),
        },
        fins: view.fins(),
        posts: view.posts(),
        editor: page.open.map(|open| view.editor(open)),
        keycode: page.keycode.as_ref().and_then(|name| keycodes::made(&view, name)),
        template: (page.open == Some(Open::Keyboard)).then(|| view.made()),
        restarts: changes.iter().any(takes_restart),
        edits: changes.iter().map(edit).collect(),
        problems: broken.iter().map(trouble).collect(),
    })
}

impl View<'_> {
    fn at(&self, part: PartId, field: PartField) -> Place {
        Place::Part(self.layer().name.clone(), part, field)
    }

    fn look(&self, id: PartId) -> Part {
        let fields = id.fields();
        let is_any = |is: &dyn Fn(PartField) -> bool| fields.iter().any(|field| is(*field));
        let keys = [PartField::Key, PartField::Ccw, PartField::Cw].into_iter().filter(|field| fields.contains(field));
        let cap = |field: PartField| {
            let row = self.part(id, field).rows.swap_remove(0);
            Cap { text: row.cap.unwrap_or_default(), is_below: row.own.is_null() }
        };
        let leds = LEDS.into_iter().filter(|field| fields.contains(field));
        let haptics = [PartField::Haptic, PartField::CcwHaptic, PartField::CwHaptic];
        Part {
            title: words::part(id),
            words: self.words(id),
            caps: keys.map(cap).collect(),
            label: self.stack.first(id, PartField::Label).map(|(_, label)| self.said_label(label)),
            leds: leds.map(|field| self.stack.led(id, field)).collect(),
            has_haptic: haptics.iter().any(|field| self.layer().get(id, *field).is_some()),
            is_changed: is_any(&|field| self.is_changed(id, field)),
            is_edited: is_any(&|field| self.is_edited(&self.at(id, field))),
            has_problem: is_any(&|field| self.problems.iter().any(|problem| problem.at == self.at(id, field))),
        }
    }

    fn said_label(&self, label: model::PartValue) -> String {
        match label {
            model::PartValue::Label(label) => label,
            _ => String::new(),
        }
    }

    /// What a part does, as a line over the board says it.
    fn words(&self, id: PartId) -> String {
        let said = |field: PartField| {
            let row = self.part(id, field).rows.swap_remove(0);
            match row.from {
                Some(from) => format!("{} from {from}", row.words),
                None => row.words,
            }
        };
        let mut all = Vec::new();
        for field in id.fields() {
            let words = match field {
                PartField::Key => said(*field),
                PartField::Ccw => format!("⟲ {}", said(*field)),
                PartField::Cw => format!("⟳ {}", said(*field)),
                PartField::Led => format!("LED {}", said(*field)),
                PartField::Animation if self.stack.led(id, PartField::Led).moves.is_some() => said(*field),
                PartField::Haptic | PartField::CcwHaptic | PartField::CwHaptic
                    if self.layer().get(id, *field).is_some() =>
                {
                    format!("haptic {}", said(*field))
                }
                _ => continue,
            };
            all.push(words);
        }
        all.join(" · ")
    }

    fn ball(&self, is_left: bool) -> Ball {
        let editor = self.editor(Open::Ball { is_left });
        let rows = editor.sections.iter().flat_map(|section| &section.tabs).flat_map(|tab| &tab.fields);
        let own = rows.flat_map(|field| &field.rows).filter(|row| !row.own.is_null());
        let own: Vec<_> = own.map(|row| format!("{} {}", words::lower_first(row.title), row.words)).collect();
        Ball {
            title: editor.title,
            words: match own.is_empty() {
                true if self.stack.layers.len() == 1 => "Default".into(),
                true => "Same as the layer below".into(),
                false => own.join(" · "),
            },
            is_changed: self.is_ball_changed(if is_left { "left" } else { "right" }),
            is_edited: self.is_edited(&Place::Setting(self.layer().name.clone(), LayerField::Trackball)),
        }
    }

    /// The layer's, shift's, command's and the mouse layer's.
    fn fins(&self) -> [Option<Led>; 4] {
        let mouse = (self.layer().when == When::Trackball).then(|| Led::plain(model::Hs(170, 255)));
        [Some(self.stack.colour(true)), None, None, mouse]
    }

    /// Older pedals have the colours of the keyboard's own layers built in, as the template has them.
    fn posts(&self) -> Led {
        let mut posts = self.stack.colour(false);
        if self.stack.look.board.has_older_pedals() && !self.layer().when.is_app() {
            let theirs =
                self.templates.base().layer(&self.layer().name).and_then(|layer| layer.settings.colour.clone());
            let colour = theirs.and_then(|colour| self.stack.look.colour(&colour).ok());
            posts.colour = colour.map(words::hex).or(posts.colour);
        }
        posts
    }
}

/// Reads what a request is about: what's `open` on the layer, and the `keycode` that's being changed.
pub fn read_page(request: &Value) -> Result<Page, String> {
    let keycode = request["keycode"].as_str().map(keycode_name).filter(|name| !name.is_empty());
    Ok(Page { open: read_open(&request["open"])?, keycode })
}

fn takes_restart(change: &Change) -> bool {
    let is_recorded = |value: &Option<Value>| {
        value.as_ref().is_some_and(|value| *value == true || value["right"] == true || value["left"] == true)
    };
    match change.at {
        // which one it is doesn't matter to the keyboard
        Place::Keyboard(KeyboardField::RecordMotion) => is_recorded(&change.was) != is_recorded(&change.now),
        Place::Keyboard(field) => field.needs_restart(),
        _ => false,
    }
}

/// A part, a trackball, the layer, or what's the same on every layer.
fn read_open(value: &Value) -> Result<Option<Open>, String> {
    if value.is_null() {
        return Ok(None);
    }
    if let Some(name) = value["part"].as_str() {
        return PartId::from_name(name).map(|part| Some(Open::Part(part))).ok_or_else(|| format!("there's no {name}"));
    }
    match value["ball"].as_str() {
        Some("left") => Ok(Some(Open::Ball { is_left: true })),
        Some("right") => Ok(Some(Open::Ball { is_left: false })),
        Some(other) => Err(format!("there's no {other} ball")),
        None if *value == json!("layer") => Ok(Some(Open::Layer)),
        None if *value == json!("keyboard") => Ok(Some(Open::Keyboard)),
        None if *value == json!("motion") => Ok(Some(Open::Motion)),
        None if *value == json!("wled") => Ok(Some(Open::Wled)),
        None => Err(format!("{value} can't be opened")),
    }
}
