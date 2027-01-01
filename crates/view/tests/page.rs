//! The page on the made-up setup that `wire`'s tests have.

use std::collections::BTreeSet;

use model::{
    Board, Colour, HapticMotor, Hs, KeyboardSettings, Keycode, Layer, LayerAnimation, LayerField, LayerName,
    LayerValue, Led, Lookup, Mod, MotorKind, Names, Os, PartAnimation, PartField, PartId, PartKind, PartValue, Pedals,
    Recorded, Setup, Target, Tuning, When,
};
use serde_json::{Value, json};
use view::{Now, about, find, look, read_page, recorded, typed};
use wire::files::{AppsFile, Change, LayersFile, Templates, edit, read_names, read_part, settle};

struct Case {
    setup: Setup,
    template: Setup,
    /// what its firmware came with, if that's a later one
    newest: Option<Setup>,
    names: Names,
    board: Board,
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../wire/tests/cases/few-cells/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

impl Case {
    fn new() -> Case {
        let device: Value = serde_json::from_slice(&file("device.json")).unwrap();
        let keycodes = |of: &Value| {
            let all = of["keycodes"].as_object().unwrap().iter();
            all.map(|(name, number)| (name.clone(), number.as_u64().unwrap() as u16)).collect()
        };
        let layer = |layer: &Value| LayerName {
            name: layer["name"].as_str().unwrap().into(),
            is_app_place: layer["host"] == true,
        };
        let board = Board {
            layout_id: 1,
            layers: device["keyboard"]["layers"].as_array().unwrap().iter().map(layer).collect(),
            keycodes: keycodes(&device["keyboard"]),
            has_layer_files: false,
            shows_volume: false,
            has_volume_rest: false,
            has_scroll_speed: false,
            has_motor_timing: false,
            pedals: Some(Pedals { layout_id: 1, keycodes: keycodes(&device["pedals"]), takes_layers: false }),
        };
        let (_, mut setup) = LayersFile::read(&file("layers.json")).unwrap();
        AppsFile::read(&file("profiles.json"), &mut setup).unwrap();
        let (_, template) = LayersFile::read(&file("layers-factory.json")).unwrap();
        Case { setup, template, newest: None, names: read_names(&file("layer-names.json")).unwrap(), board }
    }

    fn templates(&self) -> Templates<'_> {
        Templates { ours: Some(&self.template), newest: self.newest.as_ref().unwrap_or(&self.template) }
    }

    fn with<T>(&self, run: impl FnOnce(&Lookup) -> T) -> T {
        run(&Lookup::new(&self.setup, &self.names, &self.board, Os::MacOs))
    }

    /// The page with some changes that aren't saved.
    fn page(&self, layer: &str, open: &Value, changes: &[Change]) -> Value {
        self.show(json!({"layer": layer, "open": open}), changes)
    }

    fn keycode(&self, name: &str, changes: &[Change]) -> Value {
        self.show(json!({"layer": "_QWERTY", "keycode": name}), changes)
    }

    fn show(&self, request: Value, changes: &[Change]) -> Value {
        let (setup, refused) = self.with(|ours| settle(ours, changes));
        let ours = Lookup::new(&setup, &self.names, &self.board, Os::MacOs);
        let templates = self.templates();
        let now =
            Now { look: &ours, templates, has_settings: true, changes, refused: &refused, problems: &[], broken: &[] };
        json!(look(&now, request["layer"].as_str().unwrap(), &read_page(&request).unwrap()).unwrap())
    }

    fn edit(&self, changes: Vec<Change>, what: Value) -> Vec<Change> {
        self.with(|ours| edit(ours, self.templates(), changes, &what)).unwrap_or_else(|why| panic!("{what}: {why}"))
    }

    fn led(&self, layer: &str, part: &str) -> Value {
        self.page(layer, &Value::Null, &[])["parts"][part]["leds"][0].take()
    }
}

#[test]
fn a_search_finds_keys_and_settings() {
    let mut case = Case::new();
    let nav = case.setup.layers.iter_mut().find(|layer| layer.name == "_NAV").unwrap();
    nav.set(PartId::from_name("L_R1_C1").unwrap(), PartValue::Key(Keycode("KC_MPLY".into()))).unwrap();
    let find = |typed: &str| json!(case.with(|look| find(look, typed)));
    let played = find("mply");
    assert_eq!(played[0]["at"], json!({"layer": "_NAV", "part": "L_R1_C1", "field": "key"}), "{played}");
    assert!(played[0]["words"].as_str().unwrap().starts_with("NAV, "), "{played}");
    assert_eq!(find("KC_MPLY")[0], played[0]);
    assert_eq!(find("tapping")[0]["at"], json!({"keyboard": "term"}));
    assert_eq!((find(" "), find("zzzz")), (json!([]), json!([])));
}

fn fields(editor: &Value) -> Vec<Value> {
    let all = |of: &Value, what: &str| of[what].as_array().unwrap().clone();
    let tabs = all(editor, "sections").into_iter().flat_map(|section| all(&section, "tabs"));
    tabs.flat_map(|tab| all(&tab, "fields")).collect()
}

/// A value that fits a row.
fn sample(input: &Value) -> Option<Value> {
    Some(match input["type"].as_str().unwrap() {
        "keycode" => json!("KC_B"),
        "led" => json!("BLUE"),
        "colour" => json!([12, 200]),
        "animation" => json!("wobble"),
        "haptic" => json!("SHARP_CLICK_60"),
        "choice" => input["options"].as_array().unwrap().last().unwrap()["value"].clone(),
        "choices" => json!([input["options"][2]["value"]]),
        "number" => json!(input["least"].as_u64().unwrap() + input["step"].as_u64().unwrap()),
        "text" => json!("abc"),
        "lines" => json!("abc\nd"),
        "mods" => json!([input["right"][3]["value"], input["right"][0]["value"]]),
        "steps" => json!([{"down": "KC_LSFT"}, {"tap": "KC_A"}, {"wait": 50}, {"text": "abc"}, {"up": "KC_LSFT"}]),
        "matches" => json!([{"name": "Atlas"}]),
        "address" => json!("https://example.com/keys"),
        "wled" => json!("strip.local:8080"),
        "name" | "fixed" => return None,
        other => panic!("there's no value for {other}"),
    })
}

/// What a row says that counts, and where it's from.
fn said(row: &Value) -> String {
    let words = Some(row["words"].as_str().unwrap()).filter(|words| !words.is_empty()).unwrap_or("nothing");
    row["from"].as_str().map_or(words.into(), |from| format!("{words} from {from}"))
}

/// The layer, a trackball and a part of every sort. The others are the same.
fn opens() -> impl Iterator<Item = Value> {
    let parts = [
        "L_R1_C1",
        "R_THUMB_1",
        "L_PADDLE_1",
        "R_DPAD_UP",
        "L_DPAD_PRESS",
        "L_TOP_LOWER",
        "R_TOP_UPPER",
        "R_RING",
        "L_PANEL_LOGO",
        "R_PANEL_SURROUND",
        "PEDAL_L_TOE",
    ];
    let parts = parts.into_iter().map(|part| json!({"part": part}));
    [json!("layer"), json!({"ball": "left"}), json!({"ball": "right"})].into_iter().chain(parts)
}

#[test]
fn every_field_is_in_an_editor_once_on_every_kind_of_layer() {
    let case = Case::new();
    for layer in ["_QWERTY", "_NAV", "_MOUSE", "Drift"] {
        for part in PartId::all() {
            let page = case.page(layer, &json!({"part": part.name()}), &[]);
            let shown = fields(&page["editor"]).into_iter().map(|field| field["at"].clone());
            let shown: Vec<_> = shown.map(|at| at["field"].as_str().unwrap().to_string()).collect();
            assert_eq!(shown.len(), part.fields().len(), "{part}: {shown:?}");
            assert!(part.fields().iter().all(|field| shown.contains(&field.name().into())), "{part}: {shown:?}");
        }
        let page = case.page(layer, &json!("layer"), &[]);
        let shown: BTreeSet<_> =
            fields(&page["editor"]).iter().map(|field| field["at"]["field"].clone().to_string()).collect();
        let all = LayerField::ALL.iter().map(|field| json!(field.name()).to_string());
        assert_eq!(shown, all.chain(["null".into(), "\"when\"".into()]).collect());
    }
}

#[test]
fn an_encoder_that_changes_the_volume_can_show_it() {
    let mut case = Case::new();
    let part = PartId::from_name("L_RING").unwrap();
    let mut turns = |layer: &str, keycode: Option<&str>| {
        let layer = case.setup.layer_mut(layer).unwrap();
        [PartField::Ccw, PartField::Cw, PartField::Animation].into_iter().for_each(|field| layer.clear(part, field));
        if let Some(keycode) = keycode {
            layer.set(part, PartValue::Cw(Keycode(keycode.into()))).unwrap();
        }
    };
    turns("_QWERTY", Some("KC_VOLU"));
    turns("_NAV", None);
    turns("_MOUSE", Some("KC_A"));
    let at = |layer: &str| json!({"layer": layer, "part": "L_RING", "field": "animation"});
    let row_of = |case: &Case, layer: &str, part: &str, changes: &[Change]| {
        let page = case.page(layer, &json!({"part": part}), changes);
        fields(&page["editor"]).into_iter().find(|field| field["at"]["field"] == "animation").unwrap()["rows"].take()
    };
    let offers = |case: &Case, layer: &str, part: &str| {
        let names = row_of(case, layer, part, &[])[0]["input"]["names"].take();
        names.as_array().unwrap().contains(&json!("volume"))
    };
    assert!(!offers(&case, "_QWERTY", "L_RING"), "firmware before 6.7 can't");
    (case.board.has_layer_files, case.board.shows_volume) = (true, true);
    assert!(offers(&case, "_QWERTY", "L_RING"));
    assert!(offers(&case, "_NAV", "L_RING"), "it's what the encoder does on the layer below");
    assert!(!offers(&case, "_MOUSE", "L_RING"), "it does something else there");
    assert!(!offers(&case, "_QWERTY", "R_RING") && !offers(&case, "_QWERTY", "L_R1_C1"));

    let set = |case: &Case, changes: Vec<Change>, layer: &str, path: &str, now: Value| {
        case.edit(changes, json!({"do": "set", "at": at(layer), "path": [path], "now": now}))
    };
    let volume = set(&case, vec![], "_QWERTY", "preset", json!("volume"));
    let rows = row_of(&case, "_QWERTY", "L_RING", &volume);
    let said: Vec<_> = rows.as_array().unwrap().iter().map(said).collect();
    assert_eq!(rows[0]["note"], Value::Null);
    assert_eq!(said.len(), 6, "{said:?}");
    assert_eq!((said[4].as_str(), said[5].as_str()), ("60 % from the preset", "70 % from the preset"));
    let dim = set(&case, volume, "_QWERTY", "dim", json!(5));
    let dim = set(&case, dim, "_QWERTY", "colour3", json!([213, 255]));
    let dim = set(&case, dim, "_QWERTY", "colour2", json!([170, 255]));
    let rows = row_of(&case, "_QWERTY", "L_RING", &dim);
    assert_eq!((&rows[1]["now"], &rows[2]["own"]), (&json!([85, 255]), &json!([170, 255])));
    assert_eq!((&rows[3]["own"], &rows[4]["now"], &rows[5]["own"]), (&json!([213, 255]), &json!(60), &json!(5)));
    // 6.8 can have one colour after it
    assert_eq!(rows.as_array().unwrap().len(), 6);
    case.board.has_volume_rest = true;
    let rows = row_of(&case, "_QWERTY", "L_RING", &dim);
    assert_eq!((&rows[5]["now"], &rows[6]["own"]), (&json!("dim"), &json!(5)));
    let one = set(&case, dim, "_QWERTY", "rest", json!("colour"));
    let rows = row_of(&case, "_QWERTY", "L_RING", &one);
    assert_eq!((&rows[5]["own"], &rows[6]["now"], &rows[7]["now"]), (&json!("colour"), &json!([1, 0]), &json!(60)));
    assert_eq!(rows.as_array().unwrap().len(), 8);
    // black is off, which has no brightness
    let black = set(&case, one.clone(), "_QWERTY", "restColour", json!("___o___"));
    let rows = row_of(&case, "_QWERTY", "L_RING", &black);
    assert_eq!((&rows[6]["own"], &rows[6]["input"]["type"]), (&json!("___o___"), &json!("colourOrOff")));
    assert_eq!(rows.as_array().unwrap().len(), 7);
    // what was set for the other choice is kept
    let back = row_of(&case, "_QWERTY", "L_RING", &set(&case, one, "_QWERTY", "rest", json!("dim")));
    assert_eq!(back[6]["own"], json!(5));
    // one that's left from before says why nothing is to be seen
    let left = row_of(&case, "_MOUSE", "L_RING", &set(&case, vec![], "_MOUSE", "preset", json!("volume")));
    assert!(left[0]["note"].as_str().unwrap().starts_with("It doesn’t show"), "{left}");
}

#[test]
fn every_row_can_be_set_and_reset_on_every_kind_of_layer() {
    let mut case = Case::new();
    let preset = |effect| model::Preset { effect, tuning: Tuning::default() };
    case.setup.animations.insert("wobble".into(), preset(model::Effect::Breathe));
    let mut done = 0;
    for layer in ["_QWERTY", "_NAV", "Drift"] {
        for open in opens() {
            let before = case.page(layer, &open, &[]);
            for field in fields(&before["editor"]) {
                if !field["cannot"].is_null() {
                    // the reason is there instead
                    assert!(field["cannot"].is_string());
                    continue;
                }
                let at = &field["at"];
                let find = |page: &Value| {
                    fields(&page["editor"]).into_iter().find(|field| field["at"] == *at).expect("it's still there")
                };
                // an animation's other rows come with its preset
                let is_animation = at["field"] == "animation";
                let first = if is_animation {
                    case.edit(vec![], json!({"do": "set", "at": at, "path": ["preset"], "now": "wobble"}))
                } else {
                    vec![]
                };
                let rows = find(&case.page(layer, &open, &first))["rows"].as_array().unwrap().clone();
                assert!(!is_animation || rows.len() >= 6);
                for (number, row) in rows.iter().enumerate() {
                    let Some(value) = sample(&row["input"]) else { continue };
                    let set = json!({"do": "set", "at": at, "path": row["path"], "now": value});
                    let changes = case.edit(first.clone(), set);
                    let page = case.page(layer, &open, &changes);
                    let field = find(&page);
                    assert_eq!(field["rows"][number]["own"], value, "{at} {}", row["path"]);
                    assert_eq!(field["rows"][number]["now"], value);
                    assert_eq!(field["rows"][number]["from"], Value::Null);
                    assert!(!field["rows"][number]["words"].as_str().unwrap().is_empty());
                    assert_eq!(field["isEdited"], !changes.is_empty(), "{at}");
                    if let Some(part) = at["part"].as_str() {
                        assert_eq!(page["parts"][part]["isEdited"], !changes.is_empty());
                    }
                    let without = json!({"do": "set", "at": at, "path": row["path"]});
                    let clear = &field["rows"][number]["clear"];
                    assert_eq!(clear.is_null(), row["input"]["type"] == "matches");
                    if !clear.is_null() {
                        let field = find(&case.page(layer, &open, &case.edit(changes.clone(), without)));
                        assert!(field["rows"][number]["own"].is_null(), "{at} {}", row["path"]);
                        assert_eq!(said(&field["rows"][number]), *clear, "{at} {}", row["path"]);
                    }
                    let whole = &page["editor"]["reset"];
                    if !whole.is_null() {
                        let after = case.page(layer, &open, &case.edit(changes.clone(), whole.clone()));
                        assert_eq!(after["editor"]["reset"], Value::Null, "{open}");
                    }
                    if at["field"] != "when" {
                        assert!(field["isChanged"] != true || !whole.is_null(), "{at}");
                        let reset = case.edit(changes, json!({"do": "reset", "at": at}));
                        assert!(!find(&case.page(layer, &open, &reset))["isChanged"].as_bool().unwrap(), "{at}");
                    }
                    done += 1;
                }
            }
        }
    }
    assert!(done > 200, "only {done} rows");
}

/// Everything that can be set on a keycode, one that's of this kind.
#[test]
fn every_row_can_be_set_and_reset_on_every_kind_of_keycode() {
    let case = Case::new();
    let mut done = 0;
    for (kind, _) in model::Kind::ALL {
        let at = json!({"keycode": "NEW_ONE"});
        let find = |changes: &[Change]| {
            let page = case.keycode("NEW_ONE", changes);
            let mut all = fields(&page["keycode"]["editor"]);
            assert_eq!((all.len(), &all[0]["at"]), (1, &at), "it's all under one name");
            (all.swap_remove(0), page)
        };
        let first = case.edit(vec![], json!({"do": "add", "at": at, "kind": kind}));
        let (field, page) = find(&first);
        assert_eq!((&page["keycode"]["editor"]["title"], &field["isEdited"]), (&json!("NEW_ONE"), &json!(true)));
        let rows = field["rows"].as_array().unwrap().clone();
        assert_eq!((&rows[0]["now"], &rows[1]["now"]), (&json!("NEW_ONE"), &json!(kind)));
        assert!(rows.len() >= 5, "{kind} has {} rows", rows.len());
        // what does nothing yet says so
        let wrong = field["problem"].clone();
        assert_eq!(wrong.is_null(), page["keycode"]["editor"]["words"] != "Does nothing yet", "{kind}: {wrong}");
        for (number, row) in rows.iter().enumerate() {
            assert!(row["clear"].is_null(), "a new one has nothing to clear: {row}");
            let Some(value) = sample(&row["input"]) else { continue };
            let set = |value: &Value| json!({"do": "set", "at": at, "path": row["path"], "now": value});
            let changes = case.edit(first.clone(), set(&value));
            let (field, page) = find(&changes);
            let after = &field["rows"][number];
            assert_eq!((&after["own"], &after["now"], &after["from"]), (&value, &value, &Value::Null), "{kind}");
            assert!(!after["words"].as_str().unwrap().is_empty(), "{kind} {}", row["path"]);
            let is_new = field["problem"].is_null() || field["problem"] == wrong;
            // one that was turned into a tap / hold needs an action first
            assert!(is_new || number == 1, "{kind} {}: {}", row["path"], field["problem"]);
            assert_eq!(page["edits"][0]["title"], "Keycode NEW_ONE");
            assert_eq!(page["edits"][0]["was"], "nothing");
            assert!(page["edits"][0]["now"].as_str().is_some_and(|now| !now.is_empty()));
            if !after["clear"].is_null() {
                let (field, _) = find(&case.edit(changes.clone(), set(&Value::Null)));
                assert!(field["rows"][number]["own"].is_null(), "{kind} {}", row["path"]);
                assert_eq!(said(&field["rows"][number]), after["clear"], "{kind} {}", row["path"]);
            }
            // the steps have rows of their own
            for (step, inner) in after["input"]["steps"].as_array().into_iter().flatten().enumerate() {
                let value = sample(&inner["input"]).unwrap();
                let set = json!({"do": "set", "at": at, "path": inner["path"], "now": value});
                let (field, _) = find(&case.edit(changes.clone(), set));
                assert_eq!(field["rows"][number]["input"]["steps"][step]["own"], value);
                done += 1;
            }
            done += 1;
        }
        let remove = &page["keycode"]["editor"]["remove"];
        assert_eq!(remove["title"], "Delete");
        assert_eq!(case.edit(first.clone(), remove["edit"].clone()), [], "it was never there");
        assert!(case.keycode("NEW_ONE", &[])["keycode"].is_null());
    }
    assert!(done > 50, "only {done} rows");
}

#[test]
fn the_keyboards_own_settings() {
    let mut case = Case::new();
    let motors = |case: &Case, changes: &[Change]| {
        let page = case.page("_NAV", &json!("keyboard"), changes);
        let is_it = |field: &&Value| field["at"] == json!({"keyboard": "hapticMotor"});
        let field = fields(&page["editor"]).iter().find(is_it).unwrap().clone();
        (field, page["editor"]["reset"].clone())
    };
    let (field, _) = motors(&case, &[]);
    assert_eq!(field["cannot"], "Requires firmware 5.50");
    case.setup.keyboard.haptic_motor = Some(HapticMotor::only(MotorKind::Lra));
    let (field, _) = motors(&case, &[]);
    assert_eq!((&field["cannot"], &field["rows"][0]["words"]), (&Value::Null, &json!("LRA")));
    let erm = json!({"do": "set", "at": {"keyboard": "hapticMotor"}, "now": "erm"});
    let changes = case.edit(vec![], erm);
    let (field, reset) = motors(&case, &changes);
    assert_eq!((&field["rows"][0]["words"], reset), (&json!("ERM"), Value::Null), "Reset leaves it");
    let reset = json!({"do": "reset", "at": {"keyboard": true}});
    assert_eq!(case.edit(changes.clone(), reset), changes);
    assert_eq!(field["feel"], Value::Null, "its firmware can't try one");

    // the same for recording how the trackballs move, which is on a page of its own
    let record = |case: &Case, changes: &[Change]| {
        let page = case.page("_NAV", &json!("motion"), changes);
        let field = fields(&page["editor"])[0].clone();
        let balls = [&field["rows"][0]["words"], &field["rows"][1]["words"]].map(Value::clone);
        assert_eq!(page["editor"]["reset"], Value::Null, "Reset leaves it");
        (field["cannot"].clone(), balls, page["restarts"].clone())
    };
    let words = |right: &str, left: &str| [json!(right), json!(left)];
    assert_eq!(record(&case, &[]).0, "Requires firmware 6.6");
    case.setup.keyboard.record_motion = Some(Recorded::NONE);
    assert_eq!(record(&case, &[]), (Value::Null, words("Off", "Off"), json!(false)));
    let set = |case: &Case, changes, side: &str, now: bool| {
        case.edit(changes, json!({"do": "set", "at": {"keyboard": "recordMotion"}, "path": [side], "now": now}))
    };
    let on = set(&case, vec![], "left", true);
    assert_eq!(record(&case, &on), (Value::Null, words("Off", "On"), json!(true)));
    let changes = set(&case, on, "left", false);
    assert_eq!(changes, [], "it's as it was");
    case.setup.keyboard.record_motion = Some(Recorded::BOTH);
    let one = set(&case, vec![], "left", false);
    assert_eq!(record(&case, &one), (Value::Null, words("On", "Off"), json!(false)), "the keyboard sends it anyway");

    // from 6.3 on it has their values too
    let built_in = KeyboardSettings::built_in().haptic_motor;
    case.setup.keyboard.haptic_motor = built_in.map(|motor| motor.for_firmware(false));
    let set = |case: &Case, changes: Vec<Change>, path: &[&str], now: Value| {
        case.edit(changes, json!({"do": "set", "at": {"keyboard": "hapticMotor"}, "path": path, "now": now}))
    };
    let words = |field: &Value| -> Vec<String> {
        field["rows"].as_array().unwrap().iter().map(|row| row["words"].as_str().unwrap().into()).collect()
    };
    let titles = |field: &Value| -> Vec<Value> {
        let options = field["rows"][0]["input"]["options"].as_array().unwrap();
        options.iter().map(|option| option["title"].clone()).collect()
    };
    let (field, _) = motors(&case, &[]);
    assert_eq!(words(&field), ["Vybronics VG0832012 (LRA)", "1800 mV", "1850 mV", "235 Hz", "4×", "Medium"]);
    assert_eq!(titles(&field).len(), 2);
    let softer = set(&case, vec![], &["vg0832012", "rated"], json!(1_500));
    let (field, reset) = motors(&case, &softer);
    assert_eq!(words(&field)[..3], ["Custom LRA", "1500 mV", "1850 mV"]);
    assert_eq!((titles(&field).len(), &field["feel"]["lra"]["rated"], reset), (3, &json!(1_500), Value::Null));
    let braked = set(&case, softer.clone(), &["lra", "brake"], json!(7));
    assert_eq!(words(&motors(&case, &braked).0)[4], "Off");
    assert_eq!(set(&case, softer.clone(), &["motor"], json!("vg0832012")), [], "its own values are back");
    let coin = set(&case, softer, &["motor"], json!("coin10mm"));
    let said_coin = words(&motors(&case, &coin).0);
    assert_eq!(said_coin, ["10 mm coin, 3 V (ERM)", "3000 mV", "60-80 ms", "0 ms", "0 ms"]);
    let longer = set(&case, coin, &["coin10mm", "braking"], json!(-15));
    assert_eq!(words(&motors(&case, &longer).0)[4], "-15 ms");

    // and from 6.17 on an LRA's timing
    (case.setup.keyboard.haptic_motor, case.board.has_motor_timing) = (built_in, true);
    assert_eq!(words(&motors(&case, &[]).0)[6..], ["Auto", "300 µs", "25 µs", "25 µs"]);
    let timed = set(&case, vec![], &["vg0832012", "driveTime"], json!(17));
    let (field, _) = motors(&case, &timed);
    assert_eq!((words(&field)[0].as_str(), words(&field)[6].as_str()), ("Custom LRA", "2.1 ms"));
    assert_eq!(field["feel"]["lra"]["driveTime"], json!(17));
    let coin = set(&case, timed.clone(), &["motor"], json!("coin10mm"));
    assert_eq!(words(&motors(&case, &coin).0), said_coin, "an ERM has none");
    assert_eq!(set(&case, coin, &["motor"], json!("vg0832012")), [], "its own are back");
    let case = case;

    let rows = |changes: &[Change], open: &str| -> Vec<(Value, Value)> {
        let page = case.page("_NAV", &json!(open), changes);
        let rows = |field: &Value| field["rows"].as_array().unwrap().clone();
        fields(&page["editor"])
            .iter()
            .filter(|field| field["at"] != json!({"keyboard": "hapticMotor"}))
            .flat_map(|field| rows(field).into_iter().map(|row| (field["at"].clone(), row)))
            .collect()
    };
    let before = rows(&[], "keyboard");
    let all: Vec<_> = before.iter().map(|(_, row)| said(row)).collect();
    let expected = [
        "225 ms from the firmware",
        "2000 ms from the firmware",
        "Off from the firmware",
        "500 from the firmware",
        "100 from the firmware",
        "100 from the firmware",
        "sharp click, 100% from the firmware",
        "Press from the firmware",
        "sharp click, 100% from the firmware",
        "sharp click, 100% from the firmware",
        "sharp click, 100% from the firmware",
    ];
    assert_eq!(all, expected);
    for (number, (at, row)) in before.iter().enumerate() {
        let value = sample(&row["input"]).unwrap();
        let changes = case.edit(vec![], json!({"do": "set", "at": at, "path": row["path"], "now": value}));
        let page = case.page("_NAV", &json!("keyboard"), &changes);
        assert_eq!((&page["restarts"], page["edits"].as_array().unwrap().len()), (&json!(true), 1), "{at}");
        assert_eq!((&page["edits"][0]["isThere"], &page["edits"][0]["was"]), (&json!(true), &json!("the firmware's")));
        assert!(page["edits"][0]["title"].as_str().unwrap().starts_with("Keyboard, "), "{}", page["edits"][0]);
        let (_, after) = &rows(&changes, "keyboard")[number];
        assert_eq!((&after["own"], &after["from"]), (&value, &Value::Null));
        assert_eq!(after["clear"], said(row), "{at}");
        let clear = json!({"do": "set", "at": at, "path": row["path"]});
        assert_eq!(case.edit(changes.clone(), clear), [], "{at}");
        assert_eq!(case.edit(changes, page["editor"]["reset"].clone()), [], "{at}");
    }
    // the keyboard's own screen writes down what's built in too, and then there's nothing to reset
    let same = case.edit(vec![], json!({"do": "set", "at": {"keyboard": "term"}, "now": 225}));
    let page = case.page("_NAV", &json!("keyboard"), &same);
    assert_eq!((&page["editor"]["reset"], page["edits"].as_array().unwrap().len()), (&Value::Null, 1));

    let (at, address) = rows(&[], "wled").swap_remove(0);
    assert_eq!((&at, &address["own"], said(&address)), (&json!({"keyboard": "wled"}), &Value::Null, "nothing".into()));
    let changes = case.edit(vec![], json!({"do": "set", "at": at, "now": "http://192.0.2.7/json/state"}));
    let page = case.page("_NAV", &json!("wled"), &changes);
    assert_eq!((&page["restarts"], &page["edits"][0]["was"]), (&json!(false), &json!("nothing")));
    assert_eq!(page["edits"][0]["title"], "WLED's address");
    let (_, address) = rows(&changes, "wled").swap_remove(0);
    assert_eq!((&address["own"], &address["clear"]), (&json!("192.0.2.7"), &json!("nothing")));
}

#[test]
fn what_a_later_template_would_bring() {
    let mut case = Case::new();
    let made = |case: &Case, changes: &[Change]| case.page("_NAV", &json!("keyboard"), changes)["template"].take();
    let led = |part: &str| json!({"layer": "_NAV", "part": part, "field": "led"});
    let blue = PartValue::Led(Led::Colour(Colour::Named("BLUE".into())));
    let template = model::Template { id: "made-up".into(), version: "1.9.0".into() };
    (case.setup.template, case.template.template) = (Some(template.clone()), Some(template.clone()));
    let name = "made up 1.9.0";
    assert_eq!(made(&case, &[]), json!({"from": name, "note": null, "upgrade": null}));
    assert!(case.page("_NAV", &json!("layer"), &[])["template"].is_null());

    let mut newest = case.template.clone();
    let nav = newest.layer_mut("_NAV").unwrap();
    for part in ["L_R1_C1", "L_R1_C2"] {
        nav.set(PartId::from_name(part).unwrap(), blue.clone()).unwrap();
    }
    newest.layers.push(Layer::new("_NEW", When::Key));
    let later = model::Template { version: "1.10.0".into(), ..template.clone() };
    newest.template = Some(later.clone());
    case.newest = Some(newest);
    case.setup.layers = case.template.layers.clone();

    let mine = case.edit(vec![], json!({"do": "set", "at": led("L_R1_C1"), "now": "RED"}));
    let upgrade = made(&case, &mine)["upgrade"].take();
    assert_eq!((&upgrade["to"], &upgrade["count"]), (&json!("1.10.0"), &json!(1)));
    let clash = &upgrade["clashes"][0];
    assert_eq!((&clash["at"], &clash["ours"], &clash["theirs"]), (&led("L_R1_C1"), &json!("red"), &json!("blue")));
    let notes = upgrade["notes"].as_array().unwrap();
    assert!(notes.len() == 1 && notes[0].as_str().unwrap().contains("NEW"), "{notes:?}");

    let done = case.edit(mine, json!({"do": "upgrade", "take": [led("L_R1_C1")]}));
    let page = case.page("_NAV", &json!("keyboard"), &done);
    assert_eq!(page["template"], json!({"from": "made up 1.10.0", "note": null, "upgrade": null}));
    let edits = page["edits"].as_array().unwrap();
    let version = edits.iter().find(|edit| edit["at"] == json!({"template": true})).unwrap();
    assert_eq!((&version["title"], &version["was"], edits.len()), (&json!("Template"), &json!(name), 3));

    // another one, or an earlier one, isn't an upgrade
    for (id, version, says) in [("other", "1.10.0", "another template"), (&template.id, "1.8.0", "an older template")] {
        case.newest.as_mut().unwrap().template = Some(model::Template { id: id.into(), version: version.into() });
        let made = made(&case, &[]);
        assert!(made["upgrade"].is_null() && made["note"].as_str().unwrap().contains(says), "{made}");
    }
    // without a version of its own everything that's different could be the user's
    case.newest.as_mut().unwrap().template = Some(later);
    case.setup.template = None;
    let made = made(&case, &[]);
    assert!(made["from"].is_null() && made["upgrade"]["notes"].as_array().unwrap().len() == 2, "{made}");
}

#[test]
fn what_a_board_says_about_itself() {
    use wire::firmware::{Build, Halves};
    use wire::ident::{Ident, Product};
    let ident = |product: Product, is_left: bool| {
        let mut reply = wire::ident::ask(7);
        reply[..2].copy_from_slice(&product.id().to_be_bytes());
        reply[6..12].copy_from_slice(&[1, 5, 48, 0, 1 | u8::from(is_left) << 1, 20]);
        reply[12] = 6;
        Ident::read(&reply, 7).unwrap()
    };
    let build = |is_left, patch| Build {
        version: [5, 48, patch],
        is_left,
        crc: Some(0xC0FFEE),
        size: 2049,
        link: 1,
        qmk: "abc123".into(),
    };
    let halves = Halves { this: "RIGHT".into(), other: Some("LEFT".into()), this_is_left: false };
    let facts = |product, patch, halves: Option<&Halves>| {
        let (ident, builds) = (ident(product, false), [Some(build(false, 0)), halves.map(|_| build(true, patch))]);
        let said = view::Said { serial: "RIGHT", ident: Some(&ident), halves, builds: &builds };
        let all = view::facts(&said).into_iter();
        all.map(|fact| (fact.title, fact.left, fact.right, fact.is_wrong)).collect::<Vec<_>>()
    };
    let fact = |title, left: &str, right: &str| (title, left.to_string(), right.to_string(), false);
    let expected =
        [fact("Firmware", "5.48.0", "5.48.0"), fact("Serial", "LEFT", "RIGHT"), fact("USB", "", "Connected")];
    assert_eq!(facts(Product::Keyboard, 0, Some(&halves)), expected);
    let other = &facts(Product::Keyboard, 1, Some(&halves))[0];
    assert_eq!((other.1.as_str(), other.2.as_str(), other.3), ("5.48.1", "5.48.0", true));
    let pedals = facts(Product::Pedals, 0, None);
    assert_eq!(
        (&pedals[0], &pedals[1]),
        (&fact("Firmware", "Not detected", "5.48.0"), &fact("Serial", "Not detected", "RIGHT"))
    );
    let none = view::Said { serial: "X", ident: None, halves: None, builds: &[None, None] };
    assert_eq!(view::facts(&none).len(), 1);
}

#[test]
fn an_editor_says_where_everything_goes() {
    let case = Case::new();
    let columns = |open: Value| -> Vec<(String, String)> {
        let page = case.page("_QWERTY", &open, &[]);
        let text = |section: &Value, what: &str| section[what].as_str().unwrap().to_owned();
        let all = page["editor"]["sections"].as_array().unwrap();
        all.iter().map(|section| (text(section, "title"), text(section, "column"))).collect()
    };
    let is = |all: &[(&str, &str)]| all.iter().map(|(title, at)| ((*title).into(), (*at).into())).collect::<Vec<_>>();
    for part in ["L_R1_C1", "R_THUMB_1", "R_DPAD_UP", "PEDAL_L_TOE"] {
        assert_eq!(columns(json!({"part": part})), is(&[("", "left"), ("", "right")]), "{part}");
    }
    for part in ["R_RING", "L_TOP_LOWER"] {
        let turns = [("Turn left", "left"), ("At rest", "middle"), ("Turn right", "right")];
        assert_eq!(columns(json!({"part": part})), is(&turns), "{part}");
    }
    assert_eq!(columns(json!({"part": "L_PANEL_LOGO"})), is(&[("", "middle")]));
    assert_eq!(columns(json!({"ball": "left"})), is(&[("", "middle"), ("Mouse layer", "middle")]));
    assert_eq!(columns(json!("layer")), is(&[("", "left"), ("Trackballs", "left"), ("", "right")]));
}

/// From firmware 6.15 a ball has two speeds, and the one for what it does now is first.
#[test]
fn a_ball_has_a_speed_for_each_thing_it_does() {
    let mut case = Case::new();
    let speeds = |case: &Case, layer: &str, ball: &str, changes: &[Change]| -> Vec<(String, Value, Value)> {
        let all = fields(&case.page(layer, &json!({"ball": ball}), changes)["editor"]);
        let rows = all.iter().flat_map(|field| field["rows"].as_array().unwrap());
        let speeds =
            rows.filter(|row| row["title"].as_str().is_some_and(|title| title.to_lowercase().contains("speed")));
        speeds.map(|row| (row["title"].as_str().unwrap().into(), row["now"].clone(), row["path"].clone())).collect()
    };
    let titles = |speeds: &[(String, Value, Value)]| speeds.iter().map(|(title, ..)| title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&speeds(&case, "Drift", "left", &[])), ["Speed"]);
    case.board.has_scroll_speed = true;
    for layer in ["_QWERTY", "_NAV", "Drift"] {
        let at = json!({"layer": layer, "field": "trackball"});
        let set = |changes, path: [&str; 2], now| {
            case.edit(changes, json!({"do": "set", "at": at, "path": path, "now": now}))
        };
        let moves = set(set(vec![], ["right", "mode"], json!("pointer")), ["right", "cpi"], json!(700));
        let shown = speeds(&case, layer, "right", &moves);
        assert_eq!(titles(&shown), ["Pointer speed", "Scroll speed"], "{layer}");
        // one speed is for both until the other is set
        assert_eq!((&shown[0].1, &shown[1].1), (&json!(700), &json!(700)), "{layer}");
        let scrolls = set(set(moves, ["right", "mode"], json!("scroll")), ["right", "scrollCpi"], json!(300));
        let shown = speeds(&case, layer, "right", &scrolls);
        assert_eq!(titles(&shown), ["Scroll speed", "Pointer speed"], "{layer}");
        assert_eq!((&shown[0].1, &shown[1].1), (&json!(300), &json!(700)), "{layer}");
    }
}

/// The dimmed value of a row that isn't set is what it would be, and stays that once it's set.
#[test]
fn a_row_says_what_it_would_be_without_a_value() {
    let case = Case::new();
    let invert = |changes: &[Change]| {
        let all = fields(&case.page("Drift", &json!({"ball": "left"}), changes)["editor"]);
        let find = |field: &Value| {
            let row = field["rows"].as_array().unwrap().iter().find(|row| row["title"] == "Invert horizontal")?.clone();
            Some((field["at"].clone(), row))
        };
        all.iter().find_map(find).unwrap()
    };
    let (at, before) = invert(&[]);
    let now = before["now"].as_bool().expect("it's known without being set");
    assert_eq!((&before["own"], &before["otherwise"]), (&Value::Null, &json!(now)));
    let set = case.edit(vec![], json!({"do": "set", "at": at, "path": before["path"], "now": !now}));
    let (_, after) = invert(&set);
    assert_eq!((&after["own"], &after["otherwise"]), (&json!(!now), &json!(now)));
}

#[test]
fn a_keycode_that_is_open_to_be_changed() {
    let mut case = Case::new();
    let named = |does| model::NamedKeycode { does, on: Default::default(), led: None, detail: None };
    let both = model::TapHold {
        tap: Some(Keycode("OURS".into())),
        hold: Some(Keycode("KC_ESC".into())),
        ..Default::default()
    };
    let layer = model::TapHold { hold: Some(Keycode("MO(_NAV)".into())), ..Default::default() };
    let red = Some(Led::Colour(Colour::Named("RED".into())));
    let text = |text: &str| named(model::Does::Text(text.into()));
    let own = case.board.keycodes.keys().next().unwrap().clone();
    case.setup.keycodes = [
        ("BOTH".into(), named(model::Does::TapHold(both))),
        ("LAYER".into(), named(model::Does::TapHold(layer))),
        ("OURS".into(), text("Hello")),
        ("SECRET".into(), text("Tr0ub4dor")),
        ("KC_BSPC".into(), model::NamedKeycode { led: red.clone(), ..named(model::Does::Qmk) }),
        (own.clone(), model::NamedKeycode { detail: Some("ours".into()), ..named(model::Does::Action) }),
    ]
    .into();
    case.template.keycodes = [("OURS".into(), text("Hello")), ("THEIRS".into(), text("Bye"))].into();
    let page = case.keycode(" OURS", &[]);
    let made = &page["keycode"];
    assert_eq!((&made["name"], &made["suggested"], &made["isOwn"]), (&json!("OURS"), &json!("HELLO"), &json!(true)));

    // it's part of another, so it stays
    let editor = &made["editor"];
    assert_eq!(editor["uses"], json!([{"at": {"keycode": "BOTH"}, "title": "BOTH"}]));
    assert!(editor["remove"]["cannot"].as_str().unwrap().contains("BOTH"), "{}", editor["remove"]);
    assert_eq!(editor["reset"], Value::Null);
    assert_eq!(case.keycode("THEIRS", &[])["keycode"], Value::Null, "only the template has it");
    // the board's and QMK's have two rows, and neither can go
    for name in [own.as_str(), "KC_BSPC", "KC_BACKSPACE", "KC_A"] {
        let editor = case.keycode(name, &[])["keycode"]["editor"].take();
        let rows = fields(&editor)[0]["rows"].as_array().unwrap().clone();
        let titles: Vec<_> = rows.iter().map(|row| row["title"].as_str().unwrap()).collect();
        assert_eq!((titles, &editor["remove"]), (vec!["Description", "Default colour"], &Value::Null), "{name}");
    }
    for none in ["LSFT(KC_A)", "", "NO_SUCH"] {
        assert!(case.keycode(none, &[])["keycode"].is_null(), "{none}");
    }

    let row = |name: &str, title: &str| {
        let field = fields(&case.keycode(name, &[])["keycode"]["editor"]).swap_remove(0);
        field["rows"].as_array().unwrap().iter().find(|row| row["title"] == title).unwrap().clone()
    };
    assert_eq!((&row("BOTH", "Tap")["named"], &row("BOTH", "Hold")["named"]), (&json!("OURS"), &json!("KC_ESC")));
    assert!(row("SECRET", "Text")["warning"].as_str().unwrap().starts_with("Looks like a password."));
    assert!(row("OURS", "Text")["warning"].is_null());
    assert_eq!(row("OURS", "Description")["words"], "Types “Hello”");
    assert!(row("BOTH", "Hold")["note"].as_str().unwrap().starts_with("Tapped once."));
    assert!(row("LAYER", "Hold")["note"].is_null() && row("BOTH", "Tap")["note"].is_null());
}

#[test]
fn leds_as_the_keyboard_works_them_out() {
    let mut case = Case::new();
    let (red, blue) = (Led::Colour(Colour::Named("RED".into())), Led::Colour(Colour::Hs(Hs(170, 255))));
    let id = |name: &str| PartId::from_name(name).unwrap();
    let plays = |preset: &str| PartValue::Animation(PartAnimation { preset: preset.into(), tuning: Tuning::default() });
    let preset = |effect| model::Preset { effect, tuning: Tuning::default() };
    case.setup.animations =
        [("slow".into(), preset(model::Effect::Breathe)), ("works".into(), preset(model::Effect::Construction))].into();
    let own = |preset: &str, targets| {
        LayerValue::Animation(LayerAnimation { preset: preset.into(), tuning: Tuning::default(), targets })
    };
    let app = model::App { matches: vec![model::Match::Name("Atlas".into())], shortcuts_url: None };
    let mut layers = [
        Layer::new("_QWERTY", When::Always),
        Layer::new("_NAV", When::Key),
        Layer::new("_MOUSE", When::Trackball),
        Layer::new("Atlas", When::App(app)),
    ];
    let mut set = |layer: usize, part: &str, value: PartValue| layers[layer].set(id(part), value).unwrap();
    set(0, "L_R1_C1", PartValue::Led(red.clone()));
    set(0, "L_R1_C2", PartValue::Led(red.clone()));
    set(0, "L_R1_C2", plays("slow"));
    for layer in [1, 3] {
        set(layer, "L_R1_C1", plays("slow"));
        set(layer, "L_R1_C3", PartValue::Led(Led::Off));
        set(layer, "L_R1_C3", plays("slow"));
        set(layer, "L_R1_C4", PartValue::Led(blue.clone()));
        set(layer, "L_R1_C5", PartValue::Led(Led::Colour(Colour::Named("WHITE".into()))));
        set(layer, "L_R1_C6", PartValue::Led(Led::Colour(Colour::Hs(Hs(1, 0)))));
        set(layer, "L_RING", plays("slow"));
        set(layer, "R_RING", PartValue::Led(Led::Colour(Colour::Named("WHITE".into()))));
        set(layer, "PEDAL_L_TOE", PartValue::Led(Led::Colour(Colour::Named("WHITE".into()))));
    }
    layers[1].settings.set(own("works", None));
    layers[2].settings.set(LayerValue::Colour(Colour::Named("GREEN".into())));
    layers[3].settings.set(own("works", Some(vec![Target::Fin])));
    layers[0].settings.set(LayerValue::Colour(Colour::Named("RED".into())));
    case.setup.layers = layers.into();

    for (layer, part, colour, is_below, moves) in [
        ("_NAV", "L_R1_C1", Some("#ff0000"), true, "stripes"), // its own animation isn't played, as it has no colour there
        ("Atlas", "L_R1_C1", Some("#ff0000"), true, "moves"),
        ("_NAV", "L_R1_C2", Some("#ff0000"), true, "moves"), // as the layer below has it
        ("Atlas", "L_R1_C2", Some("#ff0000"), true, "moves"),
        ("_NAV", "L_R1_C3", None, false, "still"),
        ("_NAV", "L_R1_C4", Some("#0000ff"), false, "still"),
        ("Atlas", "L_R1_C4", Some("#0000ff"), false, "still"),
        ("_NAV", "L_R1_C5", None, false, "still"), // white by name is the base effect
        ("Atlas", "L_R1_C5", None, false, "still"),
        ("_NAV", "L_R1_C6", Some("#ffffff"), false, "still"),
        ("_NAV", "L_RING", Some("#3737ff"), true, "moves"),
        ("Atlas", "L_RING", Some("#3737ff"), true, "moves"),
        ("_NAV", "R_RING", Some("#3737ff"), false, "still"), // and the template's colour on an encoder
        ("Atlas", "R_RING", Some("#ffffff"), false, "still"), // but not from an app layer
        ("_NAV", "PEDAL_L_TOE", Some("#ffffff"), false, "still"),
        ("_QWERTY", "L_R2_C1", None, true, "still"),
        ("_NAV", "L_PANEL_LOGO", Some("#00fcff"), true, "still"),
        ("_NAV", "L_PANEL_SURROUND", None, true, "still"),
    ] {
        let led = case.led(layer, part);
        let shown = match (&led["moves"], &led["moves"]["isStriped"]) {
            (Value::Null, _) => "still",
            (_, Value::Bool(true)) => "stripes",
            _ => "moves",
        };
        assert_eq!(led["colour"], json!(colour), "{layer} {part}: {led}");
        assert_eq!((&led["isBelow"], shown), (&json!(is_below), moves), "{layer} {part}: {led}");
        let is_dark = colour.is_none() && part == "L_R1_C3";
        assert_eq!(led["isBase"], json!(colour.is_none() && !is_dark), "{layer} {part}: {led}");
    }
    // from firmware 6.0 on, every kind of layer is the same
    case.board.has_layer_files = true;
    for (part, colour, is_moving) in [
        ("L_R1_C1", Some("#ff0000"), true),
        ("L_R1_C3", None, false),
        ("L_R1_C5", Some("#ffffff"), false),
        ("L_RING", Some("#3737ff"), true),
        ("R_RING", Some("#ffffff"), false),
    ] {
        for layer in ["_NAV", "Atlas"] {
            let led = case.led(layer, part);
            let shown = (&led["colour"], !led["moves"].is_null(), &led["moves"]["isStriped"] == true);
            assert_eq!(shown, (&json!(colour), is_moving, false), "{layer} {part}: {led}");
        }
    }
    case.board.has_layer_files = false;

    let fins = |layer: &str| case.page(layer, &Value::Null, &[])["fins"].take();
    assert_eq!(fins("_NAV")[0]["colour"], "#ffffff");
    assert!(!fins("_NAV")[0]["moves"].is_null(), "construction has a colour of its own");
    assert_eq!((&fins("_MOUSE")[0]["colour"], &fins("_MOUSE")[3]["colour"]), (&json!("#ff0000"), &json!("#0000ff")));
}

#[test]
fn an_animations_colours() {
    let case = Case::new();
    let moves = |effect: &str, more: Value| {
        let mut case = Case {
            setup: case.setup.clone(),
            template: case.template.clone(),
            newest: None,
            names: case.names.clone(),
            board: case.board.clone(),
        };
        let mut preset = json!({"effect": effect});
        preset.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let changes = case.edit(vec![], json!({"do": "set", "at": {"animation": "it"}, "now": preset}));
        case.setup = case.with(|ours| settle(ours, &changes)).0;
        let mut page = Case::with(&case, |ours| json!(about(ours)));
        let all = page["animations"].as_array_mut().unwrap();
        all.iter_mut().find(|one| one["name"] == "it").unwrap()["moves"].take()
    };
    let at = |moves: &Value, part: f32| moves["colours"][(part * 48.0) as usize].clone();
    // the colour it's shown on is cyan
    let breathe = moves("breathe", json!({"depth": 100}));
    assert_eq!(
        (at(&breathe, 0.0), at(&breathe, 0.5), &breathe["period"]),
        (json!("#00fcff"), json!("#000000"), &json!(3000))
    );
    let towards = moves("blink", json!({"colour": "RED", "colour2": [170, 255], "depth": 50}));
    assert_eq!((at(&towards, 0.0), at(&towards, 0.9)), (json!("#ff0000"), json!("#800080")));
    let pulse = moves("pulse", json!({"depth": 100}));
    assert_eq!((at(&pulse, 0.0), at(&pulse, 0.125)), (json!("#000000"), json!("#00fcff")));
    let rainbow = moves("rainbow", json!({}));
    assert_eq!(rainbow["colours"].as_array().unwrap().iter().collect::<Vec<_>>().len(), 48);
    let works = moves("construction", json!({}));
    assert_eq!((at(&works, 0.0), at(&works, 0.5)), (json!("#fcff00"), json!("#000000")));
}

#[test]
fn words_for_what_keys_do() {
    let mut case = Case::new();
    let named = |does| model::NamedKeycode { does, on: Default::default(), led: None, detail: None };
    let both = model::TapHold {
        tap: Some(Keycode("KC_ESC".into())),
        hold: Some(Keycode("MO(_NAV)".into())),
        ..Default::default()
    };
    let shift = model::TapHold { hold: Some(Keycode("LSFT(KC_NO)".into())), ..Default::default() };
    let l = Keycode("KC_L".into());
    let circle = |name: &str| model::Does::Macro(vec![model::Step::Tap(Keycode(name.into()))]);
    case.setup.keycodes = [
        ("BOTH".into(), named(model::Does::TapHold(both))),
        ("HELLO".into(), named(model::Does::Text("Hello\n".into()))),
        ("ONE".into(), named(circle("TWO"))),
        ("SEQ".into(), named(model::Does::Macro(vec![model::Step::Wait(5), model::Step::Tap(Keycode("KC_A".into()))]))),
        ("SHIFT".into(), named(model::Does::TapHold(shift))),
        ("TWO".into(), named(circle("ONE"))),
        ("KC_BSPC".into(), named(model::Does::Qmk)),
        ("HOME_L".into(), named(model::Does::ModTap { mods: vec![Mod::Option], tap: l, hold_mode: None })),
    ]
    .into();
    // the firmware's list has a definition for one, and nothing to say about the other
    case.names.keycodes.push(("HOME_L".into(), "MT(MOD_LALT, KC_L)".into()));
    case.names.defines.push(("HOME_L".into(), "MT(MOD_LALT, KC_L)".into()));
    case.names.keycodes.push(("KC_NOTHING".into(), "the keymap's own keycode".into()));
    case.board.keycodes.insert("KC_NOTHING".into(), 0x7EFF);
    case.with(|ours| {
        let words = |text: &str| {
            let typed = typed(ours, text, model::Device::Keyboard).unwrap();
            (typed.words.cap, typed.words.title)
        };
        for (text, cap, title) in [
            ("KC_A", "A", "A"),
            ("LGUI(LSFT(KC_4))", "⇧⌘4", "⇧⌘ 4"),
            ("LGUI_T(KC_SPC)", "␣", "Tap for Space, hold for ⌘"),
            ("LT(_NAV, KC_TAB)", "⇥", "Tap for Tab, hold for NAV"),
            ("MO(_NAV)", "MO NAV", "Hold for NAV"),
            ("BOTH", "BOTH", "Tap for Escape, hold for NAV"),
            ("HELLO", "HELLO", "Types “Hello⏎”"),
            ("ONE", "ONE", "TWO"),
            ("SEQ", "SEQ", "Waits 5 ms, then A"),
            ("SHIFT", "SHIFT", "Hold for ⇧"),
            ("KC_BSPC", "⌫", "Backspace"),
            ("HOME_L", "HOME L", "Tap for L, hold for ⌥"),
            ("KC_NOTHING", "NOTHING", "NOTHING"),
            ("KC_TRNS", "", "What the layer below has"),
        ] {
            assert_eq!(words(text), (cap.into(), title.into()), "{text}");
        }
        assert!(typed(ours, "QK_BOOT", model::Device::Keyboard).unwrap().note.is_some());
        assert!(typed(ours, "KC_NOPE", model::Device::Keyboard).is_err());
        assert!(typed(ours, "HELLO", model::Device::Pedals).is_err());
    });
    assert_eq!(recorded("KeyC", &["command"]), Ok("LGUI(KC_C)".into()));
    assert_eq!(recorded("Digit4", &["shift", "command", "control"]), Ok("LCTL(LSFT(LGUI(KC_4)))".into()));
    assert!(recorded("Nope", &[]).is_err());
}

/// App layers have their colours as numbers in the files, until the old host is gone.
#[test]
fn a_colour_has_its_name_also_as_numbers() {
    let case = Case::new();
    let words = |led: Value| {
        let at = json!({"layer": "_NAV", "part": "R_R1_C4", "field": "led"});
        let changes = case.edit(vec![], json!({"do": "set", "at": at, "now": led}));
        case.page("_NAV", &Value::Null, &changes)["edits"][0]["now"].take()
    };
    for (led, said) in [
        (json!("CYAN"), "cyan"),
        (json!([128, 255]), "cyan"),
        (json!([1, 0]), "white"),
        (json!([20, 77]), "#ffd6b2"),
        (json!("___o___"), "off"),
        (json!("___b___"), "default effect"),
    ] {
        assert_eq!(words(led.clone()), said, "{led}");
    }
}

/// Everything in the lists can go on a key or a pedal.
#[test]
fn every_choice_is_a_real_one() {
    let case = Case::new();
    case.with(|ours| {
        let about = json!(about(ours));
        for (list, on) in [("keycodes", model::Device::Keyboard), ("pedalKeycodes", model::Device::Pedals)] {
            let mut seen = BTreeSet::new();
            for group in about[list].as_array().unwrap() {
                for code in group["codes"].as_array().unwrap() {
                    let name = code["name"].as_str().unwrap();
                    let filled = name.replace('…', if name.starts_with("LM(") { "MOD_LSFT" } else { "KC_A" });
                    assert!(typed(ours, &filled, on).is_ok(), "{name} in {list}: {:?}", typed(ours, &filled, on));
                    assert!(seen.insert(name), "{name} is in {list} twice");
                    assert_eq!(code["number"].is_null(), name.contains('…'), "{code}");
                }
            }
        }
        let mut seen = BTreeSet::new();
        for colour in about["colours"].as_array().unwrap() {
            let led = read_part(PartId::from_name("L_R1_C1").unwrap(), PartField::Led, &colour["value"]);
            let is_colour = matches!(led, Ok(Some(PartValue::Led(Led::Colour(_)))));
            assert_eq!(is_colour, colour["colour"].is_string(), "{colour}");
            assert!(colour["title"] != "" && seen.insert(colour["title"].as_str().unwrap()), "{colour}");
        }
    });
}

/// A layer's file can have a keycode under another name than the list, and the setup's own names are in the list too.
#[test]
fn a_key_finds_its_keycode_in_the_list() {
    let mut case = Case::new();
    let ours = model::NamedKeycode { does: model::Does::Qmk, on: Default::default(), led: None, detail: None };
    case.setup.keycodes.insert("KC_ENTER".into(), ours);
    let listed = case.with(|ours| json!(about(ours).keycodes));
    let codes: Vec<_> = listed.as_array().unwrap().iter().flat_map(|of| of["codes"].as_array().unwrap()).collect();
    // without one of its own a key does what the layer below has, so this has to be a choice
    assert_eq!((&codes[0]["name"], &codes[0]["title"]), (&json!("KC_NO"), &json!("Nothing")));
    let ours = codes.iter().find(|code| code["name"] == "KC_ENTER").unwrap();
    assert_eq!(ours["also"], json!(["KC_ENT"]), "the page tells by this that they're one keycode");
    let key = |layer: &str, changes: &[Change]| {
        let page = case.page(layer, &json!({"part": "L_R1_C1"}), changes);
        fields(&page["editor"]).into_iter().find(|field| field["at"]["field"] == "key").unwrap()
    };
    for (name, same) in [
        ("KC_ENT", vec!["KC_ENTER", "KC_ENT"]),
        ("KC_BACKSPACE", vec!["KC_BSPC"]),
        ("MO(4)", vec!["MO(_NAV)", "NAV_HOLD"]),
        ("LSFT(KC_4)", vec!["KC_DLR"]),
        ("LGUI(LSFT(KC_4))", vec![]),
    ] {
        let set = json!({"do": "set", "at": key("_QWERTY", &[])["at"], "path": [], "now": name});
        let own = &key("_QWERTY", &case.edit(vec![], set))["rows"][0]["number"];
        assert!(own.is_number(), "{name}");
        let found: Vec<_> = codes.iter().filter(|code| code["number"] == *own).map(|code| &code["name"]).collect();
        assert_eq!(found, same, "{name}");
    }
    let clear = json!({"do": "set", "at": key("_NAV", &[])["at"], "path": []});
    let below = &key("_NAV", &case.edit(vec![], clear))["rows"][0];
    assert!(below["now"].is_string() && below["number"].is_null(), "{below}");
}

/// The files in `devices/` say where a board's parts are, and nothing in the page knows which there should be.
#[test]
fn every_part_is_drawn_once_and_on_its_own_board() {
    for (board, has_pedals) in [("arcboard_mk22", false), ("arcpedals_mk2", true)] {
        let path = format!("{}/../../devices/{board}.json", env!("CARGO_MANIFEST_DIR"));
        let board: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let sides = board["parts"].as_array().unwrap().iter().flat_map(|part| part["names"].as_array().unwrap());
        let mut drawn: Vec<_> = sides.map(|name| name.as_str().unwrap()).collect();
        let is_on_it = |part: &PartId| (part.kind() == PartKind::Pedal) == has_pedals;
        let mut parts: Vec<_> = PartId::all().filter(is_on_it).map(PartId::name).collect();
        drawn.sort();
        parts.sort();
        assert_eq!(drawn, parts);
    }
}
