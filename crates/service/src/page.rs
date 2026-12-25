//! What the app's Keyboard page asks for: a layer as it looks with the changes that aren't saved yet, and what there is to
//! choose from.

use std::sync::Arc;

use engine::{LOCKS_OUT, Loaded};
use model::{Device, HapticEffect, Pedals, Place, Problem};
use serde_json::{Value, json};
use wire::files::{Change, Refused, as_written, edit, not_there, rebase, settle};
use wire::signals::Half;

use crate::Parts;

type Result<T> = std::result::Result<T, String>;

/// A keyboard's setup with some changes in it.
struct Draft {
    saved: Arc<Loaded>,
    now: Loaded,
    pedals: Option<Pedals>,
    changes: Vec<Change>,
    /// the ones that couldn't go in
    refused: Vec<(Place, Refused)>,
}

fn read_changes(list: &Value) -> Result<Vec<Change>> {
    list.as_array().into_iter().flatten().map(Change::read).collect()
}

impl Draft {
    fn new(parts: &Parts, board: &str, request: &Value) -> Result<Draft> {
        // edits go on while it's unplugged
        let saved = parts.engine.last_setup(board).ok_or("it isn't plugged in, or not read yet")?;
        let pedals = parts.engine.pedals();
        let (mut changes, since) = (read_changes(&request["changes"])?, read_changes(&request["saved"])?);
        let (changes, setup, refused) = saved.look(pedals.as_ref(), |look| {
            if !since.is_empty() {
                changes = rebase(look, &changes, &since);
            }
            let changes = match &request["edit"] {
                Value::Null => changes,
                what => edit(look, saved.template(), changes, what)?,
            };
            let (setup, refused) = settle(look, &changes);
            Ok::<_, String>((changes, setup, refused))
        })?;
        let now = saved.with_setup(&setup)?;
        let mut changes = now.look(pedals.as_ref(), |look| as_written(look, changes, &refused));
        // while a save runs, the app still has to hear which of its changes are in it
        if request["isSaving"] != true {
            changes = saved.look(pedals.as_ref(), |look| not_there(look, changes));
        }
        Ok(Draft { now, saved, pedals, changes, refused })
    }

    fn look(&self, layer: &str, open: Option<view::Open>) -> Result<Value> {
        let pedals = self.pedals.as_ref();
        let mut problems = self.now.problems(pedals);
        if self.now.locks_out() {
            problems.insert(0, Problem::new(Place::File("the whole setup".into()), LOCKS_OUT));
        }
        let page = self.now.look(pedals, |look| {
            let now = view::Now {
                look,
                template: self.saved.template(),
                changes: &self.changes,
                refused: &self.refused,
                problems: &problems,
            };
            view::look(&now, layer, open)
        })?;
        let mut page = json!(page);
        page["changes"] = self.changes.iter().map(Change::json).collect();
        Ok(page)
    }
}

/// What a request says it's for.
fn device(request: &Value) -> Device {
    if request["pedals"] == true { Device::Pedals } else { Device::Keyboard }
}

impl Parts {
    /// A layer with the unsaved `changes`, after an `edit` to them if the request has one. `saved` is what has been saved
    /// since the app got the list.
    pub fn look(&self, board: &str, request: &Value) -> Result<Value> {
        let open = view::read_open(&request["open"])?;
        Draft::new(self, board, request)?.look(request["layer"].as_str().unwrap_or_default(), open)
    }

    /// What there is to choose from.
    pub fn about(&self, board: &str, request: &Value) -> Result<Value> {
        let draft = Draft::new(self, board, request)?;
        Ok(json!(draft.now.look(draft.pedals.as_ref(), view::about)))
    }

    /// What a keycode does: one that was typed, or that of a key that was pressed.
    pub fn keycode(&self, board: &str, request: &Value) -> Result<Value> {
        let name = match (request["text"].as_str(), request["key"].as_str()) {
            (Some(text), _) => text.to_string(),
            (_, Some(key)) => {
                let held: Vec<_> = request["held"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                view::recorded(key, &held)?
            }
            _ => return Err("it has no text and no key".into()),
        };
        let draft = Draft::new(self, board, request)?;
        draft.now.look(draft.pedals.as_ref(), |look| Ok(json!(view::typed(look, &name, device(request))?)))
    }

    /// Lets the user feel an effect.
    pub fn play(&self, board: &str, request: &Value) -> Result<Value> {
        let effect = HapticEffect(request["effect"].as_str().ok_or("it doesn't say which effect")?.into());
        let half = match request["half"].as_str() {
            Some("left") => Half::Left,
            Some("right") => Half::Right,
            _ => Half::Both,
        };
        self.engine.play(board, &effect, half).map(|()| Value::Null)
    }
}
