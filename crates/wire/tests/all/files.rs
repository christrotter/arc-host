//! What a file has that this version doesn't know is reported, and stays there through any edit. An edit changes only
//! what it's about.

use model::*;
use serde_json::{Value, json};
use wire::files::{AppsFile, LayersFile};

use crate::made_up::{board, keycode, names, setup};

fn look<'a>(setup: &'a Setup, names: &'a Names, board: &'a Board) -> Lookup<'a> {
    Lookup::new(setup, names, board, Os::MacOs)
}

fn part(name: &str) -> PartId {
    PartId::from_name(name).unwrap()
}

fn unread(setup: &Setup) -> Vec<String> {
    setup.unread.iter().map(Problem::to_string).collect()
}

/// The lines that are only in one of them.
fn changes(before: &str, after: &str) -> Vec<String> {
    let only = |a: &str, b: &str, sign| {
        let missing = a.lines().filter(|line| !b.lines().any(|other| other == *line));
        missing.map(|line| format!("{sign} {}", line.trim())).collect::<Vec<_>>()
    };
    [only(before, after, '-'), only(after, before, '+')].concat()
}

#[test]
fn layers_json() {
    let (names, board, setup) = (names(), board(), setup());
    let mut document: Value =
        serde_json::from_str(&LayersFile::default().write(&look(&setup, &names, &board))).unwrap();
    document["homeBase"] = json!({"name": "a desk", "id": "1234"});
    document["sounds"] = json!({"on": true});
    document["keycodes"]["ODD"] = json!({"kind": "dance", "partner": "KC_A"});
    document["keycodes"]["COPY"]["since"] = json!("version 9");
    document["animations"]["Odd"] = json!({"effect": "melt"});
    let nav = &mut document["layers"][2];
    assert_eq!(nav["name"], "_NAV");
    nav["scent"] = json!("pine");
    nav["colour"] = json!(false);
    nav["keys"][0][0] = json!(7);
    nav["leds"][1][1] = json!([300, 0]);
    let (mut file, mut setup) = LayersFile::read(document.to_string().as_bytes()).unwrap();
    assert_eq!(
        unread(&setup),
        [
            "layer _NAV, colour: false isn't a colour's name or a hue and saturation, 0-255 each",
            "layer _NAV, L_R1_C1 key: 7 isn't a keycode",
            "layer _NAV, L_R2_C2 led: [300,0] isn't a colour's name or a hue and saturation, 0-255 each",
            "layer _NAV, scent: this version doesn't know it",
            "layers.json, sounds: this version doesn't know it",
            "keycode COPY, since: this version doesn't know it",
            "keycode ODD: this version doesn't know the kind dance",
            "animation Odd: effect: \"melt\" isn't one of breathe, pulse, blink, construction, rainbow, volume",
        ]
    );

    let before = file.text();
    assert_eq!(serde_json::from_str::<Value>(&before).unwrap(), document);
    assert_eq!(file.write(&look(&setup, &names, &board)), before);

    // an edit of something else, in the same row
    setup.layer_mut("_NAV").unwrap().set(part("L_R1_C3"), PartValue::Key(keycode("KC_B"))).unwrap();
    let after = file.write(&look(&setup, &names, &board));
    let row = |keys: &str| format!("[{keys}, {}],", ["\"_______\""; 9].join(", "));
    assert_eq!(
        changes(&before, &after),
        [format!("- {}", row("7, \"_______\", \"_______\"")), format!("+ {}", row("7, \"_______\", \"KC_B\"")),]
    );

    // new values where there was something else, and of a keycode that has more than this version knows
    setup.layer_mut("_NAV").unwrap().set(part("L_R1_C1"), PartValue::Key(keycode("KC_A"))).unwrap();
    setup.keycodes.get_mut("COPY").unwrap().detail = Some("copies".into());
    setup.keycodes.get_mut("HELLO").unwrap().does = Does::Text("hi".into());
    let again = file.write(&look(&setup, &names, &board));
    assert_eq!(
        changes(&after, &again),
        [
            format!("- {}", row("7, \"_______\", \"KC_B\"")),
            r#"- "COPY": {"key": "KC_C", "kind": "combo", "mods": ["cmd"], "since": "version 9"},"#.into(),
            r#"- "HELLO": {"kind": "text", "text": "hello"},"#.into(),
            format!("+ {}", row("\"KC_A\", \"_______\", \"KC_B\"")),
            r#"+ "COPY": {"detail": "copies", "key": "KC_C", "kind": "combo", "mods": ["cmd"], "since": "version 9"},"#
                .into(),
            r#"+ "HELLO": {"kind": "text", "text": "hi"},"#.into(),
        ]
    );
    let (_, read) = LayersFile::read(again.as_bytes()).unwrap();
    assert_eq!((read.unread.len(), &read.layers, &read.keycodes), (7, &setup.layers, &setup.keycodes));

    // one that isn't listed any more is cleared
    setup.unread.retain(|problem| !matches!(&problem.at, Place::Setting(_, LayerField::Colour) | Place::Animation(_)));
    let last = file.write(&look(&setup, &names, &board));
    assert_eq!(
        changes(&again, &last),
        [
            r#"- "colour": false,"#,
            r#"- "Glow": {"effect": "breathe"},"#,
            r#"- "Odd": {"effect": "melt"}"#,
            r#"+ "Glow": {"effect": "breathe"}"#
        ]
    );
}

/// The template has some on the pedals.
#[test]
fn a_colour_in_braces() {
    let (names, board, setup) = (names(), board(), setup());
    let mut document: Value =
        serde_json::from_str(&LayersFile::default().write(&look(&setup, &names, &board))).unwrap();
    document["layers"][2]["pedalLeds"] =
        json!([["{5, 6, 255}", "{40,200}", "{300, 0, 0}", "___t___"], ["___t___", "___t___", "___t___", "___t___"]]);
    let (mut file, mut setup) = LayersFile::read(document.to_string().as_bytes()).unwrap();
    assert_eq!(unread(&setup), [""; 0]);
    let nav = setup.layer("_NAV").unwrap();
    let led = |name: &str| nav.get(part(name), PartField::Led);
    let some = |colour| Some(PartValue::Led(Led::Colour(colour)));
    assert_eq!(led("PEDAL_L_LEFT"), some(Colour::Hs(Hs(5, 6))));
    assert_eq!(led("PEDAL_L_TOE"), some(Colour::Hs(Hs(40, 200))));
    // one that isn't a colour is a name that nothing has
    assert_eq!(led("PEDAL_L_BALL"), some(Colour::Named("{300, 0, 0}".into())));

    // the ones that aren't changed stay as they're written
    let green = PartValue::Led(Led::Colour(Colour::Hs(Hs(85, 255))));
    setup.layer_mut("_NAV").unwrap().set(part("PEDAL_L_BALL"), green).unwrap();
    let before = file.text();
    assert_eq!(
        changes(&before, &file.write(&look(&setup, &names, &board))),
        [
            r#"- ["{5, 6, 255}", "{40,200}", "{300, 0, 0}", "___t___"],"#,
            r#"+ ["{5, 6, 255}", "{40,200}", [85, 255], "___t___"],"#
        ]
    );
}

#[test]
fn profiles_json() {
    let (names, board, own) = (names(), board(), setup());
    let document = json!({
        "version": 1,
        "profiles": {
            "Atlas": {
                "match": [{"bundleId": "com.example.atlas"}, {"exe": "atlas.exe"}],
                "actions": {"fly": "KC_F"},
                "mood": "calm",
                "slots": {
                    "L_R1_C1": {"keycode": "", "led": "MOSS", "smell": 3},
                    "L_R9_C9": {"keycode": "KC_A"},
                },
            },
            "Maps": {"match": [{"name": "Maps"}], "slots": {"L_R1_C1": {"keycode": "KC_A"}, "L_R1_C2": {"keycode": "KC_B"}}},
            "Nothing": {"slots": {}},
            "_NAV": {"match": []},
            "_APP": {"match": []},
        },
        "theme": "dark",
    });
    let mut setup = Setup { layers: own.layers.into_iter().filter(|layer| !layer.when.is_app()).collect(), ..own };
    let mut file = AppsFile::read(document.to_string().as_bytes(), &mut setup).unwrap();
    assert_eq!(
        unread(&setup),
        [
            "profiles.json, theme: this version doesn't know it",
            "layer Atlas, L_R1_C1 key: \"\" isn't a keycode",
            "layer Atlas, L_R1_C1, smell: this version doesn't know it",
            "layer Atlas, L_R9_C9: it isn't a part of the keyboard or the pedals",
            "layer Atlas, mood: this version doesn't know it",
            "layer Nothing: it has no match",
            "layer _APP: another layer has this name",
            "layer _NAV: another layer has this name",
        ]
    );
    // the rest of the slot works, and the match that it doesn't know doesn't
    let atlas = setup.layer("Atlas").unwrap();
    assert_eq!(
        atlas.get(part("L_R1_C1"), PartField::Led),
        Some(PartValue::Led(Led::Colour(Colour::Named("MOSS".into()))))
    );
    let front = |id: &str| Front { bundle_id: Some(id.into()), ..Default::default() };
    assert_eq!(setup.app_layer(&front("com.example.atlas")), Some(atlas));
    assert_eq!(setup.app_layer(&front("atlas.exe")), None);

    let before = file.text();
    assert_eq!(serde_json::from_str::<Value>(&before).unwrap(), document);
    assert_eq!(file.write(&look(&setup, &names, &board)), before);

    // an app layer taken out, one that's new, one with another name, and one with a part taken out
    let mut charts = setup.layers.pop().unwrap();
    assert_eq!(std::mem::replace(&mut charts.name, "Charts".into()), "Maps");
    charts.clear(part("L_R1_C1"), PartField::Key);
    setup.layers.push(charts);
    setup.layers.push(Layer::new(
        "New",
        When::App(App { matches: vec![Match::Site("example.com".into())], ..Default::default() }),
    ));
    let after = file.write(&look(&setup, &names, &board));
    let mut expected = document.clone();
    let profiles = expected["profiles"].as_object_mut().unwrap();
    profiles.remove("Maps");
    profiles.insert("Charts".into(), json!({"match": [{"name": "Maps"}], "slots": {"L_R1_C2": {"keycode": "KC_B"}}}));
    profiles.insert("New".into(), json!({"match": [{"domain": "example.com"}], "slots": {}}));
    assert_eq!(serde_json::from_str::<Value>(&after).unwrap(), expected);
}

#[test]
fn one_that_isnt_ours() {
    let read = |text: &str| LayersFile::read(text.as_bytes()).unwrap_err();
    assert!(read("{").starts_with("layers.json isn't JSON: "));
    assert_eq!(read("[]"), "layers.json isn't an object");
    assert_eq!(read(r#"{"layers": []}"#), "layers.json has no version");
    assert_eq!(read(r#"{"version": 2}"#), "layers.json is version 2, and this app only reads version 1");
    assert_eq!(read(r#"{"version": 1}"#), "layers.json has no list of layers");
    assert_eq!(read(r#"{"version": 1, "layers": [{"name": "_NAV"}]}"#), "layers.json: _NAV has no keys");
    let short = json!({"version": 1, "layers": [{"name": "_NAV", "keys": [["KC_A"]]}]}).to_string();
    assert_eq!(read(&short), "layers.json: _NAV: keys isn't rows of [12, 12, 12, 12, 10, 6, 10]");

    let mut setup = setup();
    let before = setup.clone();
    let apps = AppsFile::read(br#"{"version": 1, "profiles": []}"#, &mut setup);
    assert_eq!((apps.unwrap_err(), setup), ("profiles.json: its profiles aren't an object".into(), before));
}
