//! A save: what changed since the edit began, put over what the keyboard has now.

use model::*;
use serde_json::{Value, json};
use wire::files::{Change, Refused, apply, setup_json};
use wire::layers_bin::Source;
use wire::memory::locks_out;

use crate::cases::cases;
use crate::made_up::{Files, board, names, setup};

fn change(value: Value) -> Change {
    let change = Change::read(&value).unwrap();
    assert_eq!(Change::read(&change.json()).unwrap(), change);
    change
}

/// The changes that make everything in a setup from one with only the keyboard's own layers, and nothing on them.
fn all_of_it(setup: &Value) -> Vec<Change> {
    let mut out = Vec::new();
    for kind in ["keycode", "animation"] {
        for (name, now) in setup[format!("{kind}s")].as_object().unwrap() {
            out.push(change(json!({kind: name, "now": now})));
        }
    }
    let settings = |layer: &Value| {
        let of = |(field, now)| change(json!({"layer": layer["name"], "field": field, "now": now}));
        layer["settings"].as_object().unwrap().iter().map(of).collect::<Vec<_>>()
    };
    for layer in setup["layers"].as_array().unwrap() {
        let name = &layer["name"];
        if layer["when"].is_object() {
            let mut now = layer.clone();
            now.as_object_mut().unwrap().remove("name");
            out.push(change(json!({"layer": name, "now": now})));
            continue;
        }
        out.extend(settings(layer));
        for (part, fields) in layer["parts"].as_object().unwrap() {
            for (field, now) in fields.as_object().unwrap() {
                out.push(change(json!({"layer": name, "part": part, "field": field, "now": now})));
            }
        }
    }
    out.extend(settings(&setup["appPlace"]));
    out
}

#[test]
fn everything_can_be_saved() {
    for case in cases() {
        let place = case.setup.app_place.as_ref().unwrap();
        let ours = case.setup.layers.iter().filter(|layer| !layer.when.is_app());
        let empty = Setup {
            template: case.setup.template.clone(),
            layers: ours.map(|layer| Layer::new(&layer.name, layer.when.clone())).collect(),
            app_place: Some(AppPlace { name: place.name.clone(), label: None, colour: None }),
            ..Default::default()
        };
        let wanted = setup_json(&case.look(&case.setup));
        let made = apply(&case.look(&empty), &all_of_it(&wanted)).unwrap();
        assert_eq!(setup_json(&case.look(&made)), wanted, "{}", case.folder.display());

        // and taken out again
        let back =
            all_of_it(&wanted).into_iter().rev().map(|Change { at, was, now }| Change { at, was: now, now: was });
        let made = apply(&case.look(&made), &back.collect::<Vec<_>>()).unwrap();
        assert_eq!(made, empty, "{}", case.folder.display());
    }
}

/// Saves on the made-up keyboard, and gives what's there then.
fn save(setup: &Setup, changes: &[Value]) -> Result<Setup, Vec<(Place, Refused)>> {
    let changes: Vec<_> = changes.iter().cloned().map(change).collect();
    apply(&Lookup::new(setup, &names(), &board(), Os::MacOs), &changes)
}

#[test]
fn only_what_changed_goes_in() {
    let copy = json!({"layer": "_NAV", "part": "R_R1_C4", "field": "key", "was": null, "now": "COPY"});
    let label = json!({"layer": "_NAV", "field": "label", "was": null, "now": "Move"});
    let on_nav = |setup: &Setup| {
        let nav = setup.layer("_NAV").unwrap();
        (nav.get(PartId::from_name("R_R1_C4").unwrap(), PartField::Key), nav.settings.label.clone())
    };
    let first = save(&setup(), std::slice::from_ref(&copy)).unwrap();
    assert_eq!(on_nav(&first), (Some(PartValue::Key(Keycode("COPY".into()))), None));
    // another computer's edit that began before that one, and the first one again
    let both = save(&first, &[label, copy.clone()]).unwrap();
    assert_eq!(on_nav(&both), (Some(PartValue::Key(Keycode("COPY".into()))), Some("Move".into())));

    // two of the same thing: the first one's there, and the other hears about it, with nothing of its save in
    let other = json!({"layer": "_NAV", "part": "R_R1_C4", "field": "key", "was": null, "now": "HELLO"});
    let more = json!({"layer": "_NAV", "part": "R_R1_C5", "field": "key", "was": null, "now": "HELLO"});
    let refused = save(&both, &[more, other]).unwrap_err();
    assert_eq!(refused, [(change(copy).at, Refused::Changed(Some(json!("COPY"))))]);
}

#[test]
fn an_app_layer_is_added_matched_and_removed() {
    let when = json!({"match": [{"bundleId": "com.example.notes"}], "shortcutsUrl": "https://example.com"});
    let parts = json!({"R_R1_C4": {"key": "COPY", "led": "___o___"}});
    let layer = json!({"when": when, "settings": {"colour": "MOSS"}, "parts": parts});
    let added = save(&setup(), &[json!({"layer": "Notes", "now": layer})]).unwrap();
    let notes = added.layer("Notes").unwrap();
    assert_eq!(notes.get(PartId::from_name("R_R1_C4").unwrap(), PartField::Led), Some(PartValue::Led(Led::Off)));

    let site = json!({"match": [{"domain": "notes.example.com"}]});
    let moved = save(&added, &[json!({"layer": "Notes", "field": "when", "was": when, "now": site})]).unwrap();
    let front = Front { site: Some("notes.example.com".into()), ..Default::default() };
    assert_eq!(moved.app_layer(&front).map(|layer| layer.name.as_str()), Some("Notes"));

    // the other computer has changed it since, so it isn't removed with that
    let gone = json!({"layer": "Notes", "was": layer, "now": null});
    assert!(matches!(save(&moved, std::slice::from_ref(&gone)).unwrap_err()[..], [(_, Refused::Changed(Some(_)))]));
    assert_eq!(save(&added, &[gone]).unwrap(), setup());
}

#[test]
fn what_cant_be_saved_says_why() {
    let nothing = json!({"when": {"match": []}, "settings": {}, "parts": {}});
    for (wrong, why) in [
        (json!({"layer": "_NAV", "part": "L_DPAD_UP", "field": "led", "now": 5}), "colour"),
        (json!({"layer": "_NAV", "part": "L_DPAD_UP", "field": "turn", "now": "spin"}), "has no turn"),
        (json!({"layer": "_FN", "part": "L_R1_C1", "field": "key", "now": "KC_A"}), "no layer _FN"),
        (json!({"layer": "_NAV", "now": nothing}), "own layers"),
        (json!({"layer": "_APP", "now": nothing}), "own layers"),
        (json!({"layer": " ", "now": nothing}), "needs a name"),
        (json!({"layer": "_NAV", "field": "when", "was": "key", "now": {"match": []}}), "own layers"),
        (json!({"layer": "Atlas", "field": "when", "was": {"match": []}}), "needs a when"),
        (json!({"layer": "_APP", "field": "animation", "now": "Glow"}), "only a label and a colour"),
        (json!({"keycode": "TWO WORDS", "now": {"kind": "text", "text": "hi"}}), "a keycode's name"),
        (json!({"keycode": "NEW", "now": {"kind": "text", "text": "hi", "speed": 3}}), "doesn't know speed"),
        (json!({"animation": "", "now": {"effect": "breathe"}}), "needs a name"),
    ] {
        let refused = save(&setup(), std::slice::from_ref(&wrong)).unwrap_err();
        assert!(matches!(&refused[..], [(_, Refused::Wrong(text))] if text.contains(why)), "{wrong}: {refused:?}");
    }
    for wrong in [
        json!({"layer": "_NAV", "part": "R_R1_C44", "field": "key", "now": "KC_A"}),
        json!({"layer": "_NAV", "part": "R_R1_C4", "now": "KC_A"}),
        json!({"layer": "_NAV", "field": "size", "now": 1}),
        json!({"keycode": "COPY", "layer": "_NAV", "now": 1}),
        json!({"layer": "_NAV", "field": "label", "now": "Hi", "then": 1}),
        json!({"now": 1}),
    ] {
        assert!(Change::read(&wrong).is_err(), "{wrong}");
    }
}

#[test]
fn what_couldnt_be_read_stays_until_its_replaced() {
    let (names, board, plain) = (names(), board(), setup());
    let look = Lookup::new(&plain, &names, &board, Os::MacOs);
    let mut files = Files::new(&look);
    let text = files.layers.text().replacen("\"___t___\"", "[1, 2, 3]", 1).replacen("_______", "", 1);
    let (file, setup) = wire::files::LayersFile::read(text.as_bytes()).unwrap();
    files.layers = file;
    let is_led = |problem: &&Problem| matches!(problem.at, Place::Part(_, _, PartField::Led));
    let Some(Place::Part(layer, part, _)) = setup.unread.iter().find(is_led).map(|led| &led.at) else { panic!() };
    assert_eq!(setup.unread.len(), 2);

    let led = json!({"layer": layer, "part": part.name(), "field": "led", "was": null, "now": "MOSS"});
    let saved = apply(&Lookup::new(&setup, &names, &board, Os::MacOs), &[change(led)]).unwrap();
    assert_eq!(saved.unread.len(), 1);
    let text = files.layers.write(&Lookup::new(&saved, &names, &board, Os::MacOs));
    assert!(text.contains("\"MOSS\"") && !text.contains("[1, 2, 3]"));
    assert!(text.contains("\"\""), "the other one is as it was");
}

#[test]
fn a_setup_without_a_way_to_the_bootloader_is_found() {
    let mut had_one = false;
    for case in cases() {
        let (ours, factory) = (case.look(&case.setup), case.look(&case.factory));
        let ours = Source { file: &case.layers, look: &ours };
        let factory = Source { file: &case.factory_file, look: &factory };
        let way_out = wire::memory::Memory::built_in(factory.look).has_way_out(&case.board);
        had_one |= way_out;
        assert!(!locks_out(factory, factory), "it's as it was built");

        let mut setup = case.setup.clone();
        for layer in setup.layers.iter_mut().filter(|layer| !layer.when.is_app()) {
            for (part, field) in PartId::all().flat_map(|part| part.fields().iter().map(move |field| (part, *field))) {
                layer.clear(part, field);
            }
        }
        let empty = case.look(&setup);
        let empty = Source { file: ours.file, look: &empty };
        assert_eq!(locks_out(empty, factory), way_out, "{}", case.folder.display());

        // an app layer's key isn't one that's always there, but one on any of the others is enough
        let out = PartValue::Key(Keycode("MO(_MGMT)".into()));
        let key = PartId::from_name("L_R1_C1").unwrap();
        let app = setup.layers.iter_mut().find(|layer| layer.when.is_app());
        app.into_iter().for_each(|layer| layer.set(key, out.clone()).unwrap());
        assert_eq!(locks_out(Source { file: ours.file, look: &case.look(&setup) }, factory), way_out);
        setup.layer_mut("_NAV").unwrap().set(key, out).unwrap();
        assert!(!locks_out(Source { file: ours.file, look: &case.look(&setup) }, factory));
    }
    assert!(had_one, "one of the cases has to have a way out in what's built in");
}
