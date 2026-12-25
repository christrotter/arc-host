//! What the user does to a list of unsaved changes. The app sends that and gets the new list, so it never has to know what
//! was there before, what a value is made of, or what Reset puts back.

use std::collections::BTreeSet;

use model::{LayerField, Lookup, PartField, PartId, PartValue, Place, Setup};
use serde_json::{Map, Value, json};

use super::changes::{Change, Refused, Result, part_json, put, read_place, settle, settle_in, value_at};
use super::values::{self, File, Object, Writer};
use crate::gaps::gap;

/// The changes to a keyboard's setup that aren't saved yet.
struct Edits<'a> {
    writer: Writer<'a>,
    changes: Vec<Change>,
}

/// Does one of these to the changes, or says why it can't be done:
///
/// | `do` | |
/// |---|---|
/// | `set` | what's `at` a place becomes `now`, or only what's under `path` in it. Without `now` it's left to the layer below. A keycode that has a led for its keys brings it along |
/// | `reset` | what's `at` a place, and under `path` in it, becomes what the template has. Without a `field` that's everything on a `part`, and without that everything of the `layer`'s own. The template has nothing for an app layer |
/// | `add` | an app layer with a `name`, on `when` |
/// | `rename`, `remove` | the app layer with this `name`, `to` another |
/// | `drop` | takes back the change `at` a place |
/// | `keep` | the change `at` a place counts, whatever another computer has put there meanwhile |
pub fn edit(look: &Lookup, template: &Setup, changes: Vec<Change>, what: &Value) -> Result<Vec<Change>> {
    let mut edits = Edits { writer: Writer { look, file: File::Api }, changes };
    let mut fields = Object::new(what)?;
    let path = fields.take("path").and_then(Value::as_array).into_iter().flatten();
    let path = path.map(values::text).collect::<Result<Vec<_>>>()?;
    let mut need = |name: &str| fields.take(name).ok_or_else(|| format!("it has no {name}"));
    let done = values::text(need("do")?)?;
    match done.as_str() {
        "add" => edits.add(&values::text(need("name")?)?, json!({"when": need("when")?}))?,
        "rename" => edits.rename(&values::text(need("name")?)?, &values::text(need("to")?)?)?,
        "remove" => edits.remove(&values::text(need("name")?)?)?,
        "reset" => {
            let at = need("at")?;
            let all = match (at["layer"].as_str(), at["part"].as_str(), &at["field"]) {
                (Some(layer), Some(part), Value::Null) => {
                    let part = PartId::from_name(part).ok_or_else(|| format!("there's no {part}"))?;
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

/// A value with something else under a path in it. An object that has nothing left is nothing.
fn within(value: Option<Value>, path: &[String], now: Option<Value>) -> Option<Value> {
    let Some((first, rest)) = path.split_first() else { return now.filter(|now| !now.is_null()) };
    let mut fields = match value {
        Some(Value::Object(fields)) => fields,
        _ => Map::new(),
    };
    let inner = within(fields.remove(first), rest, now);
    fields.extend(inner.map(|inner| (first.clone(), inner)));
    (!fields.is_empty()).then(|| fields.into())
}

impl Edits<'_> {
    /// What's at a place with the changes in.
    fn value(&self, at: &Place) -> Result<Option<Value>> {
        value_at(&self.writer, &settle(self.writer.look, &self.changes).0, at)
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
        let mut now = within(self.value(&at)?, path, now);
        // without a preset there's nothing to tune
        let is_animation =
            matches!(at, Place::Setting(_, LayerField::Animation) | Place::Part(_, _, PartField::Animation));
        now = now.filter(|now| !is_animation || now.get("preset").is_some());
        let led = self.led_for(&at, now.as_ref());
        self.put(at, now)?;
        led.map_or(Ok(()), |(at, led)| self.put(at, Some(led)))
    }

    /// A keycode of the setup's can have a led for the keys that are given it.
    fn led_for(&self, at: &Place, now: Option<&Value>) -> Option<(Place, Value)> {
        let Place::Part(layer, part, PartField::Key) = at else { return None };
        let look = self.writer.look;
        let setup = settle(look, &self.changes).0;
        let led = setup.keycodes.get(now?.as_str()?.trim())?.led.clone();
        let led = PartValue::Led(led.filter(|_| part.has_led())?);
        let can_go = gap(look, &setup.layer(layer)?.when, *part, &led).is_none();
        can_go.then(|| (Place::Part(layer.clone(), *part, PartField::Led), part_json(look, *part, &led)))
    }

    fn reset(&mut self, template: &Setup, at: Place, path: &[String]) -> Result<()> {
        // it has no app layers
        let theirs = value_at(&self.writer, template, &at).unwrap_or_default();
        let theirs = path.iter().try_fold(theirs, |value, name| Some(value?.get(name).cloned())).flatten();
        self.set(at, path, theirs)
    }

    fn add(&mut self, name: &str, layer: Value) -> Result<()> {
        let at = Place::Layer(name.trim().into());
        match self.value(&at)? {
            Some(_) => Err(format!("there's a layer {} already", name.trim())),
            None => self.put(at, Some(layer)),
        }
    }

    fn remove(&mut self, name: &str) -> Result<()> {
        let at = Place::Layer(name.into());
        self.value(&at)?.ok_or_else(|| format!("there's no layer {name}"))?;
        self.take_back(&at);
        if let Some(was) = self.saved(&at)? {
            self.changes.push(Change { at, was: Some(was), now: None });
        }
        Ok(())
    }

    fn rename(&mut self, name: &str, to: &str) -> Result<()> {
        let layer = self.value(&Place::Layer(name.into()))?.ok_or_else(|| format!("there's no layer {name}"))?;
        self.remove(name)?;
        self.add(to, layer)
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
        let all = all.iter().try_fold(Vec::new(), |changes, what| edit(&look, template, changes, what))?;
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
    fn app_layers_come_and_go() {
        let when = json!({"match": [{"bundleId": "com.example.mail"}]});
        let add = json!({"do": "add", "name": " Mail ", "when": when});
        let set = json!({"do": "set", "at": led("Mail"), "now": "RED"});
        let mail = json!({"layer": "Mail", "was": null, "now": {"when": when}});
        let added = after(&Setup::default(), &[add.clone(), set.clone()]);
        assert_eq!(added, Ok(json!([mail, with(led("Mail"), Value::Null, json!("RED"))])));
        let remove = |name: &str| json!({"do": "remove", "name": name});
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
        let rename = json!({"do": "rename", "name": "Draw", "to": "Paint"});
        let both = json!([gone, {"layer": "Paint", "was": null, "now": painted}]);
        assert_eq!(after(&Setup::default(), &[blue, rename]), Ok(both));

        let wrong = |what: Value| after(&Setup::default(), &[what]).unwrap_err();
        assert_eq!(wrong(json!({"do": "add", "name": "Draw", "when": when})), "there's a layer Draw already");
        assert_eq!(wrong(json!({"do": "add", "name": " ", "when": when})), "an app layer needs a name");
        assert_eq!(wrong(remove("_NAV")), "_NAV is one of the keyboard's own layers");
        assert_eq!(
            wrong(json!({"do": "rename", "name": "Draw", "to": "_NAV"})),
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
        let kept = edit(&look, &template, vec![mine], &json!({"do": "keep", "at": led("_NAV")})).unwrap();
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
            json!({"do": "add", "name": "Mail", "when": when}),
            set(part("Mail", "L_R1_C2", "key"), json!("KC_A")),
            set(led("_NAV"), json!("GOLD")),
            set(part("Mail", "L_R1_C2", "led"), json!("CYAN")),
            set(json!({"layer": "Mail", "field": "label"}), json!("Post")),
            json!({"do": "rename", "name": "Mail", "to": "Letters"}),
            set(part("Letters", "L_R1_C2", "led"), json!("RED")),
            json!({"do": "remove", "name": "Draw"}),
            set(json!({"keycode": "HELLO"}), json!({"kind": "text", "text": "hello"})),
            set(led("_NAV"), Value::Null),
            json!({"do": "remove", "name": "Letters"}),
        ];
        let (first, names, board, template) = (setup(), Names::default(), Board::default(), Setup::default());
        fn look<'a>(setup: &'a Setup, names: &'a Names, board: &'a Board) -> Lookup<'a> {
            Lookup::new(setup, names, board, Os::MacOs)
        }
        let first = look(&first, &names, &board);
        let mut lists = vec![Vec::new()];
        for step in &steps {
            lists.push(edit(&first, &template, lists.last().unwrap().clone(), step).unwrap());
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
        assert_eq!(wrong(json!({"do": "add", "when": {}})), "it has no name");
    }
}
