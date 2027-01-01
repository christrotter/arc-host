//! What the app's pages for a keyboard ask for: how all of it looks with the changes that aren't saved yet, and what there
//! is to choose from.

use engine::{LOCKS_OUT, Level, Loaded, Tag};
use model::{Device, HapticEffect, KeyboardSettings, Pedals, Place, Problem};
use serde_json::{Value, json};
use wire::files::{Change, Refused, Templates, as_written, edit, haptic_motor, not_there, rebase, settle};
use wire::signals::Half;

use crate::Parts;

type Result<T> = std::result::Result<T, String>;

/// A keyboard's setup with some changes in it.
struct Draft {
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
        let what = &request["edit"];
        let restored = match what["do"] == "restore" {
            true => Some(saved.changes_to(&parts.files_to_restore(board, what)?)?),
            false => None,
        };
        let (changes, setup, refused) = saved.look(pedals.as_ref(), |look| {
            if !since.is_empty() {
                changes = rebase(look, &changes, &since);
            }
            let changes = match restored {
                Some(restored) => restored,
                None if what.is_null() => changes,
                None => {
                    // an upgrade among the changes counts already
                    let (now, _) = settle(look, &changes);
                    let templates = Templates { ours: saved.template_of(&now), newest: saved.factory() };
                    edit(look, templates, changes, what)?
                }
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
        Ok(Draft { now, pedals, changes, refused })
    }

    fn look(&self, layer: &str, page: &view::Page) -> Result<Value> {
        let pedals = self.pedals.as_ref();
        let mut problems = self.now.problems(pedals);
        if self.now.locks_out() {
            problems.insert(0, Problem::new(Place::File("the whole setup".into()), LOCKS_OUT));
        }
        let shown = self.now.look(pedals, |look| {
            let now = view::Now {
                look,
                templates: Templates { ours: self.now.template_of(&self.now.setup), newest: self.now.factory() },
                has_settings: self.now.has_settings,
                changes: &self.changes,
                refused: &self.refused,
                problems: &problems,
            };
            view::look(&now, layer, page)
        })?;
        let mut page = json!(shown);
        page["changes"] = self.changes.iter().map(Change::json).collect();
        Ok(page)
    }
}

/// What a request says it's for.
fn device(request: &Value) -> Device {
    if request["pedals"] == true { Device::Pedals } else { Device::Keyboard }
}

impl Parts {
    /// A page with the unsaved `changes`, after an `edit` to them if the request has one. `saved` is what has been saved
    /// since the app got the list. An edit can also be `restore`, with a `time` or a `folder`: then what turns the setup
    /// into that backup's are all the changes there are.
    pub fn look(&self, board: &str, request: &Value) -> Result<Value> {
        let mut page = view::read_page(request)?;
        let draft = Draft::new(self, board, request)?;
        if request["edit"]["do"] == "new" {
            // it's the last change, and only the core knows its name
            page.keycode = draft.changes.iter().rev().find_map(|change| match &change.at {
                Place::Keycode(name) => Some(name.clone()),
                _ => None,
            });
        }
        draft.look(request["layer"].as_str().unwrap_or_default(), &page)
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

    /// Lets the user feel an effect, or what keys feel like with another motor.
    pub fn play(&self, board: &str, request: &Value) -> Result<Value> {
        if let Some(motor) = request.get("motor") {
            let motor = haptic_motor(motor)?.ok_or("it doesn't say which motor")?;
            let settings = self.engine.setup(board).map(|loaded| loaded.setup.keyboard.clone()).unwrap_or_default();
            let of_keys =
                |settings: KeyboardSettings| settings.haptic?.keys.filter(|effect| effect.0 != HapticEffect::OFF);
            let effect = of_keys(settings).or_else(|| of_keys(KeyboardSettings::built_in())).expect("keys have one");
            self.engine.play_as(board, &motor, &effect)?;
            self.log.write(Level::Debug, &[Tag::Haptic], Some(board), &format!("tries a motor with {}", effect.0), &[]);
            return Ok(Value::Null);
        }
        let effect = HapticEffect(request["effect"].as_str().ok_or("it doesn't say which effect")?.into());
        let half = match request["half"].as_str() {
            Some("left") => Half::Left,
            Some("right") => Half::Right,
            _ => Half::Both,
        };
        self.engine.play(board, &effect, half)?;
        self.log.write(Level::Debug, &[Tag::Haptic], Some(board), &format!("plays {}", effect.0), &[]);
        Ok(Value::Null)
    }
}
