//! What the user does to a list of unsaved changes. The app sends that and gets the new list, so it never has to know what
//! was there before, what a value is made of, or what Reset puts back.

use std::collections::{BTreeMap, BTreeSet};

use model::{
    Device, Does, KeyboardField, KeyboardValue, Keycode, Kind, LayerField, Led, Lookup, NamedKeycode, PartField,
    PartId, PartValue, Place, Setup, is_qmks_name, replace_names,
};
use serde_json::{Map, Value, json};

use super::changes::{
    Change, Refused, Result, layer_json, part_json, put, read_place, settle, settle_in, template_json, value_at,
};
use super::compare::upgrade;
use super::values::{self, File, Object, Writer};
use crate::gaps::gap;

/// The changes to a keyboard's setup that aren't saved yet.
struct Edits<'a> {
    writer: Writer<'a>,
    changes: Vec<Change>,
}

/// What a keyboard's setup is made from.
#[derive(Clone, Copy)]
pub struct Templates<'a> {
    /// the version that the setup with the changes in it was made from, if that's known
    pub ours: Option<&'a Setup>,
    /// the one that its firmware came with, which can be a later one
    pub newest: &'a Setup,
}

impl<'a> Templates<'a> {
    /// What Reset puts back.
    pub fn base(&self) -> &'a Setup {
        self.ours.unwrap_or(self.newest)
    }
}

/// Does one of these to the changes, or says why it can't be done:
///
/// | `do` | |
/// |---|---|
/// | `set` | what's `at` a place becomes `now`, or only what's under `path` in it. Without `now` it's left to the layer below, or to the keyboard's settings. A keycode that has a led for its keys brings it along |
/// | `reset` | what's `at` a place, and under `path` in it, becomes what the template has. Without a `field` that's everything on a `part`, and without that everything of the `layer`'s own. At `{"keyboard": true}` it's all of the keyboard's own settings but WLED's address and which motors it has. The template has nothing for an app layer, and none of these settings: they're the firmware's then |
/// | `add` | an app layer `at` a new name, on `when`, which starts as the layer `like` is if there's one. Or a keycode `at` a name, of a `kind` |
/// | `new` | a keycode that types a text, which is still empty, under a free name that's made from what was `typed` |
/// | `rename` | the app layer or the keycode `at` a name gets another one, `to`. Whatever has the keycode has it by that one then |
/// | `remove` | the app layer or the keycode `at` a name. The keycode's keys get back what the template has |
/// | `each` | does the same to all `parts`: the `edit` is a `set` or a `reset` of one of them. Those that don't have its field stay as they are |
/// | `paste` | what's on some parts of the layer `from` goes on others of the layer `to`, as it is now: `parts` has pairs of them. Two that don't have the same settings are left out, and so is what that layer can't have |
/// | `drop` | takes back the change `at` a place |
/// | `keep` | the change `at` a place counts, whatever another computer has put there meanwhile |
/// | `upgrade` | everything that a later version of the template has another way, apart from what the user has changed. What's at a place in the list `take` goes in even so |
pub fn edit(look: &Lookup, templates: Templates, changes: Vec<Change>, what: &Value) -> Result<Vec<Change>> {
    let mut edits = Edits { writer: Writer { look, file: File::Api }, changes };
    let template = templates.base();
    if what["do"] == "each" {
        let mut changes = edits.changes;
        for one in each(what)? {
            changes = edit(look, templates, changes, &one)?;
        }
        return Ok(changes);
    }
    let mut fields = Object::new(what)?;
    let path = fields.take("path").and_then(Value::as_array).into_iter().flatten();
    let path = path.map(values::text).collect::<Result<Vec<_>>>()?;
    let mut need = |name: &str| fields.take(name).ok_or_else(|| format!("it has no {name}"));
    let done = values::text(need("do")?)?;
    match done.as_str() {
        "paste" => {
            let (from, to) = (values::text(need("from")?)?, values::text(need("to")?)?);
            let pairs = need("parts")?.as_array().into_iter().flatten();
            let pairs = pairs.map(|pair| Ok((read_part(&pair[0])?, read_part(&pair[1])?)));
            edits.paste(&from, &to, &pairs.collect::<Result<Vec<_>>>()?)?;
        }
        "upgrade" => {
            let take = fields.take("take").and_then(Value::as_array).into_iter().flatten();
            let take = take.map(|at| read_place(&mut Object::new(at)?)).collect::<Result<Vec<_>>>()?;
            edits.upgrade(templates, &take)?;
        }
        "add" => match read_place(&mut Object::new(need("at")?)?)? {
            Place::Layer(name) => {
                let when = need("when")?;
                let like = fields.take("like").map(values::text).transpose()?;
                let mut layer = like.map_or(Ok(json!({})), |like| edits.copy(&like))?;
                layer["when"] = when.clone();
                edits.add_layer(&name, layer)?;
            }
            Place::Keycode(name) => edits.add_keycode(&name, &values::text(need("kind")?)?)?,
            _ => return Err(ONLY_THESE.into()),
        },
        "new" => {
            let typed = fields.take("typed").map(values::text).transpose()?;
            let name = edits.name_from(typed.as_deref().unwrap_or_default(), "");
            edits.add_keycode(&name, "text")?;
        }
        "rename" => match (read_place(&mut Object::new(need("at")?)?)?, values::text(need("to")?)?) {
            (Place::Layer(name), to) => edits.rename_layer(&name, &to)?,
            (Place::Keycode(name), to) => edits.rename_keycode(&name, &to)?,
            _ => return Err(ONLY_THESE.into()),
        },
        "remove" => match read_place(&mut Object::new(need("at")?)?)? {
            Place::Layer(name) => edits.remove_layer(&name)?,
            Place::Keycode(name) => edits.remove_keycode(template, &name)?,
            _ => return Err(ONLY_THESE.into()),
        },
        "reset" => {
            let at = need("at")?;
            let all = match (at["layer"].as_str(), at["part"].as_str(), &at["field"]) {
                _ if at["keyboard"] == true => {
                    let stays = |field: &KeyboardField| field.stays() || *field == KeyboardField::Wled;
                    let all = KeyboardField::ALL.iter().filter(|field| !stays(field));
                    all.map(|field| Place::Keyboard(*field)).collect()
                }
                (Some(layer), Some(part), Value::Null) => {
                    let part = part_called(part)?;
                    part.fields().iter().map(|field| Place::Part(layer.into(), part, *field)).collect()
                }
                (Some(layer), None, Value::Null) => {
                    LayerField::ALL.iter().map(|field| Place::Setting(layer.into(), *field)).collect()
                }
                _ => vec![read_place(&mut Object::new(at)?)?],
            };
            all.into_iter().try_for_each(|at| edits.reset(template, at, &path))?;
        }
        _ => {
            let at = read_place(&mut Object::new(need("at")?)?)?;
            match done.as_str() {
                "set" => edits.set(at, &path, fields.take("now").cloned())?,
                "drop" => edits.take_back(&at),
                "keep" => edits.keep(&at)?,
                other => return Err(format!("there's no way to {other} a change")),
            }
        }
    }
    edits.changes.retain(|change| change.was != change.now);
    Ok(edits.changes)
}

fn part_called(name: &str) -> Result<PartId> {
    PartId::from_name(name).ok_or_else(|| format!("there's no {name}"))
}

fn read_part(name: &Value) -> Result<PartId> {
    part_called(name.as_str().unwrap_or_default())
}

/// The same edit for each of the parts that has its field.
fn each(what: &Value) -> Result<Vec<Value>> {
    let one = &what["edit"];
    if !matches!(one["do"].as_str(), Some("set" | "reset")) || !one["at"]["part"].is_string() {
        return Err("only what's on a part can be changed on a few at once".into());
    }
    let parts = what["parts"].as_array().into_iter().flatten().map(read_part).collect::<Result<Vec<_>>>()?;
    let field = one["at"]["field"].as_str();
    let has_it = |part: &PartId| field.is_none_or(|field| part.fields().iter().any(|own| own.name() == field));
    let with = |part: PartId| {
        let mut one = one.clone();
        one["at"]["part"] = json!(part.name());
        one
    };
    Ok(parts.into_iter().filter(has_it).map(with).collect())
}

/// A keycode's name as somebody typed it, as one word.
pub fn keycode_name(typed: &str) -> String {
    typed.trim().replace([' ', '-'], "_")
}

/// A free name for a keycode that's made from a text, in QMK's way: `HELLO_WORLD`, or `HELLO_WORLD_2` if that's taken.
/// `own` is the name that it has already.
pub fn name_from(look: &Lookup, text: &str, own: &str) -> String {
    Edits { writer: Writer { look, file: File::Api }, changes: vec![] }.name_from(text, own)
}

const MOST_LETTERS: usize = 24;
const ONLY_THESE: &str = "only an app layer or a keycode comes, goes or gets another name";

/// The unsaved changes after some were saved, while more were made or some taken back. The look has the setup with the save
/// in it. A list that's older than the save comes out as what brings its state back, so Undo doesn't stop at a save.
pub fn rebase(look: &Lookup, changes: &[Change], saved: &[Change]) -> Vec<Change> {
    let writer = Writer { look, file: File::Api };
    let mut before = look.setup.clone();
    for Change { at, was, .. } in saved.iter().rev() {
        // one that can't be put back was changed again since then
        _ = put(&mut before, at, was.as_ref());
    }
    let (wanted, refused) = settle_in(before, &writer, changes);
    let has = |list: &[Change], at: &Place| list.iter().any(|change| change.at == *at);
    // if a layer came or went as a whole in either, it's compared thing by thing
    let is_whole = |name: &str| {
        let whole = Place::Layer(name.into());
        (has(saved, &whole) || has(changes, &whole)) && saved.iter().any(|change| change.at.layer() == Some(name))
    };
    let mut places = Vec::new();
    for Change { at, .. } in saved.iter().chain(changes) {
        match at.layer().filter(|name| is_whole(name)) {
            Some(name) if look.setup.layer(name).is_some() && wanted.layer(name).is_some() => {
                places.push(Place::When(name.into()));
                places.extend(LayerField::ALL.iter().map(|field| Place::Setting(name.into(), *field)));
                let parts = PartId::all().flat_map(|part| part.fields().iter().map(move |field| (part, *field)));
                places.extend(parts.map(|(part, field)| Place::Part(name.into(), part, field)));
            }
            Some(name) => places.push(Place::Layer(name.into())),
            None => places.push(at.clone()),
        }
    }
    let mut seen = BTreeSet::new();
    places.retain(|at| seen.insert(at.clone()));
    let change = |at: Place| {
        let is_saved = has(saved, &at) || at.layer().is_some_and(is_whole);
        if !is_saved || refused.iter().any(|(place, _)| *place == at) {
            return changes.iter().find(|change| change.at == at).cloned();
        }
        let now = value_at(&writer, &wanted, &at).ok()?;
        let was = value_at(&writer, look.setup, &at).ok()?;
        (was != now).then_some(Change { at, was, now })
    };
    places.into_iter().filter_map(change).collect()
}

/// The changes with each value in the words that the keyboard's files have for it, which are others for a few. The look
/// has the setup with the changes in it, read back from its files. What changes nothing then is gone.
pub fn as_written(look: &Lookup, mut changes: Vec<Change>, refused: &[(Place, Refused)]) -> Vec<Change> {
    let writer = Writer { look, file: File::Api };
    for change in &mut changes {
        // a layer that's added stays apart from the changes on it, and has come from values that were written already
        let is_whole = matches!(change.at, Place::Layer(_));
        if is_whole || refused.iter().any(|(at, _)| *at == change.at) {
            continue;
        }
        if let Ok(there) = value_at(&writer, look.setup, &change.at) {
            change.now = there;
        }
    }
    changes.retain(|change| change.was != change.now);
    changes
}

/// The changes that the keyboard doesn't have yet. It can have some: they were saved and the app didn't hear of it, or
/// another computer made the same ones. The look has the keyboard's setup.
pub fn not_there(look: &Lookup, mut changes: Vec<Change>) -> Vec<Change> {
    // a layer that's added with things on it is there all at once
    if rebase(look, &changes, &changes).is_empty() {
        return Vec::new();
    }
    let writer = Writer { look, file: File::Api };
    changes.retain(|change| value_at(&writer, look.setup, &change.at).as_ref() != Ok(&change.now));
    changes
}

/// A value with something else under a path in it. An object that has nothing left is nothing. In a list the path has a
/// number, and one that's nothing is out of the list.
fn within(value: Option<Value>, path: &[String], now: Option<Value>) -> Option<Value> {
    let Some((first, rest)) = path.split_first() else { return now.filter(|now| !now.is_null()) };
    let mut fields = match value {
        Some(Value::Array(list)) => {
            let at = first.parse().ok();
            let one = |(i, one)| if Some(i) == at { within(Some(one), rest, now.clone()) } else { Some(one) };
            return Some(list.into_iter().enumerate().filter_map(one).collect());
        }
        Some(Value::Object(fields)) => fields,
        _ => Map::new(),
    };
    let inner = within(fields.remove(first), rest, now);
    fields.extend(inner.map(|inner| (first.clone(), inner)));
    (!fields.is_empty()).then(|| fields.into())
}

fn kind_of(name: &Value) -> Result<Kind> {
    let found = Kind::ALL.iter().find(|(one, _)| name == one);
    found.map(|(_, kind)| *kind).ok_or_else(|| format!("{name} isn't a kind of keycode"))
}

/// Two leds that show the same, though one has a name and the other has numbers.
fn same_led(look: &Lookup, one: &Led, other: &Led) -> bool {
    match (one, other) {
        (Led::Colour(one), Led::Colour(other)) => one == other || look.colour(one).ok() == look.colour(other).ok(),
        _ => one == other,
    }
}

/// Why a keycode with these uses can't be removed: what would another one do without it?
pub fn why_kept(uses: &[Place]) -> Option<String> {
    let others = uses.iter().filter_map(|at| if let Place::Keycode(other) = at { Some(other.as_str()) } else { None });
    let others: Vec<_> = others.collect();
    (!others.is_empty())
        .then(|| format!("it's part of {}, so that has to do something else first", others.join(" and ")))
}

impl Edits<'_> {
    /// The setup with the changes in.
    fn setup(&self) -> Setup {
        settle(self.writer.look, &self.changes).0
    }

    /// What's at a place with the changes in.
    fn value(&self, at: &Place) -> Result<Option<Value>> {
        value_at(&self.writer, &self.setup(), at)
    }

    /// What's at a place on the keyboard.
    fn saved(&self, at: &Place) -> Result<Option<Value>> {
        value_at(&self.writer, self.writer.look.setup, at)
    }

    /// The change that's there already keeps what was there before it.
    fn put(&mut self, at: Place, now: Option<Value>) -> Result<()> {
        let was = self.value(&at)?;
        match self.changes.iter_mut().find(|change| change.at == at) {
            Some(change) => change.now = now,
            None => self.changes.push(Change { at: at.clone(), was, now }),
        }
        let refused = settle(self.writer.look, &self.changes).1;
        match refused.into_iter().find(|(place, _)| *place == at) {
            Some((_, Refused::Wrong(why))) => Err(why),
            _ => Ok(()),
        }
    }

    fn set(&mut self, at: Place, path: &[String], now: Option<Value>) -> Result<()> {
        if let Place::Keycode(name) = &at {
            return self.set_keycode(name, path, now);
        }
        let mut now = within(self.value(&at)?, path, now);
        // without a preset there's nothing to tune
        let is_animation =
            matches!(at, Place::Setting(_, LayerField::Animation) | Place::Part(_, _, PartField::Animation));
        now = now.filter(|now| !is_animation || now.get("preset").is_some());
        // another motor comes with its own values, and one with other values has another name. A wrong one is refused below
        if at == Place::Keyboard(KeyboardField::HapticMotor)
            && let Some(Ok(motor)) = now.as_ref().map(values::haptic_motor)
        {
            now = motor
                .map(|motor| motor.for_firmware(self.writer.look.board.has_motor_timing))
                .map(|motor| values::write_keyboard(&KeyboardValue::HapticMotor(motor)));
        }
        let led = self.led_for(&at, now.as_ref());
        self.put(at, now)?;
        led.map_or(Ok(()), |(at, led)| self.put(at, Some(led)))
    }

    /// What's on some parts goes on others. They're all read first, as one can be in both.
    fn paste(&mut self, from: &str, to: &str, parts: &[(PartId, PartId)]) -> Result<()> {
        let (setup, look) = (self.setup(), self.writer.look);
        let layer = |name: &str| setup.layer(name).ok_or_else(|| format!("there's no layer {name}"));
        let (source, target) = (layer(from)?, layer(to)?);
        let alike: Vec<_> = parts.iter().filter(|(one, other)| one.fields() == other.fields()).collect();
        if alike.is_empty() {
            return Err("these don't have the same settings".into());
        }
        for &&(one, other) in &alike {
            for field in one.fields() {
                let value = source.get(one, *field);
                if value.as_ref().is_some_and(|value| gap(look, &target.when, other, value).is_some()) {
                    continue;
                }
                let now = value.map(|value| part_json(look, other, &value));
                self.put(Place::Part(to.into(), other, *field), now)?;
            }
        }
        Ok(())
    }

    /// A keycode of the setup's can have a led for the keys that are given it.
    fn led_for(&self, at: &Place, now: Option<&Value>) -> Option<(Place, Value)> {
        let Place::Part(layer, part, PartField::Key) = at else { return None };
        let look = self.writer.look;
        let setup = self.setup();
        let led = setup.keycodes.get(now?.as_str()?.trim())?.led.clone();
        let led = PartValue::Led(led.filter(|_| part.has_led())?);
        let can_go = gap(look, &setup.layer(layer)?.when, *part, &led).is_none();
        can_go.then(|| (Place::Part(layer.clone(), *part, PartField::Led), part_json(look, *part, &led)))
    }

    fn upgrade(&mut self, Templates { ours, newest }: Templates, take: &[Place]) -> Result<()> {
        let (setup, look) = (self.setup(), self.writer.look);
        let found = upgrade(&Lookup::new(&setup, look.names, look.board, look.os), ours, newest);
        let clashes = found.clashes.into_iter().filter(|change| take.contains(&change.at));
        let version = Change {
            at: Place::Template,
            was: setup.template.as_ref().map(template_json),
            now: newest.template.as_ref().map(template_json),
        };
        for new in found.taken.into_iter().chain(clashes).chain([version]) {
            match self.changes.iter_mut().find(|change| change.at == new.at) {
                Some(change) => change.now = new.now,
                None => self.changes.push(new),
            }
        }
        Ok(())
    }

    fn reset(&mut self, template: &Setup, at: Place, path: &[String]) -> Result<()> {
        // it has no app layers
        let theirs = value_at(&self.writer, template, &at).unwrap_or_default();
        if let (Place::Keycode(name), None, []) = (&at, &theirs, path)
            && self.setup().keycodes.get(name).is_some_and(|named| named.does.kind().is_some())
        {
            return self.remove_keycode(template, name);
        }
        let theirs = path.iter().try_fold(theirs, |value, name| Some(value?.get(name).cloned())).flatten();
        self.set(at, path, theirs)
    }

    /// Something about a named keycode. One that the setup says nothing about yet is the keyboard's own or QMK's.
    fn set_keycode(&mut self, name: &str, path: &[String], now: Option<Value>) -> Result<()> {
        let at = Place::Keycode(name.into());
        let (setup, writer) = (self.setup(), &self.writer);
        let look = &Lookup::new(&setup, writer.look.names, writer.look.board, writer.look.os);
        let there = setup.keycodes.get(name);
        let as_kind = |named: NamedKeycode, kind| {
            let does = look.as_kind(&named.does, kind);
            Some(writer.named(&NamedKeycode { does, ..named }))
        };
        let now = match path {
            [field] if field == "kind" => {
                let there = there.filter(|named| named.does.kind().is_some());
                let there = there.ok_or_else(|| format!("{name} is what it is"))?;
                as_kind(there.clone(), kind_of(&now.unwrap_or_default())?)
            }
            _ => {
                let is_boards = |keycodes: &BTreeMap<String, u16>| keycodes.contains_key(name);
                let pedals = look.board.pedals.as_ref().map(|pedals| &pedals.keycodes);
                let own =
                    if is_boards(&look.board.keycodes) || pedals.is_some_and(is_boards) { "action" } else { "qmk" };
                let new = || (!path.is_empty()).then(|| json!({"kind": own}));
                within(there.map(|named| writer.named(named)).or_else(new), path, now)
            }
        };
        let new = now.as_ref().and_then(|now| values::read_named(now).ok()).map(|(named, _)| named);
        let now = match new {
            // there's only room for a plain key in these. With any other it's a tap / hold
            Some(new)
                if let Does::ModTap { tap, .. } | Does::LayerTap { tap, .. } = &new.does
                    && look.keycode(tap, Device::Keyboard).is_ok()
                    && !look.is_plain_key(tap) =>
            {
                as_kind(new, Kind::TapHold)
            }
            // there's nothing left to say about it
            Some(NamedKeycode { does: Does::Action | Does::Qmk, led: None, detail: None, .. }) => None,
            _ => now,
        };
        self.put(at, now)?;
        let led = |setup: &Setup| setup.keycodes.get(name).and_then(|named| named.led.clone());
        self.carry_led(name, led(&setup))
    }

    /// The firmware has a led for each key and none for a keycode. So a keycode's new one goes to all keys that have it, but
    /// for those with one of their own. `was` is the one that it had.
    fn carry_led(&mut self, name: &str, was: Option<Led>) -> Result<()> {
        let (setup, look) = (self.setup(), self.writer.look);
        let now = setup.keycodes.get(name).and_then(|named| named.led.clone());
        if now == was {
            return Ok(());
        }
        for at in setup.uses(name) {
            let Place::Part(layer, part, PartField::Key) = &at else { continue };
            let Some(there) = setup.layer(layer) else { continue };
            // one that's in something else, such as LSFT(NAME), never got its led
            let is_it = matches!(there.get(*part, PartField::Key), Some(PartValue::Key(key)) if key.0.trim() == name);
            let is_its = match there.get(*part, PartField::Led) {
                Some(PartValue::Led(led)) => was.as_ref().is_some_and(|was| same_led(look, &led, was)),
                _ => true,
            };
            if !is_it || !is_its || !part.has_led() {
                continue;
            }
            let led = now.clone().map(PartValue::Led);
            if led.as_ref().is_some_and(|led| gap(look, &there.when, *part, led).is_some()) {
                continue;
            }
            let led = led.map(|led| part_json(look, *part, &led));
            self.put(Place::Part(layer.clone(), *part, PartField::Led), led)?;
        }
        Ok(())
    }

    /// The name for a new keycode, as somebody typed it, if it can have that.
    fn free_name(&self, name: &str) -> Result<String> {
        let name = keycode_name(name);
        let (board, setup) = (self.writer.look.board, self.setup());
        let is_pedals = board.pedals.as_ref().is_some_and(|pedals| pedals.keycodes.contains_key(&name));
        let taken = [
            (setup.keycodes.contains_key(&name), "there's a keycode by that name already"),
            (is_qmks_name(&name), "that's the name of one of QMK's"),
            (board.keycodes.contains_key(&name) || is_pedals, "that's the name of one of the keyboard's own"),
            (board.layer(&name).is_some() || setup.layer(&name).is_some(), "that's the name of a layer"),
        ];
        taken.into_iter().find(|(is_taken, _)| *is_taken).map_or(Ok(name), |(_, why)| Err(why.into()))
    }

    fn name_from(&self, text: &str, own: &str) -> String {
        let words = text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty());
        let all = words.collect::<Vec<_>>().join("_").to_ascii_uppercase();
        let first = all.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
        let first = if first.is_empty() { "KEYCODE" } else { first };
        let fitting = |room: usize| first[..first.len().min(room)].trim_end_matches('_').to_string();
        let others = (2..).map(|number| format!("{}_{number}", fitting(MOST_LETTERS - 4)));
        let mut all = std::iter::once(fitting(MOST_LETTERS)).chain(others);
        all.find(|name| name == own || self.free_name(name).is_ok()).expect("there are names enough")
    }

    /// It does nothing until something's in it.
    fn add_keycode(&mut self, name: &str, kind: &str) -> Result<()> {
        let (name, look) = (self.free_name(name)?, self.writer.look);
        let does = look.as_kind(&Does::Action, kind_of(&json!(kind))?);
        let new = self.writer.named(&NamedKeycode { does, on: BTreeMap::new(), led: None, detail: None });
        self.put(Place::Keycode(name), Some(new))
    }

    fn rename_keycode(&mut self, name: &str, to: &str) -> Result<()> {
        let to = self.free_name(to)?;
        let mut setup = self.setup();
        let uses = setup.uses(name);
        let named = setup.keycodes.remove(name).filter(|named| named.does.kind().is_some());
        let named = named.ok_or_else(|| format!("there's no keycode {name} of your own"))?;
        self.put(Place::Keycode(to.clone()), Some(self.writer.named(&named)))?;
        let with_new = |text: &str| replace_names(text, &|one| (one == name).then(|| to.clone()));
        for at in uses {
            let now = match &at {
                Place::Keycode(other) => setup.keycodes.get_mut(other).map(|other| {
                    other.keycodes_mut().for_each(|keycode| *keycode = Keycode(with_new(&keycode.0)));
                    self.writer.named(other)
                }),
                _ => self.value(&at)?.and_then(|keycode| Some(json!(with_new(keycode.as_str()?)))),
            };
            self.put(at, now)?;
        }
        self.put(Place::Keycode(name.into()), None)
    }

    /// A key that has it gets back what the template has there, or what the layer below has. So does its led, if that's
    /// the one that came along with the keycode.
    fn remove_keycode(&mut self, template: &Setup, name: &str) -> Result<()> {
        let (setup, look) = (self.setup(), self.writer.look);
        let named = setup.keycodes.get(name).ok_or_else(|| format!("there's no keycode {name}"))?;
        let uses = setup.uses(name);
        if let Some(why) = why_kept(&uses) {
            return Err(why);
        }
        let theirs = |at: &Place| value_at(&self.writer, template, at).unwrap_or_default();
        let mut puts = Vec::new();
        for at in uses {
            let now = theirs(&at).filter(|now| !Keycode(now.as_str().unwrap_or_default().into()).has(name));
            if let (Place::Part(layer, part, PartField::Key), Some(led)) = (&at, &named.led) {
                let is_its = setup.layer(layer).and_then(|layer| layer.get(*part, PartField::Led));
                let is_its = is_its.is_some_and(|now| matches!(now, PartValue::Led(now) if same_led(look, &now, led)));
                let at = Place::Part(layer.clone(), *part, PartField::Led);
                puts.extend(is_its.then(|| (at.clone(), now.as_ref().and_then(|_| theirs(&at)))));
            }
            puts.push((at, now));
        }
        puts.push((Place::Keycode(name.into()), None));
        puts.into_iter().try_for_each(|(at, now)| self.put(at, now))
    }

    /// Everything on a layer but its label: a copy goes by its own name.
    fn copy(&self, name: &str) -> Result<Value> {
        let setup = self.setup();
        let mut layer = setup.layer(name).ok_or_else(|| format!("there's no layer {name}"))?.clone();
        layer.settings.label = None;
        Ok(layer_json(&self.writer, &layer))
    }

    fn add_layer(&mut self, name: &str, layer: Value) -> Result<()> {
        let at = Place::Layer(name.trim().into());
        match self.value(&at)? {
            Some(_) => Err(format!("there's a layer {} already", name.trim())),
            None => self.put(at, Some(layer)),
        }
    }

    fn remove_layer(&mut self, name: &str) -> Result<()> {
        let at = Place::Layer(name.into());
        self.value(&at)?.ok_or_else(|| format!("there's no layer {name}"))?;
        self.take_back(&at);
        if let Some(was) = self.saved(&at)? {
            self.changes.push(Change { at, was: Some(was), now: None });
        }
        Ok(())
    }

    fn rename_layer(&mut self, name: &str, to: &str) -> Result<()> {
        let layer = self.value(&Place::Layer(name.into()))?.ok_or_else(|| format!("there's no layer {name}"))?;
        self.remove_layer(name)?;
        self.add_layer(to, layer)
    }

    /// With a layer goes everything that was changed on it.
    fn take_back(&mut self, at: &Place) {
        self.changes.retain(|change| match at {
            Place::Layer(name) => change.at.layer() != Some(name),
            _ => change.at != *at,
        });
    }

    fn keep(&mut self, at: &Place) -> Result<()> {
        let there = self.saved(at)?;
        self.changes.iter_mut().filter(|change| change.at == *at).for_each(|change| change.was = there.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{App, Board, Colour, Layer, Led, Match, Names, Os, PartValue, When};

    fn part(name: &str) -> PartId {
        PartId::from_name(name).unwrap()
    }

    fn setup() -> Setup {
        let mut nav = Layer::new("_NAV", When::Key);
        nav.set(part("L_R1_C1"), PartValue::Led(Led::Colour(Colour::Named("RED".into())))).unwrap();
        let app = App { matches: vec![Match::BundleId("com.example.draw".into())], shortcuts_url: None };
        let mut draw = Layer::new("Draw", When::App(app));
        draw.set(part("L_R1_C1"), PartValue::Led(Led::Off)).unwrap();
        Setup { layers: vec![Layer::new("_QWERTY", When::Always), nav, draw], ..Default::default() }
    }

    /// Does all of these one after another, and gives the changes there are then.
    fn after(template: &Setup, all: &[Value]) -> Result<Value> {
        let (setup, names, board) = (setup(), Names::default(), Board::default());
        let look = Lookup::new(&setup, &names, &board, Os::MacOs);
        let templates = Templates { ours: Some(template), newest: template };
        let all = all.iter().try_fold(Vec::new(), |changes, what| edit(&look, templates, changes, what))?;
        Ok(all.iter().map(Change::json).collect())
    }

    fn led(layer: &str) -> Value {
        json!({"layer": layer, "part": "L_R1_C1", "field": "led"})
    }

    fn with(at: Value, was: Value, now: Value) -> Value {
        let mut change = at;
        (change["was"], change["now"]) = (was, now);
        change
    }

    #[test]
    fn a_second_edit_keeps_what_was_there_first_and_one_that_changes_nothing_is_gone() {
        for layer in ["_NAV", "Draw"] {
            let was = if layer == "_NAV" { json!("RED") } else { json!("___o___") };
            let set = |now: Value| json!({"do": "set", "at": led(layer), "now": now});
            let two = after(&Setup::default(), &[set(json!("BLUE")), set(json!([12, 200]))]);
            assert_eq!(two, Ok(json!([with(led(layer), was.clone(), json!([12, 200]))])));
            assert_eq!(after(&Setup::default(), &[set(json!("BLUE")), set(was.clone())]), Ok(json!([])));
            let none = after(&Setup::default(), &[json!({"do": "set", "at": led(layer)})]);
            assert_eq!(none, Ok(json!([with(led(layer), was.clone(), Value::Null)])));
            let back = after(&Setup::default(), &[set(json!("BLUE")), json!({"do": "drop", "at": led(layer)})]);
            assert_eq!(back, Ok(json!([])));
        }
    }

    #[test]
    fn one_thing_in_a_value() {
        let at = json!({"layer": "_NAV", "field": "trackball"});
        let set = |path: Value, now: Value| json!({"do": "set", "at": at, "path": path, "now": now});
        let cpi = set(json!(["right", "cpi"]), json!(1600));
        let both = after(&Setup::default(), &[cpi.clone(), set(json!(["automouse", "on"]), json!(false))]);
        let now = json!({"right": {"cpi": 1600}, "automouse": {"on": false}});
        assert_eq!(both, Ok(json!([with(at.clone(), Value::Null, now)])));
        let none = after(&Setup::default(), &[cpi, set(json!(["right", "cpi"]), Value::Null)]);
        assert_eq!(none, Ok(json!([])));

        let at = json!({"layer": "_NAV", "part": "L_R1_C1", "field": "animation"});
        let set = |path: &str, now: Value| json!({"do": "set", "at": at, "path": [path], "now": now});
        let tuned = [set("preset", json!("SLOW")), set("period", json!(500))];
        let now = json!({"preset": "SLOW", "period": 500});
        assert_eq!(after(&Setup::default(), &tuned), Ok(json!([with(at.clone(), Value::Null, now)])));
        let gone = [tuned.as_slice(), &[set("preset", Value::Null)]].concat();
        assert_eq!(after(&Setup::default(), &gone), Ok(json!([])), "nothing's left to tune");
    }

    #[test]
    fn the_same_for_a_few_parts() {
        for layer in ["_NAV", "Draw"] {
            let each = |edit: Value| json!({"do": "each", "parts": ["L_R1_C1", "L_RING", "L_PADDLE_1"], "edit": edit});
            let set = each(json!({"do": "set", "at": led(layer), "now": "BLUE"}));
            let done = after(&Setup::default(), std::slice::from_ref(&set)).unwrap();
            let on = |part: &str| now(&done, &json!({"layer": layer, "part": part, "field": "led"}));
            assert_eq!((on("L_R1_C1"), on("L_RING")), (json!("BLUE"), json!("BLUE")));
            assert_eq!(done.as_array().unwrap().len(), 2, "a paddle has no led");
            let reset = each(json!({"do": "reset", "at": {"layer": layer, "part": "L_R1_C1"}}));
            let done = after(&Setup::default(), &[set, reset]).unwrap();
            assert_eq!(now(&done, &led(layer)), Value::Null);
            assert_eq!(done.as_array().unwrap().len(), 1);
        }
        let other = json!({"do": "each", "parts": ["L_R1_C1"], "edit": {"do": "remove", "at": {"layer": "Draw"}}});
        assert!(after(&Setup::default(), &[other]).is_err());
    }

    #[test]
    fn what_is_on_some_parts_goes_on_others() {
        let paste = |from: &str, to: &str, parts: Value| json!({"do": "paste", "from": from, "to": to, "parts": parts});
        let on = |layer: &str, part: &str, field: &str| json!({"layer": layer, "part": part, "field": field});
        for (from, to) in [("_NAV", "Draw"), ("Draw", "_NAV"), ("_NAV", "_NAV")] {
            // each one goes to the next, so one of them is read and written
            let moved = json!([["L_R1_C1", "L_R1_C2"], ["L_R1_C2", "L_R1_C3"]]);
            let done = after(&Setup::default(), &[key(from, "L_R1_C2", "KC_A"), paste(from, to, moved)]).unwrap();
            let colour = if from == "_NAV" { json!("RED") } else { json!("___o___") };
            assert_eq!(now(&done, &on(to, "L_R1_C2", "led")), colour);
            assert_eq!(now(&done, &on(to, "L_R1_C3", "key")), "KC_A");
        }
        // what's empty there is empty here too
        let done = after(&Setup::default(), &[paste("_NAV", "_NAV", json!([["L_R1_C2", "L_R1_C1"]]))]);
        assert_eq!(done, Ok(json!([with(led("_NAV"), json!("RED"), Value::Null)])));
        let unlike = after(&Setup::default(), &[paste("_NAV", "Draw", json!([["L_R1_C1", "L_RING"]]))]);
        assert!(unlike.is_err());
    }

    #[test]
    fn a_keycode_brings_its_led_along() {
        let named = json!({"kind": "text", "text": "hello", "led": "GOLD"});
        let add = json!({"do": "set", "at": {"keycode": "HELLO"}, "now": named});
        let on = |layer: &str, part: &str, field: &str| json!({"layer": layer, "part": part, "field": field});
        let set = |layer: &str, part: &str| json!({"do": "set", "at": on(layer, part, "key"), "now": "HELLO"});
        for (layer, was) in [("_NAV", "RED"), ("Draw", "___o___")] {
            let both = after(&Setup::default(), &[add.clone(), set(layer, "L_R1_C1")]).unwrap();
            assert_eq!(both[1], with(on(layer, "L_R1_C1", "key"), Value::Null, json!("HELLO")));
            assert_eq!(both[2], with(on(layer, "L_R1_C1", "led"), json!(was), json!("GOLD")));
            let paddle = after(&Setup::default(), &[add.clone(), set(layer, "L_PADDLE_1")]).unwrap();
            assert_eq!(paddle.as_array().unwrap().len(), 2, "it has no led");
        }
    }

    /// Each key has a copy of its keycode's led, so a new one goes to all that haven't got one of their own.
    #[test]
    fn a_keycodes_new_led_goes_to_its_keys() {
        let led = |now: Value| set_in("HELLO", json!(["led"]), now);
        let mut all = vec![add_keycode("HELLO", "text"), set_in("HELLO", json!(["text"]), json!("hello"))];
        for layer in ["_NAV", "Draw"] {
            all.extend(["L_R1_C2", "L_R1_C3", "L_PADDLE_1"].map(|part| key(layer, part, "HELLO")));
            all.push(key(layer, "L_R1_C4", "LSFT(HELLO)"));
            let at = json!({"layer": layer, "part": "L_R1_C3", "field": "led"});
            all.push(json!({"do": "set", "at": at, "now": "RED"}));
        }
        let leds = |more: &[Value]| {
            let done = after(&Setup::default(), &[all.as_slice(), more].concat()).unwrap();
            let all = done.as_array().unwrap().iter().filter(|change| change["field"] == "led");
            all.map(|change| format!("{} {} {}", change["layer"], change["part"], change["now"]).replace('"', ""))
                .collect::<Vec<_>>()
        };
        let own = ["_NAV L_R1_C3 RED", "Draw L_R1_C3 RED"];
        assert_eq!(leds(&[]), own);
        let gold = ["_NAV L_R1_C2 GOLD", "Draw L_R1_C2 GOLD"];
        assert_eq!(leds(&[led(json!("GOLD"))]), [own, gold].concat());
        assert_eq!(leds(&[led(json!("GOLD")), led(json!("BLUE"))])[2..], gold.map(|one| one.replace("GOLD", "BLUE")));
        assert_eq!(leds(&[led(json!("GOLD")), led(Value::Null)]), own);
    }

    #[test]
    fn a_new_keycode_gets_a_free_name() {
        let new = |typed: &str| json!({"do": "new", "typed": typed});
        let names = |all: &[Value]| -> Vec<String> {
            let done = after(&Setup::default(), all).unwrap();
            done.as_array().unwrap().iter().map(|change| change["keycode"].as_str().unwrap().into()).collect()
        };
        assert_eq!(names(&[json!({"do": "new"}), new("")]), ["KEYCODE", "KEYCODE_2"]);
        let typed = ["say hello!", "Say-Hello", "1st", "é", "_nav", "kc_a", "a name that is much too long for one"];
        let made = ["SAY_HELLO", "SAY_HELLO_2", "ST", "KEYCODE", "NAV", "KC_A_2", "A_NAME_THAT_IS_MUCH_TOO"];
        assert_eq!(names(&typed.map(new)), made);
    }

    fn keycode(name: &str) -> Value {
        json!({"keycode": name})
    }

    fn add_keycode(name: &str, kind: &str) -> Value {
        json!({"do": "add", "at": keycode(name), "kind": kind})
    }

    fn set_in(name: &str, path: Value, now: Value) -> Value {
        json!({"do": "set", "at": keycode(name), "path": path, "now": now})
    }

    fn key(layer: &str, part: &str, now: &str) -> Value {
        json!({"do": "set", "at": {"layer": layer, "part": part, "field": "key"}, "now": now})
    }

    /// What a change leads to, by its place.
    fn now(changes: &Value, at: &Value) -> Value {
        let is_there = |change: &&Value| at.as_object().unwrap().iter().all(|(name, value)| change[name] == *value);
        let found = changes.as_array().unwrap().iter().find(is_there);
        found.unwrap_or_else(|| panic!("nothing at {at} in {changes}"))["now"].clone()
    }

    #[test]
    fn a_keycode_and_its_name_go_together_everywhere() {
        let template = Setup::default();
        let on = |layer: &str, field: &str| json!({"layer": layer, "part": "L_RING", "field": field});
        let mut all = vec![
            add_keycode(" say-hello ", "text"),
            set_in("say_hello", json!(["text"]), json!("say_hello")),
            add_keycode("TWICE", "macro"),
            set_in(
                "TWICE",
                json!(["steps"]),
                json!([{"tap": "say_hello"}, {"text": "say_hello"}, {"down": "KC_LSFT"}]),
            ),
            add_keycode("EITHER", "tapHold"),
            set_in("EITHER", json!(["hold"]), json!("say_hello")),
        ];
        for layer in ["_NAV", "Draw"] {
            all.push(key(layer, "L_R1_C2", "say_hello"));
            all.push(json!({"do": "set", "at": on(layer, "cw"), "now": "LSFT(say_hello)"}));
        }
        all.push(json!({"do": "rename", "at": keycode("say_hello"), "to": "HI"}));
        let done = after(&template, &all).unwrap();
        assert_eq!(now(&done, &keycode("HI")), json!({"kind": "text", "text": "say_hello"}), "what it types stays");
        let steps = json!([{"tap": "HI"}, {"text": "say_hello"}, {"down": "KC_LSFT"}]);
        assert_eq!(now(&done, &keycode("TWICE"))["steps"], steps);
        assert_eq!(now(&done, &keycode("EITHER")), json!({"kind": "tapHold", "hold": "HI"}));
        for layer in ["_NAV", "Draw"] {
            assert_eq!(now(&done, &json!({"layer": layer, "field": "key"})), "HI");
            assert_eq!(now(&done, &on(layer, "cw")), "LSFT(HI)");
        }
        assert!(!done.to_string().contains(r#""keycode":"say_hello""#), "it was never saved, so nothing's left of it");

        // it stays as long as another needs it
        let remove = json!({"do": "remove", "at": keycode("HI")});
        let why = after(&template, &[all.as_slice(), std::slice::from_ref(&remove)].concat()).unwrap_err();
        assert_eq!(why, "it's part of EITHER and TWICE, so that has to do something else first");
        let without = ["EITHER", "TWICE"].map(|name| json!({"do": "remove", "at": keycode(name)}));
        let none = after(&template, &[all.as_slice(), &without, &[remove]].concat());
        assert_eq!(none, Ok(json!([])), "and then the keys are as they were");
    }

    #[test]
    fn a_removed_keycodes_keys_are_the_templates_again() {
        let coloured = |colour: &str| PartValue::Led(Led::Colour(Colour::Named(colour.into())));
        let mut nav = Layer::new("_NAV", When::Key);
        nav.set(part("L_R1_C2"), PartValue::Key(Keycode("KC_UP".into()))).unwrap();
        nav.set(part("L_R1_C2"), coloured("GOLD")).unwrap();
        nav.set(part("L_R1_C3"), PartValue::Key(Keycode("HELLO".into()))).unwrap();
        let template = Setup { layers: vec![nav], ..Default::default() };
        let mut all = vec![
            add_keycode("HELLO", "text"),
            set_in("HELLO", json!(["text"]), json!("hello")),
            set_in("HELLO", json!(["led"]), json!("BLUE")),
        ];
        for layer in ["_NAV", "Draw"] {
            all.extend(["L_R1_C2", "L_R1_C3", "L_R1_C4"].map(|part| key(layer, part, "HELLO")));
            // a led that isn't the keycode's is the user's own
            let at = json!({"layer": layer, "part": "L_R1_C4", "field": "led"});
            all.push(json!({"do": "set", "at": at, "now": "RED"}));
        }
        all.push(json!({"do": "remove", "at": keycode("HELLO")}));
        let done = after(&template, &all).unwrap();
        let at = |layer: &str, part: &str, field: &str| json!({"layer": layer, "part": part, "field": field});
        let expected = json!([
            with(at("_NAV", "L_R1_C2", "key"), Value::Null, json!("KC_UP")),
            with(at("_NAV", "L_R1_C2", "led"), Value::Null, json!("GOLD")),
            with(at("_NAV", "L_R1_C4", "led"), Value::Null, json!("RED")),
            with(at("Draw", "L_R1_C4", "led"), Value::Null, json!("RED")),
        ]);
        assert_eq!(done, expected);
    }

    #[test]
    fn a_keycode_becomes_another_kind() {
        let template = Setup::default();
        let does = |all: &[Value], name: &str| Ok::<_, String>(now(&after(&template, all)?, &keycode(name)));
        let mut all = vec![add_keycode("UNDO", "combo")];
        assert_eq!(does(&all, "UNDO"), Ok(json!({"kind": "combo", "mods": ["cmd"], "key": "KC_NO"})));
        all.push(set_in("UNDO", json!(["key"]), json!("KC_Z")));
        all.push(set_in("UNDO", json!(["detail"]), json!("Undo")));
        all.push(set_in("UNDO", json!(["kind"]), json!("modTap")));
        assert_eq!(does(&all, "UNDO"), Ok(json!({"kind": "modTap", "mods": ["cmd"], "tap": "KC_Z", "detail": "Undo"})));
        // there's no room for this one in a mod-tap
        all.push(set_in("UNDO", json!(["tap"]), json!("LGUI(KC_Z)")));
        let both = json!({"kind": "tapHold", "tap": "LGUI(KC_Z)", "hold": "LGUI(KC_NO)", "detail": "Undo"});
        assert_eq!(does(&all, "UNDO"), Ok(both));
        all.push(set_in("UNDO", json!(["kind"]), json!("macro")));
        all.push(set_in("UNDO", json!(["steps"]), json!([{"tap": "KC_A"}, {"wait": 20}, {"text": "b"}])));
        all.push(set_in("UNDO", json!(["steps", "1", "wait"]), json!(500)));
        assert_eq!(does(&all, "UNDO").unwrap()["steps"], json!([{"tap": "KC_A"}, {"wait": 500}, {"text": "b"}]));
        all.push(set_in("UNDO", json!(["steps", "0"]), json!({"down": "KC_LGUI"})));
        all.push(set_in("UNDO", json!(["steps", "2"]), Value::Null));
        assert_eq!(does(&all, "UNDO").unwrap()["steps"], json!([{"down": "KC_LGUI"}, {"wait": 500}]));

        let wrong = |what: Value| after(&template, &[all.as_slice(), &[what]].concat()).unwrap_err();
        assert_eq!(wrong(set_in("UNDO", json!(["kind"]), json!("song"))), r#""song" isn't a kind of keycode"#);
        assert_eq!(
            wrong(set_in("UNDO", json!(["steps", "0"]), json!({"sing": 1}))),
            "steps: this version doesn't know sing"
        );
        assert_eq!(wrong(add_keycode("UNDO", "text")), "there's a keycode by that name already");
        assert_eq!(wrong(add_keycode("KC_A", "text")), "that's the name of one of QMK's");
        assert_eq!(wrong(add_keycode("LGUI", "text")), "that's the name of one of QMK's");
        assert_eq!(wrong(add_keycode("_NAV", "text")), "that's the name of a layer");
        assert_eq!(
            wrong(add_keycode("1ST", "text")),
            "a keycode's name is a letter, then letters, digits or _, up to 24"
        );
        assert_eq!(
            wrong(json!({"do": "rename", "at": keycode("KC_A"), "to": "AY"})),
            "there's no keycode KC_A of your own"
        );
    }

    #[test]
    fn a_word_and_a_led_for_a_keycode_that_isnt_the_setups() {
        let template = Setup::default();
        let led = set_in("KC_ESC", json!(["led"]), json!("RED"));
        let done = after(&template, std::slice::from_ref(&led)).unwrap();
        assert_eq!(now(&done, &keycode("KC_ESC")), json!({"kind": "qmk", "led": "RED"}));
        let both = after(&template, &[led.clone(), key("Draw", "L_R1_C2", "KC_ESC")]).unwrap();
        assert_eq!(now(&both, &json!({"layer": "Draw", "field": "led"})), "RED");
        let none = after(&template, &[led, set_in("KC_ESC", json!(["led"]), Value::Null)]);
        assert_eq!(none, Ok(json!([])), "there's nothing left to say about it");
        let wrong = after(&template, &[set_in("KC_ESC", json!(["kind"]), json!("text"))]);
        assert_eq!(wrong, Err("KC_ESC is what it is".into()));
    }

    #[test]
    fn reset_puts_back_what_the_template_has() {
        let mut template = Layer::new("_NAV", When::Key);
        template.set(part("L_R1_C1"), PartValue::Led(Led::Colour(Colour::Named("GOLD".into())))).unwrap();
        let template = Setup { layers: vec![template], ..Default::default() };
        let reset = |layer: &str| json!({"do": "reset", "at": {"layer": layer, "part": "L_R1_C1"}});
        let nav = after(&template, &[reset("_NAV")]);
        assert_eq!(nav, Ok(json!([with(led("_NAV"), json!("RED"), json!("GOLD"))])));
        let draw = after(&template, &[reset("Draw")]);
        assert_eq!(draw, Ok(json!([with(led("Draw"), json!("___o___"), Value::Null)])));
        let label = json!({"do": "set", "at": {"layer": "Draw", "field": "label"}, "now": "Art"});
        assert_eq!(after(&template, &[label, json!({"do": "reset", "at": {"layer": "Draw"}})]), Ok(json!([])));
        let ball = |path: Value, now: Value| json!({"do": "set", "at": {"layer": "_NAV", "field": "trackball"}, "path": path, "now": now});
        let both = [ball(json!(["left", "cpi"]), json!(400)), ball(json!(["right", "cpi"]), json!(800))];
        let left = json!({"do": "reset", "at": {"layer": "_NAV", "field": "trackball"}, "path": ["left"]});
        let after = after(&template, &[both.as_slice(), &[left]].concat()).unwrap();
        assert_eq!(after[0]["now"], json!({"right": {"cpi": 800}}));
    }

    #[test]
    fn the_keyboards_own_settings() {
        let at = |field: &str| json!({"keyboard": field});
        let set = |field: &str, now: Value| json!({"do": "set", "at": at(field), "now": now});
        let nothing = Setup::default();
        let all = [
            set("term", json!(180)),
            set("holdMode", json!("permissive")),
            json!({"do": "set", "at": at("haptic"), "path": ["ring"], "now": "OFF"}),
            json!({"do": "set", "at": at("haptic"), "path": ["when"], "now": "release"}),
            set("wled", json!("192.0.2.7")),
        ];
        let expected = json!([
            with(at("term"), Value::Null, json!(180)),
            with(at("holdMode"), Value::Null, json!("permissive")),
            with(at("haptic"), Value::Null, json!({"ring": "OFF", "when": "release"})),
            with(at("wled"), Value::Null, json!("192.0.2.7")),
        ]);
        assert_eq!(after(&nothing, &all), Ok(expected));
        // each goes back to what's built in, by itself or in part
        let back = [all.as_slice(), &[json!({"do": "reset", "at": at("term")})]].concat();
        assert_eq!(after(&nothing, &back).unwrap().as_array().unwrap().len(), 3);
        let ring = json!({"do": "reset", "at": at("haptic"), "path": ["ring"]});
        let when = now(&after(&nothing, &[all.as_slice(), &[ring]].concat()).unwrap(), &at("haptic"));
        assert_eq!(when, json!({"when": "release"}));
        // or all at once, but WLED is still where it is
        let all_back = json!({"do": "reset", "at": {"keyboard": true}});
        let left = after(&nothing, &[all.as_slice(), &[all_back]].concat());
        assert_eq!(left, Ok(json!([with(at("wled"), Value::Null, json!("192.0.2.7"))])));

        let wrong = |what: Value| after(&nothing, &[what]).unwrap_err();
        assert_eq!(wrong(set("term", json!(20))), "20 isn't 50 to 1000");
        assert_eq!(wrong(set("rightCpi", json!(450))), "450 isn't in steps of 100");
        assert_eq!(wrong(set("volume", json!(1))), "the keyboard has no setting volume");
        assert!(wrong(set("wled", json!("my strip"))).starts_with("WLED's address is one like"));
    }

    #[test]
    fn an_upgrade_adds_to_the_changes() {
        let version = |number: &str| json!({"id": "test", "version": number});
        let (setup, names, board) = (setup(), Names::default(), Board::default());
        let coloured = |colour: &str, number: &str| {
            let mut nav = Layer::new("_NAV", When::Key);
            for at in ["L_R1_C1", "L_R1_C2", "L_R1_C3"] {
                nav.set(part(at), PartValue::Led(Led::Colour(Colour::Named(colour.into())))).unwrap();
            }
            let template = model::Template { id: "test".into(), version: number.into() };
            Setup { template: Some(template), layers: vec![nav], ..Default::default() }
        };
        let (was, is) = (coloured("CYAN", "1.0.0"), coloured("GOLD", "1.1.0"));
        let ours = Setup {
            template: was.template.clone(),
            layers: vec![was.layers[0].clone(), setup.layers[2].clone()],
            ..Default::default()
        };
        let look = Lookup::new(&ours, &names, &board, Os::MacOs);
        let templates = Templates { ours: Some(&was), newest: &is };
        let run = |changes: Vec<Change>, what: Value| edit(&look, templates, changes, &what).unwrap();
        let led = |part: &str| json!({"layer": "_NAV", "part": part, "field": "led"});
        let mine = run(vec![], json!({"do": "set", "at": led("L_R1_C1"), "now": "RED"}));
        let mine = run(mine, json!({"do": "set", "at": led("L_R1_C2"), "now": "BLUE"}));
        let done = run(mine, json!({"do": "upgrade", "take": [led("L_R1_C2")]}));
        let expected = json!([
            with(led("L_R1_C1"), json!("CYAN"), json!("RED")),
            with(led("L_R1_C2"), json!("CYAN"), json!("GOLD")),
            with(led("L_R1_C3"), json!("CYAN"), json!("GOLD")),
            with(json!({"template": true}), version("1.0.0"), version("1.1.0")),
        ]);
        assert_eq!(done.iter().map(Change::json).collect::<Value>(), expected);
        let (after, refused) = settle(&look, &done);
        assert_eq!((after.template, refused), (is.template.clone(), vec![]));
    }

    #[test]
    fn app_layers_come_and_go() {
        let when = json!({"match": [{"bundleId": "com.example.mail"}]});
        let add = json!({"do": "add", "at": {"layer": " Mail "}, "when": when});
        let set = json!({"do": "set", "at": led("Mail"), "now": "RED"});
        let mail = json!({"layer": "Mail", "was": null, "now": {"when": when}});
        let added = after(&Setup::default(), &[add.clone(), set.clone()]);
        assert_eq!(added, Ok(json!([mail, with(led("Mail"), Value::Null, json!("RED"))])));
        let remove = |name: &str| json!({"do": "remove", "at": {"layer": name}});
        assert_eq!(after(&Setup::default(), &[add.clone(), set.clone(), remove("Mail")]), Ok(json!([])));

        let draw = json!({
            "when": {"match": [{"bundleId": "com.example.draw"}]}, "settings": {},
            "parts": {"L_R1_C1": {"led": "___o___"}},
        });
        let blue = json!({"do": "set", "at": led("Draw"), "now": "BLUE"});
        let gone = json!({"layer": "Draw", "was": draw, "now": null});
        assert_eq!(after(&Setup::default(), &[blue.clone(), remove("Draw")]), Ok(json!([gone])));
        let mut painted = draw.clone();
        painted["parts"]["L_R1_C1"]["led"] = json!("BLUE");
        let rename = json!({"do": "rename", "at": {"layer": "Draw"}, "to": "Paint"});
        let both = json!([gone, {"layer": "Paint", "was": null, "now": painted}]);
        assert_eq!(after(&Setup::default(), &[blue, rename]), Ok(both));

        // one that starts as another one is, whichever kind that is, with what isn't saved yet
        for (like, was) in [("_NAV", "RED"), ("Draw", "___o___")] {
            let label = json!({"do": "set", "at": {"layer": like, "field": "label"}, "now": "Old"});
            let colour = json!({"do": "set", "at": {"layer": like, "field": "colour"}, "now": "GOLD"});
            let copy = json!({"do": "add", "at": {"layer": "Mail"}, "when": when, "like": like});
            let now = json!({"when": when, "settings": {"colour": "GOLD"}, "parts": {"L_R1_C1": {"led": was}}});
            let all = after(&Setup::default(), &[label, colour, copy]).unwrap();
            assert_eq!(all[2], json!({"layer": "Mail", "was": null, "now": now}));
        }

        let wrong = |what: Value| after(&Setup::default(), &[what]).unwrap_err();
        let copy = json!({"do": "add", "at": {"layer": "Mail"}, "when": when, "like": "None"});
        assert_eq!(wrong(copy), "there's no layer None");
        let add = |name: &str| json!({"do": "add", "at": {"layer": name}, "when": when});
        assert_eq!(wrong(add("Draw")), "there's a layer Draw already");
        assert_eq!(wrong(add(" ")), "an app layer needs a name");
        assert_eq!(wrong(remove("_NAV")), "_NAV is one of the keyboard's own layers");
        assert_eq!(
            wrong(json!({"do": "rename", "at": {"layer": "Draw"}, "to": "_NAV"})),
            "_NAV is one of the keyboard's own layers"
        );
        assert_eq!(wrong(remove("Mail")), "there's no layer Mail");
    }

    #[test]
    fn a_change_that_another_computer_made_too() {
        let template = Setup::default();
        let (setup, names, board) = (setup(), Names::default(), Board::default());
        let look = Lookup::new(&setup, &names, &board, Os::MacOs);
        let mine = Change::read(&with(led("_NAV"), json!("GREEN"), json!("BLUE"))).unwrap();
        assert_eq!(settle(&look, std::slice::from_ref(&mine)).1.len(), 1, "it was green when the edit began");
        let templates = Templates { ours: None, newest: &template };
        let kept = edit(&look, templates, vec![mine], &json!({"do": "keep", "at": led("_NAV")})).unwrap();
        assert_eq!(kept[0].was, Some(json!("RED")));
        assert!(settle(&look, &kept).1.is_empty());
    }

    /// Whatever was saved, and whatever the list was before or after that: it comes to the same setup.
    #[test]
    fn after_a_save_the_changes_still_lead_to_the_same_setup() {
        let when = json!({"match": [{"bundleId": "com.example.mail"}]});
        let set = |at: Value, now: Value| json!({"do": "set", "at": at, "now": now});
        let part = |layer: &str, part: &str, field: &str| json!({"layer": layer, "part": part, "field": field});
        let steps = [
            set(led("_NAV"), json!("BLUE")),
            json!({"do": "add", "at": {"layer": "Mail"}, "when": when}),
            set(part("Mail", "L_R1_C2", "key"), json!("KC_A")),
            set(led("_NAV"), json!("GOLD")),
            set(part("Mail", "L_R1_C2", "led"), json!("CYAN")),
            set(json!({"layer": "Mail", "field": "label"}), json!("Post")),
            json!({"do": "rename", "at": {"layer": "Mail"}, "to": "Letters"}),
            set(part("Letters", "L_R1_C2", "led"), json!("RED")),
            json!({"do": "remove", "at": {"layer": "Draw"}}),
            set(json!({"keycode": "HELLO"}), json!({"kind": "text", "text": "hello"})),
            set(part("Letters", "L_R1_C3", "key"), json!("HELLO")),
            json!({"do": "rename", "at": {"keycode": "HELLO"}, "to": "HI"}),
            set(part("_NAV", "L_R1_C4", "key"), json!("HI")),
            json!({"do": "remove", "at": {"keycode": "HI"}}),
            set(led("_NAV"), Value::Null),
            json!({"do": "remove", "at": {"layer": "Letters"}}),
        ];
        let (first, names, board, template) = (setup(), Names::default(), Board::default(), Setup::default());
        fn look<'a>(setup: &'a Setup, names: &'a Names, board: &'a Board) -> Lookup<'a> {
            Lookup::new(setup, names, board, Os::MacOs)
        }
        let first = look(&first, &names, &board);
        let mut lists = vec![Vec::new()];
        for step in &steps {
            let templates = Templates { ours: Some(&template), newest: &template };
            lists.push(edit(&first, templates, lists.last().unwrap().clone(), step).unwrap());
        }
        for (saved_at, saved) in lists.iter().enumerate() {
            let (on_it, _) = settle(&first, saved);
            let on_it = look(&on_it, &names, &board);
            for (at, changes) in lists.iter().enumerate() {
                let rebased = rebase(&on_it, changes, saved);
                let (is, refused) = settle(&on_it, &rebased);
                assert_eq!(refused, [], "{at} after {saved_at} was saved");
                let mut wanted = settle(&first, changes).0;
                let by_name = |layer: &Layer| layer.name.clone();
                let mut is = is;
                is.layers.sort_by_key(by_name);
                wanted.layers.sort_by_key(by_name);
                assert_eq!(is, wanted, "{at} after {saved_at} was saved");
                assert!(at != saved_at || rebased.is_empty());
            }
        }
        // only what's new is left
        let left: Vec<_> = rebase(&look(&settle(&first, &lists[3]).0, &names, &board), &lists[5], &lists[3]);
        let left: Vec<_> = left.iter().map(Change::json).collect();
        let led = with(part("Mail", "L_R1_C2", "led"), Value::Null, json!("CYAN"));
        assert_eq!(left, [with(self::led("_NAV"), json!("BLUE"), json!("GOLD")), led]);
    }

    #[test]
    fn a_save_doesnt_settle_what_another_computer_changed() {
        let theirs = |changes: &[Value]| -> Vec<Change> { changes.iter().map(|c| Change::read(c).unwrap()).collect() };
        let label = with(json!({"layer": "Draw", "field": "label"}), Value::Null, json!("Art"));
        // it was green when the edit began
        let mine = with(led("_NAV"), json!("GREEN"), json!("BLUE"));
        let (names, board, before) = (Names::default(), Board::default(), setup());
        let saved = theirs(std::slice::from_ref(&label));
        let on_it = settle(&Lookup::new(&before, &names, &board, Os::MacOs), &saved).0;
        let on_it = Lookup::new(&on_it, &names, &board, Os::MacOs);
        assert_eq!(rebase(&on_it, &theirs(&[label, mine.clone()]), &saved), theirs(&[mine]));
    }

    #[test]
    fn a_value_that_cant_be_says_why() {
        let wrong = |what: Value| after(&Setup::default(), &[what]).unwrap_err();
        let why = wrong(json!({"do": "set", "at": led("_NAV"), "now": 7}));
        assert_eq!(why, "7 isn't a colour's name or a hue and saturation, 0-255 each");
        let at = json!({"layer": "_NAV", "part": "L_R1_C1", "field": "turn"});
        assert_eq!(wrong(json!({"do": "set", "at": at, "now": "meter"})), "L_R1_C1 has no turn");
        assert_eq!(wrong(json!({"do": "fly", "at": led("_NAV")})), "there's no way to fly a change");
        assert_eq!(wrong(json!({"do": "add", "when": {}})), "it has no at");
        assert_eq!(wrong(json!({"do": "remove", "at": led("_NAV")})), ONLY_THESE);
    }
}
