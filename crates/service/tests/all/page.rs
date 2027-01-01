//! What the app's Keyboard page asks for.

use sim::Power;

use crate::*;

pub fn look(machine: &Machine, id: &str, more: Value) -> Value {
    let mut request = json!({"do": "look", "board": id, "layer": "_NAV"});
    request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    machine.ok(request)
}

#[test]
fn a_layer_is_edited_and_saved() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let at = json!({"layer": "_NAV", "part": "R_R1_C4", "field": "key"});
    let open = json!({"part": "R_R1_C4"});
    let before = look(&machine, &id, json!({"open": open}));
    assert_eq!((&before["layer"], &before["changes"]), (&json!("_NAV"), &json!([])));

    let edited = look(&machine, &id, json!({"open": open, "edit": {"do": "set", "at": at, "now": "KC_F9"}}));
    assert_eq!(edited["parts"]["R_R1_C4"]["caps"][0], json!({"text": "F9", "isBelow": false}));
    assert_eq!(edited["editor"]["sections"][0]["tabs"][0]["fields"][0]["rows"][0]["own"], "KC_F9");
    assert_eq!(edited["edits"][0]["now"], "F9");
    let nav =
        |page: &Value| page["layers"].as_array().unwrap().iter().find(|row| row["name"] == "_NAV").cloned().unwrap();
    assert_eq!((&nav(&before)["isEdited"], &nav(&edited)["isEdited"]), (&json!(false), &json!(true)));
    let changes = &edited["changes"];
    // it's the same page without the edit, and nothing's on the keyboard yet
    assert_eq!(look(&machine, &id, json!({"open": open, "changes": changes})), edited);
    assert_eq!(look(&machine, &id, json!({"open": open})), before);

    machine.ok(json!({"do": "save", "board": id, "changes": changes}));
    let saved = look(&machine, &id, json!({"changes": changes, "saved": changes}));
    assert_eq!(saved["parts"]["R_R1_C4"]["caps"], edited["parts"]["R_R1_C4"]["caps"]);
    assert_eq!((&saved["changes"], &saved["edits"]), (&json!([]), &json!([])));
    // and Undo brings back what was there before the save
    let undone = look(&machine, &id, json!({"open": open, "changes": [], "saved": changes}));
    assert_eq!(undone["parts"]["R_R1_C4"]["caps"], before["parts"]["R_R1_C4"]["caps"]);
    let edit = &undone["edits"][0];
    assert_eq!((&edit["was"], &edit["now"]), (&json!("F9"), &json!("the layer below's")));

    // another computer changes the same after this edit began
    let mine = look(&machine, &id, json!({"edit": {"do": "set", "at": at, "now": "KC_F1"}}));
    let theirs = look(&machine, &id, json!({"edit": {"do": "set", "at": at, "now": "KC_F2"}}));
    machine.ok(json!({"do": "save", "board": id, "changes": theirs["changes"]}));
    let both = look(&machine, &id, json!({"changes": mine["changes"]}));
    assert_eq!((&both["edits"][0]["theirs"], &both["edits"][0]["now"]), (&json!("F2"), &json!("F1")));
    assert_eq!(both["parts"]["R_R1_C4"]["caps"][0]["text"], "F2");
    let kept = look(&machine, &id, json!({"changes": mine["changes"], "edit": {"do": "keep", "at": at}}));
    assert_eq!((&kept["edits"][0]["theirs"], &kept["edits"][0]["was"]), (&Value::Null, &json!("F2")));
    assert_eq!(kept["parts"]["R_R1_C4"]["caps"][0]["text"], "F1");
}

/// Some values are written in other words than they were picked in, and the app doesn't always hear that a save is done.
#[test]
fn what_the_keyboard_has_already_is_not_a_change() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let set = |layer: &str, field: &str, now: &str| json!({"do": "set", "at": {"layer": layer, "part": "R_R1_C4", "field": field}, "now": now});
    let changes = [
        // a colour that the old host has no name for
        set("_NAV", "led", "CORAL"),
        json!({"do": "add", "at": {"layer": "Mail"}, "when": {"match": [{"bundleId": "com.example.mail"}]}}),
        set("Mail", "led", "CORAL"),
        set("Mail", "key", "KC_A"),
    ];
    let changes = changes.into_iter().fold(json!([]), |changes, edit| {
        look(&machine, &id, json!({"changes": changes, "edit": edit}))["changes"].take()
    });
    assert_eq!((changes.as_array().unwrap().len(), &changes[0]["now"]), (4, &json!([11, 176])));
    machine.ok(json!({"do": "save", "board": id, "changes": changes}));

    let left = |more: Value| look(&machine, &id, more)["changes"].take();
    assert_eq!(left(json!({"changes": changes, "saved": changes})), json!([]));
    assert_eq!(left(json!({"changes": changes})), json!([]), "it never heard of the save");
    assert_eq!(left(json!({"changes": changes, "isSaving": true})), changes, "it's about to hear of it");
    // what's changed while the save runs is all that's left
    let more = left(json!({"changes": changes, "isSaving": true, "edit": set("Mail", "key", "KC_F9")}));
    let new = json!([{"layer": "Mail", "part": "R_R1_C4", "field": "key", "was": "KC_A", "now": "KC_F9"}]);
    assert_eq!(left(json!({"changes": more, "saved": changes})), new);
    // the same colour in other words changes nothing
    assert_eq!(left(json!({"edit": set("_NAV", "led", "CORAL")})), json!([]));
}

/// The kinds of layer: the lowest, one that a key turns on, and an app's.
const KINDS: [&str; 3] = ["_QWERTY", "_NAV", "Drift"];

fn setup(machine: &Machine, id: &str) -> Value {
    machine.ok(json!({"do": "setup", "board": id}))["setup"].take()
}

fn layer_of<'a>(setup: &'a Value, name: &str) -> &'a Value {
    setup["layers"].as_array().unwrap().iter().find(|layer| layer["name"] == name).unwrap()
}

/// Saves the changes, and sees that the keyboard has them as they were and that nothing's left to save.
fn save_all(machine: &Machine, id: &str, changes: &Value) {
    machine.ok(json!({"do": "save", "board": id, "changes": changes}));
    assert_eq!(look(machine, id, json!({"changes": changes}))["changes"], json!([]));
    let after = setup(machine, id);
    for change in changes.as_array().unwrap() {
        if let Some(name) = change["keycode"].as_str() {
            assert_eq!(after["keycodes"][name], change["now"], "{change}");
            continue;
        }
        let layer = layer_of(&after, change["layer"].as_str().unwrap());
        let field = change["field"].as_str().unwrap();
        let there = match change["part"].as_str() {
            Some(part) => &layer["parts"][part][field],
            None if field == "when" => &layer["when"],
            None => &layer["settings"][field],
        };
        assert_eq!(*there, change["now"], "{change}");
    }
}

fn all(of: &Value, what: &str) -> Vec<Value> {
    of[what].as_array().unwrap().clone()
}

pub fn fields(page: &Value) -> Vec<Value> {
    let editor = if page["editor"].is_null() { &page["keycode"]["editor"] } else { &page["editor"] };
    let tabs = all(editor, "sections").into_iter().flat_map(|section| all(&section, "tabs"));
    tabs.flat_map(|tab| all(&tab, "fields")).collect()
}

/// A value that fits a row, or null if it has none that can be set.
pub fn sample(input: &Value) -> Value {
    match input["type"].as_str().unwrap() {
        "keycode" => json!("KC_F9"),
        "led" => json!("GOLD"),
        "colour" => json!([12, 200]),
        "animation" => json!("SLOW"),
        "haptic" => json!("SHARP_CLICK_60"),
        "choice" => input["options"].as_array().unwrap().last().unwrap()["value"].clone(),
        "choices" => json!([input["options"][1]["value"]]),
        "number" => json!(input["least"].as_u64().unwrap() + input["step"].as_u64().unwrap()),
        "text" => json!("abc"),
        "lines" => json!("Dear all,\n\tthis is \"it\"~"),
        "mods" => json!([input["right"][0]["value"], input["right"][2]["value"]]),
        "steps" => json!([{"down": "KC_LSFT"}, {"tap": "KC_A"}, {"wait": 50}, {"text": "abc"}, {"up": "KC_LSFT"}]),
        "matches" => json!([{"domain": "example.com"}]),
        "address" => json!("https://example.com/keys"),
        "name" | "fixed" => Value::Null,
        other => panic!("there's no value for {other}"),
    }
}

#[test]
fn every_kind_of_keycode_gets_to_the_keyboard_with_all_its_rows() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    // a new one is open at once, by a name that the service has made
    let new = look(&machine, &id, json!({"edit": {"do": "new", "typed": "sign off"}}));
    assert_eq!((&new["keycode"]["name"], &new["changes"][0]["keycode"]), (&json!("SIGN_OFF"), &json!("SIGN_OFF")));
    let kinds = all(&all(&fields(&new)[0], "rows")[1]["input"], "options");
    let kinds: Vec<_> = kinds.iter().map(|kind| kind["value"].as_str().unwrap()).collect();
    assert_eq!(kinds.len(), 9);
    let name_of = |kind: &str| format!("NEW_{}", kind.to_uppercase());
    let edit =
        |changes: &Value, edit: Value| look(&machine, &id, json!({"changes": changes, "edit": edit}))["changes"].take();
    let mut changes = json!([]);
    for (number, kind) in kinds.iter().enumerate() {
        let at = json!({"keycode": name_of(kind)});
        changes = edit(&changes, json!({"do": "add", "at": at, "kind": kind}));
        let field = fields(&look(&machine, &id, json!({"keycode": name_of(kind), "changes": changes}))).swap_remove(0);
        assert_eq!(field["at"], at);
        let rows = all(&field, "rows");
        assert_eq!(rows[1]["now"], *kind);
        for row in rows.iter().filter(|row| row["title"] != "Type" && !sample(&row["input"]).is_null()) {
            changes = edit(&changes, json!({"do": "set", "at": at, "path": row["path"], "now": sample(&row["input"])}));
        }
        // and on a key of every kind of layer
        for layer in KINDS {
            let key = json!({"layer": layer, "part": format!("R_R{}_C2", 1 + number % 4), "field": "key"});
            changes = edit(&changes, json!({"do": "set", "at": key, "now": name_of(kind)}));
        }
    }
    let page = look(&machine, &id, json!({"changes": changes}));
    assert_eq!(page["problems"], json!([]));
    save_all(&machine, &id, &changes);

    // the same keyboard after a restart of its own
    let on_it = |name: &str| look(&machine, &id, json!({"keycode": name}))["keycode"]["editor"].take();
    assert_eq!(on_it("NEW_TEXT")["words"], "abc");
    let one = json!({"do": "rename", "at": {"keycode": "NEW_COMBO"}, "to": "HYPER_F9"});
    let changes = edit(&json!([]), one);
    save_all(&machine, &id, &changes);
    assert!(on_it("NEW_COMBO").is_null());
    let uses = on_it("HYPER_F9")["uses"].clone();
    let remove = on_it("HYPER_F9")["remove"]["edit"].take();
    let changes = edit(&json!([]), remove);
    save_all(&machine, &id, &changes);
    assert!(on_it("HYPER_F9").is_null());
    assert!(!setup(&machine, &id).to_string().contains("HYPER_F9"), "{uses}");
}

#[test]
fn every_row_of_every_editor_gets_to_the_keyboard_on_every_kind_of_layer() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let slow = json!({"animation": "SLOW", "was": null, "now": {"effect": "breathe", "period": 3000}});
    machine.ok(json!({"do": "save", "board": id, "changes": [slow]}));
    let parts = ["L_R2_C2", "R_THUMB_1", "L_PADDLE_1", "R_DPAD_UP", "L_DPAD_PRESS", "L_TOP_LOWER", "R_RING"];
    let parts = parts.into_iter().chain(["L_PANEL_LOGO", "R_PANEL_SURROUND", "PEDAL_L_TOE", "PEDAL_R_RIGHT"]);
    let parts = parts.map(|part| json!({"part": part}));
    let opens: Vec<_> =
        [json!("layer"), json!({"ball": "left"}), json!({"ball": "right"})].into_iter().chain(parts).collect();
    for layer in KINDS {
        let (mut changes, mut rows) = (json!([]), 0);
        for open in &opens {
            // an animation has the rest of its rows once it's set
            for _ in 0..2 {
                let page = look(&machine, &id, json!({"layer": layer, "open": open, "changes": changes}));
                for field in fields(&page).iter().filter(|field| field["cannot"].is_null()) {
                    for row in all(field, "rows") {
                        let now = sample(&row["input"]);
                        if now.is_null() || row["own"] == now {
                            continue;
                        }
                        let edit = json!({"do": "set", "at": field["at"], "path": row["path"], "now": now});
                        changes =
                            look(&machine, &id, json!({"layer": layer, "changes": changes, "edit": edit}))["changes"]
                                .take();
                        rows += 1;
                    }
                }
            }
        }
        assert!(rows > 70, "only {rows} rows on {layer}");
        save_all(&machine, &id, &changes);
    }
}

#[test]
fn every_choice_gets_to_the_keyboard_on_every_kind_of_layer() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let about = machine.ok(json!({"do": "about", "board": id}));
    let inner = |list: &str, inner: &str, value: &str| -> Vec<Value> {
        let groups = about[list].as_array().unwrap().iter();
        groups.flat_map(|group| group[inner].as_array().unwrap()).map(|one| one[value].clone()).collect()
    };
    // what goes in a name's hole
    let filled = |name: Value| {
        let name = name.as_str().unwrap();
        json!(name.replace('…', if name.starts_with("LM(") { "MOD_LSFT" } else { "KC_A" }))
    };
    let keycodes: Vec<_> = inner("keycodes", "codes", "name").into_iter().map(filled).collect();
    let colours: Vec<_> = about["colours"].as_array().unwrap().iter().map(|colour| colour["value"].clone()).collect();
    let effect = |effect: Value| json!({"effect": effect});
    let haptics: Vec<_> = inner("haptics", "effects", "value").into_iter().map(effect).collect();
    // the last three rows of keys. The first has the only way to the bootloader, and a save has to leave that
    let rows = ["L", "R"].into_iter().flat_map(|half| (2..=4).map(move |row| format!("{half}_R{row}")));
    let keys: Vec<_> = rows.flat_map(|row| (1..=6).map(move |column| format!("{row}_C{column}"))).collect();
    for (field, choices) in [("key", keycodes), ("led", colours), ("haptic", haptics)] {
        assert!(choices.len() > 20);
        for some in choices.chunks(keys.len()) {
            let setup = setup(&machine, &id);
            let change = |(layer, (part, now)): (&str, (&String, &Value))| {
                let was = &layer_of(&setup, layer)["parts"][part][field];
                json!({"layer": layer, "part": part, "field": field, "was": was, "now": now})
            };
            let on = |layer| std::iter::repeat(layer).zip(keys.iter().zip(some));
            let changes: Vec<_> = KINDS.into_iter().flat_map(on).map(change).collect();
            // in the words that the keyboard's files have for them
            save_all(&machine, &id, &look(&machine, &id, json!({"changes": changes}))["changes"]);
        }
    }
}

#[test]
fn edits_go_on_while_the_keyboard_is_unplugged() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let at = json!({"layer": "_NAV", "part": "R_R1_C4", "field": "key"});
    let before = look(&machine, &id, json!({}));
    bench.unplug(keyboard, Power::Goes);
    wait_until("it's gone", || machine.board(&id).is_null());

    assert_eq!(look(&machine, &id, json!({})), before);
    let edited = look(&machine, &id, json!({"edit": {"do": "set", "at": at, "now": "KC_F9"}}));
    assert_eq!(edited["parts"]["R_R1_C4"]["caps"][0]["text"], "F9");
    let save = json!({"do": "save", "board": id, "changes": edited["changes"]});
    assert_eq!(machine.ask(save.clone())["error"], "it isn't plugged in");

    machine.plug(&bench, keyboard);
    machine.ok(save);
    assert_eq!(look(&machine, &id, json!({}))["parts"]["R_R1_C4"]["caps"][0]["text"], "F9");
}

#[test]
fn a_problem_says_where_it_is() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let at = json!({"layer": "_NAV", "part": "R_R1_C4", "field": "key"});
    let page = look(&machine, &id, json!({"edit": {"do": "set", "at": at, "now": "KC_NOPE"}}));
    assert_eq!(page["problems"][0]["at"], at);
    assert_eq!(page["problems"][0]["why"], "there's no keycode KC_NOPE");
    assert_eq!(page["parts"]["R_R1_C4"]["hasProblem"], true);
    // neither the window nor the command line can save that
    for what in ["check", "save"] {
        let refused = machine.ask(json!({"do": what, "board": id, "changes": page["changes"]}));
        assert_eq!(refused["refused"], json!([{"at": at, "why": "there's no keycode KC_NOPE"}]));
    }
    // a copy leaves it out, and says so
    let when = json!({"match": [{"bundleId": "com.example.draw"}]});
    let copy = json!({"do": "add", "at": {"layer": "Draw"}, "when": when, "like": "_NAV"});
    let copied = look(&machine, &id, json!({"changes": page["changes"], "edit": copy, "layer": "Draw"}));
    assert_eq!(copied["leftOut"].as_array().map(Vec::len), Some(1), "{}", copied["leftOut"]);
    assert!(copied["leftOut"][0].as_str().unwrap().ends_with("there's no keycode KC_NOPE"));
    assert_eq!(copied["parts"]["R_R1_C4"]["hasProblem"], false);
    assert_eq!((&copied["problems"][0]["at"], copied["problems"].as_array().unwrap().len()), (&at, 1));
    let wrong = machine.ask(json!({"do": "look", "board": id, "edit": {"do": "fly", "at": at}}));
    assert_eq!(wrong["error"], "there's no way to fly a change");
    let nowhere = machine.ask(json!({"do": "look", "board": id, "open": {"part": "X"}}));
    assert_eq!(nowhere["error"], "there's no X");
}

#[test]
fn keycodes_that_are_typed_or_pressed() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let ask = |more: Value| {
        let mut request = json!({"do": "keycode", "board": id});
        request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        machine.ask(request)
    };
    let c = json!({"name": "LGUI(KC_C)", "cap": "⌘C", "title": "⌘ C", "number": 0x0806, "note": null});
    assert_eq!(ask(json!({"key": "KeyC", "held": ["command"]}))["ok"], c);
    assert_eq!(ask(json!({"text": " LGUI(KC_C) "}))["ok"], c);
    assert_eq!(ask(json!({"text": "KC_NOPE"}))["error"], "there's no keycode KC_NOPE");
    let about = machine.ok(json!({"do": "about", "board": id}));
    assert!(about["keycodes"].as_array().unwrap().len() > 10 && about["haptics"][0]["effects"][0]["value"] == "OFF");
}

#[test]
fn a_haptic_can_be_felt() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    machine.ok(json!({"do": "play", "board": id, "effect": "STRONG_CLICK_60", "half": "right"}));
    wait_until("it plays", || bench.keyboard(keyboard, |keyboard| keyboard.played()) == Some((2, 1)));
    machine.ok(json!({"do": "play", "board": id, "effect": "OFF"}));
    wait_until("it's off", || bench.keyboard(keyboard, |keyboard| keyboard.played()) == Some((0, 2)));
    let none = machine.ask(json!({"do": "play", "board": id, "effect": "BANG"}));
    assert_eq!(none["error"], "BANG isn't OFF or one of the haptic effects");
}

#[test]
fn what_the_app_notes_is_in_the_log() {
    let (bench, _) = bench();
    let machine = Machine::new(&bench);
    machine.ok(json!({"do": "note", "text": "a page's error"}));
    let line = machine.log().into_iter().find(|line| line["text"] == "the app: a page's error").unwrap();
    assert_eq!(line["level"], "error");
    machine.ok(json!({"do": "note", "level": "info", "text": "updated"}));
    let line = machine.log().into_iter().find(|line| line["text"] == "the app: updated").unwrap();
    assert_eq!(line["level"], "info");
}

#[test]
fn the_apps_that_were_in_front() {
    let (bench, _) = bench();
    let machine = Machine::new(&bench);
    let app = |name: &str| App { bundle_id: Some(format!("com.example.{name}")), name: Some(name.into()) };
    let front = |name: &str| {
        machine.service.as_ref().unwrap().front(app(name), Instant::now());
        wait_until("it's in front", || machine.status()["front"]["name"] == name);
    };
    ["atlas", "mail", "atlas"].into_iter().for_each(front);
    let recent = machine.ok(json!({"do": "recent"}))["recent"].take();
    let names: Vec<_> = recent.as_array().unwrap().iter().map(|app| app["name"].clone()).collect();
    assert_eq!(names[..2], [json!("atlas"), json!("mail")]);
    assert_eq!(names.iter().filter(|name| *name == "atlas").count(), 1);
}
