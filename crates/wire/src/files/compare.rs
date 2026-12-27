//! What's different between two setups, as changes: what turns the keyboard's into a backup's, and what a later version
//! of its template brings.

use std::collections::BTreeSet;

use model::{KeyboardField, LayerField, Lookup, PartId, Place, Setup};
use serde_json::Value;

use super::changes::{Change, value_at};
use super::values::{File, Writer};

/// Everything that can be different between two setups, apart from the template that each was made from, and what
/// stays with the board ([`KeyboardField::stays`]). A layer of the
/// keyboard's own that only one of them has comes with the firmware, so it isn't here.
fn places(ours: &Setup, theirs: &Setup) -> Vec<Place> {
    let mut all: Vec<_> =
        KeyboardField::ALL.iter().filter(|field| !field.stays()).map(|field| Place::Keyboard(*field)).collect();
    let keycodes: BTreeSet<_> = ours.keycodes.keys().chain(theirs.keycodes.keys()).collect();
    all.extend(keycodes.into_iter().map(|name| Place::Keycode(name.clone())));
    let animations: BTreeSet<_> = ours.animations.keys().chain(theirs.animations.keys()).collect();
    all.extend(animations.into_iter().map(|name| Place::Animation(name.clone())));
    let place = |setup: &Setup| setup.app_place.as_ref().map(|place| place.name.clone());
    if let Some(name) = place(ours).filter(|_| place(ours) == place(theirs)) {
        all.extend([LayerField::Label, LayerField::Colour].map(|field| Place::Setting(name.clone(), field)));
    }
    let others = theirs.layers.iter().filter(|layer| ours.layer(&layer.name).is_none());
    for layer in ours.layers.iter().chain(others) {
        let name = &layer.name;
        let both = [ours, theirs].map(|setup| setup.layer(name).map(|layer| layer.when.is_app()));
        match both {
            [Some(is_app), Some(other)] if is_app == other => {
                all.extend(is_app.then(|| Place::When(name.clone())));
                all.extend(LayerField::ALL.iter().map(|field| Place::Setting(name.clone(), *field)));
                let parts = PartId::all().flat_map(|part| part.fields().iter().map(move |field| (part, *field)));
                all.extend(parts.map(|(part, field)| Place::Part(name.clone(), part, field)));
            }
            [Some(true), None] | [None, Some(true)] => all.push(Place::Layer(name.clone())),
            _ => {}
        }
    }
    all
}

/// The changes that turn the keyboard's setup into this one. What couldn't be read in this one stays as it is.
pub fn changes_to(look: &Lookup, wanted: &Setup) -> Vec<Change> {
    let writer = Writer { look, file: File::Api };
    let change = |at: Place| {
        let was = value_at(&writer, look.setup, &at).ok()?;
        let now = value_at(&writer, wanted, &at).ok()?;
        (was != now && !wanted.is_unread(&at)).then_some(Change { at, was, now })
    };
    places(look.setup, wanted).into_iter().chain([Place::Template]).filter_map(change).collect()
}

/// What a later version of its template brings to a setup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Upgrade {
    /// what the setup has as the earlier version had it. The later one has it another way
    pub taken: Vec<Change>,
    /// what the user has changed too. One that goes in puts the later version's in place of the user's
    pub clashes: Vec<Change>,
    /// the keyboard's own layers that only one of the two versions has. They come with the firmware
    pub layers: Vec<String>,
}

/// `was` is the version that the look's setup was made from. Where that isn't known, everything that isn't as the later
/// one has it can be the user's.
pub fn upgrade(look: &Lookup, was: Option<&Setup>, is: &Setup) -> Upgrade {
    let writer = Writer { look, file: File::Api };
    let at = |setup: &Setup, at: &Place| -> Option<Value> { value_at(&writer, setup, at).ok().flatten() };
    let mut out = Upgrade::default();
    for place in places(look.setup, is) {
        let (ours, theirs) = (at(look.setup, &place), at(is, &place));
        let is_old = match was.map(|was| at(was, &place)) {
            Some(before) if before == theirs => continue,
            Some(before) => before == ours,
            // the user's own keycodes and app layers aren't in any template
            None if theirs.is_none() => continue,
            None => false,
        };
        if ours != theirs {
            let changes = if is_old { &mut out.taken } else { &mut out.clashes };
            changes.push(Change { at: place, was: ours, now: theirs });
        }
    }
    let own = |setup: &Setup| -> BTreeSet<String> {
        setup.layers.iter().filter(|layer| !layer.when.is_app()).map(|layer| layer.name.clone()).collect()
    };
    out.layers = own(look.setup).symmetric_difference(&own(is)).cloned().collect();
    out
}

#[cfg(test)]
mod tests {
    use model::{
        App, Board, Colour, KeyboardValue, Keycode, Layer, LayerValue, Led, Match, NamedKeycode, Names, Os, PartValue,
        Problem, Template, When,
    };
    use serde_json::json;

    use super::*;
    use crate::files::{apply, read_named_keycode};

    fn part(name: &str) -> PartId {
        PartId::from_name(name).unwrap()
    }

    fn key(layer: &mut Layer, at: &str, keycode: &str) {
        layer.set(part(at), PartValue::Key(Keycode(keycode.into()))).unwrap();
    }

    fn text(text: &str) -> NamedKeycode {
        read_named_keycode(&json!({"kind": "text", "text": text})).unwrap()
    }

    fn app_layer(name: &str) -> Layer {
        let matches = vec![Match::BundleId(format!("com.example.{name}"))];
        let mut layer = Layer::new(name, When::App(App { matches, shortcuts_url: None }));
        key(&mut layer, "L_R1_C1", "KC_A");
        layer
    }

    /// A template with these keys on a layer, by the part.
    fn template(version: &str, keys: &[(&str, &str)]) -> Setup {
        let mut nav = Layer::new("_NAV", When::Key);
        keys.iter().for_each(|(at, keycode)| key(&mut nav, at, keycode));
        Setup {
            template: Some(Template { id: "test".into(), version: version.into() }),
            layers: vec![Layer::new("_QWERTY", When::Always), nav],
            ..Default::default()
        }
    }

    fn with<T>(setup: &Setup, run: impl FnOnce(&Lookup) -> T) -> T {
        run(&Lookup::new(setup, &Names::default(), &Board::default(), Os::MacOs))
    }

    #[test]
    fn the_way_to_a_backup_and_back() {
        let mut ours = template("1.0.0", &[("L_R1_C1", "KC_A"), ("L_R1_C2", "KC_B")]);
        ours.layers.extend([app_layer("Draw"), app_layer("Mail")]);
        ours.keycodes.insert("HELLO".into(), text("hello"));
        ours.keyboard.set(KeyboardValue::Term(200));
        let mut theirs = template("1.1.0", &[("L_R1_C1", "KC_X"), ("L_R1_C3", "KC_C")]);
        let mut draw = app_layer("Draw");
        draw.settings.set(LayerValue::Label("Art".into()));
        draw.set(part("L_R1_C1"), PartValue::Led(Led::Colour(Colour::Named("RED".into())))).unwrap();
        theirs.layers.extend([draw, app_layer("Notes")]);
        theirs.keycodes.insert("BYE".into(), text("bye"));
        for (from, to) in [(&ours, &theirs), (&theirs, &ours)] {
            let changes = with(from, |look| changes_to(look, to));
            // the keyboard's setting, 2 keycodes, 3 keys, Draw's label and led, 2 app layers and the template
            assert_eq!(changes.len(), 11);
            let mut done = with(from, |look| apply(look, &changes)).unwrap();
            let mut wanted = to.clone();
            for setup in [&mut done, &mut wanted] {
                setup.layers.sort_by_key(|layer| layer.name.clone());
            }
            assert_eq!(done, wanted);
        }
        assert_eq!(with(&ours, |look| changes_to(look, &ours)), []);

        // what can't be read there isn't gone here
        let key = Place::Part("_NAV".into(), part("L_R1_C2"), model::PartField::Key);
        theirs.unread = vec![
            Problem::new(key.clone(), "what's that"),
            Problem::new(Place::Layer("Mail".into()), "it has no match"),
        ];
        let changes = with(&ours, |look| changes_to(look, &theirs));
        assert_eq!(changes.len(), 9);
        assert!(!changes.iter().any(|change| change.at == key));
    }

    #[test]
    fn an_upgrade_keeps_what_the_user_changed() {
        let (one, two, three, four, five) = ("L_R1_C1", "L_R1_C2", "L_R1_C3", "L_R1_C4", "L_R1_C5");
        let was = template("1.0.0", &[(one, "KC_A"), (two, "KC_B"), (three, "KC_C"), (four, "KC_D")]);
        let is = template("1.1.0", &[(one, "KC_1"), (two, "KC_2"), (three, "KC_3"), (four, "KC_D"), (five, "KC_5")]);
        // the second key is the user's, the third happens to be the new one already, and so is the fourth the user's
        let mut ours = template("1.0.0", &[(one, "KC_A"), (two, "KC_X"), (three, "KC_3"), (four, "KC_Y")]);
        ours.layers.push(app_layer("Draw"));
        ours.keycodes.insert("HELLO".into(), text("hello"));
        ours.keyboard.set(KeyboardValue::Term(200));
        let keys = |changes: &[Change]| -> Vec<_> {
            let key = |change: &Change| match &change.at {
                Place::Part(_, part, _) => (part.name().to_string(), change.was.clone(), change.now.clone()),
                other => panic!("{other}"),
            };
            changes.iter().map(key).collect()
        };
        let found = with(&ours, |look| upgrade(look, Some(&was), &is));
        let (a, x) = (Some(json!("KC_A")), Some(json!("KC_X")));
        assert_eq!(
            keys(&found.taken),
            [(one.into(), a, Some(json!("KC_1"))), (five.into(), None, Some(json!("KC_5")))]
        );
        assert_eq!(keys(&found.clashes), [(two.into(), x, Some(json!("KC_2")))]);
        assert_eq!(found.layers, [] as [String; 0]);

        // without the version that it was made from, all of it can be the user's
        let found = with(&ours, |look| upgrade(look, None, &is));
        let all = keys(&found.clashes).into_iter().map(|(part, ..)| part).collect::<Vec<_>>();
        assert_eq!((found.taken.len(), all), (0, vec![one.into(), two.into(), four.into(), five.into()]));

        let mut more = is.clone();
        more.layers.push(Layer::new("_GAME", When::Key));
        let found = with(&ours, |look| upgrade(look, Some(&was), &more));
        assert_eq!((found.taken.len(), found.layers), (2, vec!["_GAME".to_string()]));
    }
}
