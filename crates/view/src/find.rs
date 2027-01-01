//! What in a setup fits what the user has typed: keys by what they do, what they're called or their keycode, keycodes,
//! and the keyboard's own settings.

use model::{Device, KeyboardField, Keycode, Lookup, PartField, PartId, PartKind, PartValue, Place};
use serde::Serialize;
use serde_json::Value;
use wire::files::place_json;

use crate::{settings, words};

/// How many there are at most.
const MOST: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub at: Value,
    pub title: String,
    /// where it is
    pub words: String,
}

/// How well something fits, the lower the better, by the best of its names.
fn rank(wanted: &str, names: &[&str]) -> Option<usize> {
    let one = |name: &&str| {
        let name = name.to_lowercase();
        let name = name.strip_prefix("kc_").unwrap_or(&name).replace('_', " ");
        let is_word = || name.split([' ', ',', '(']).any(|word| word.starts_with(wanted));
        match name.find(wanted)? {
            _ if name == wanted => Some(0),
            0 => Some(1),
            _ if is_word() => Some(2),
            _ => Some(3),
        }
    };
    names.iter().filter_map(one).min()
}

pub fn find(look: &Lookup, typed: &str) -> Vec<Found> {
    let wanted = typed.trim().to_lowercase();
    let wanted = wanted.strip_prefix("kc_").unwrap_or(&wanted).replace('_', " ");
    if wanted.is_empty() {
        return vec![];
    }
    let mut all = Vec::new();
    let mut add = |names: &[&str], at: &Place, title: String, words: String| {
        if let Some(rank) = rank(&wanted, names) {
            all.push((rank, Found { at: place_json(at), title, words }));
        }
    };
    for name in look.setup.keycodes.keys() {
        let title = words::named(look, name, Device::Keyboard).title;
        let words = if title == *name { String::new() } else { title.clone() };
        add(&[name, &title], &Place::Keycode(name.clone()), name.clone(), words);
    }
    for field in KeyboardField::ALL.iter().copied() {
        let title = settings::title(field);
        // the part after the comma is what it's called on its page
        add(&[title.rsplit(", ").next().unwrap_or(title), title], &Place::Keyboard(field), title.into(), String::new());
    }
    for layer in &look.setup.layers {
        for id in PartId::all() {
            let on = if id.kind() == PartKind::Pedal { Device::Pedals } else { Device::Keyboard };
            let label = match layer.get(id, PartField::Label) {
                Some(PartValue::Label(label)) => label.clone(),
                _ => String::new(),
            };
            for field in [PartField::Key, PartField::Ccw, PartField::Cw] {
                let Some(PartValue::Key(Keycode(name))) = layer.get(id, field) else { continue };
                let words = words::keycode(look, &Keycode(name.clone()), on);
                let at = Place::Part(layer.name.clone(), id, field);
                add(
                    &[&words.title, &words.cap, &name, &label, &words::part(id)],
                    &at,
                    words.title.clone(),
                    words::used_at(look, &at),
                );
            }
        }
    }
    // it's a stable sort: those that fit as well stay in their order
    all.sort_by_key(|(rank, _)| *rank);
    all.into_iter().map(|(_, found)| found).take(MOST).collect()
}
