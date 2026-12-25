//! What can't go to a board is reported, and everything else still goes.

use model::*;
use wire::gaps::{MAX_ANIMATIONS, MAX_APP_ANIMATIONS, MAX_APP_ENTRIES, MAX_PEDAL_ANIMATIONS};
use wire::layers_bin::{Source, layers_bin, read_keycodes};
use wire::numbers::{Field, Given, Number};
use wire::push::push;

use crate::made_up::{Files, board, colour, keycode, names, send, setup};

/// Changes the setup, and runs something with it and the one from before.
fn with<T>(change: impl FnOnce(&mut Setup), run: impl FnOnce(Source, Source) -> T) -> T {
    let (names, board, factory, mut setup) = (names(), board(), setup(), setup());
    change(&mut setup);
    let [ours, factory] = [&setup, &factory].map(|setup| Lookup::new(setup, &names, &board, Os::MacOs));
    let [file, factory_file] = [&ours, &factory].map(|look| Files::new(look).layers);
    run(Source { file: &file, look: &ours }, Source { file: &factory_file, look: &factory })
}

/// What a layer sets on its board after a change, and what was reported.
fn sent(layer: &str, change: impl FnOnce(&mut Setup)) -> (Given, Vec<Problem>) {
    let (mut given, problems) =
        with(change, |ours, factory| send(ours, factory, ours.look.setup.layer(layer).unwrap()));
    given.retain(|field, number| *number != Number::unset(*field));
    (given, problems)
}

fn at(problems: &[Problem]) -> Vec<&Place> {
    problems.iter().map(|problem| &problem.at).collect()
}

fn parts(kind: PartKind) -> impl Iterator<Item = PartId> {
    PartId::all().filter(move |part| part.kind() == kind && part.fields().contains(&PartField::Led))
}

/// An animation that's different for each number.
fn glow(number: usize) -> PartValue {
    let tuning = Tuning { period: Some(1000 + number as u32), ..Default::default() };
    PartValue::Animation(PartAnimation { preset: "Glow".into(), tuning })
}

#[test]
fn more_animations_than_there_is_room_for() {
    // the pedals on a layer are as many as there's room for, so they need two
    for (layer, other, kind, room) in [
        ("_NAV", "_MOUSE", PartKind::Key, MAX_ANIMATIONS),
        ("_NAV", "_MOUSE", PartKind::Pedal, MAX_PEDAL_ANIMATIONS),
        ("Atlas", "Atlas", PartKind::Key, MAX_APP_ANIMATIONS),
    ] {
        let change = |setup: &mut Setup| {
            // one more than fits, and then the same ones again
            for (number, part) in parts(kind).take(room).enumerate() {
                setup.layer_mut(layer).unwrap().set(part, glow(number)).unwrap();
            }
            let more = parts(kind).skip(if layer == other { room } else { 0 }).zip([room, 0, 1]);
            for (part, number) in more {
                setup.layer_mut(other).unwrap().set(part, glow(number)).unwrap();
            }
        };
        let [first, second] = [layer, other].map(|layer| sent(layer, change));
        let went = |given: &Given| given.values().filter(|number| matches!(number, Number::Animation(Some(_)))).count();
        let all = if layer == other { went(&first.0) } else { went(&first.0) + went(&second.0) };
        assert_eq!(all, room + 2, "{layer} {kind:?}");
        assert_eq!(first.1, second.1);
        let [problem] = first.1.as_slice() else { panic!("{:?}", first.1) };
        assert_eq!(problem.why, format!("there's only room for {room} different animations"));
        let Place::Part(on, part, PartField::Animation) = &problem.at else { panic!("{problem}") };
        let given = if on == layer { &first.0 } else { &second.0 };
        assert!(!given.contains_key(&Field::Of(*part, PartField::Animation)), "{problem}");
    }
}

#[test]
fn more_on_an_app_layer_than_a_push_holds() {
    let everything = |setup: &mut Setup| {
        let layer = setup.layer_mut("Atlas").unwrap();
        for part in PartId::all() {
            for field in part.fields() {
                let click = HapticEffect("SHARP_CLICK_100".into());
                let led = || Led::Colour(colour("MOSS"));
                let value = match field {
                    PartField::Key => PartValue::Key(keycode("KC_A")),
                    PartField::Ccw => PartValue::Ccw(keycode("KC_B")),
                    PartField::Cw => PartValue::Cw(keycode("KC_C")),
                    PartField::Led => PartValue::Led(led()),
                    PartField::CcwLed => PartValue::CcwLed(led()),
                    PartField::CwLed => PartValue::CwLed(led()),
                    PartField::Animation => glow(part.index() % 8),
                    PartField::Turn => PartValue::Turn(Turn::Meter),
                    PartField::Haptic => PartValue::Haptic(KeyHaptic { effect: Some(click), when: None }),
                    PartField::CcwHaptic => PartValue::CcwHaptic(click),
                    PartField::CwHaptic => PartValue::CwHaptic(click),
                    PartField::Label => continue,
                };
                layer.set(part, value).unwrap();
            }
        }
        layer
            .settings
            .set(LayerValue::Haptic(LayerHaptic { keys: Some(HapticEffect("OFF".into())), ..Default::default() }));
        layer.settings.set(LayerValue::Animation(LayerAnimation {
            preset: "Glow".into(),
            tuning: Tuning { period: Some(1000), ..Default::default() },
            targets: None,
        }));
    };
    let (given, problems) = sent("Atlas", everything);
    with(everything, |ours, _| {
        let layer = ours.look.setup.layer("Atlas").unwrap();
        assert_eq!(push(ours.look, layer).made.entries.len(), MAX_APP_ENTRIES);
        // what went is right, and the animations that it uses went with it
        for (field, number) in &given {
            assert_eq!(Number::of(ours.look, layer, *field), Ok(*number), "{}", field.on("Atlas"));
        }
    });
    for own in [LayerField::Animation, LayerField::Haptic] {
        assert!(given.contains_key(&Field::Own(own)), "{own:?}");
    }
    let all: usize = PartId::all().map(|part| part.fields().iter().filter(|f| **f != PartField::Label).count()).sum();
    assert!(given.len() > 200 && given.len() < all + 2, "{}", given.len());
    let [problem] = problems.as_slice() else { panic!("{problems:?}") };
    assert_eq!(problem.at, Place::Layer("Atlas".into()));
    assert!(problem.why.starts_with("the keyboard takes 255 settings from an app layer, so "), "{problem}");
}

#[test]
fn more_keycodes_than_the_keyboard_can_hold() {
    let named = |does| NamedKeycode { does, on: Default::default(), led: None, detail: None };
    let change = |setup: &mut Setup| {
        for number in 0..64 {
            setup.keycodes.insert(format!("TEXT_{number:02}"), named(Does::Text(number.to_string())));
        }
        for number in 0..18 {
            let tap = keycode(&format!("KC_{}", (b'A' + number) as char));
            let does = Does::ModTap { mods: vec![Mod::Shift], tap, hold_mode: Some(HoldMode::Permissive) };
            setup.keycodes.insert(format!("SHIFT_{number:02}"), named(does));
        }
        for (part, key) in PartId::all().zip(["TEXT_62", "TEXT_63", "SHIFT_17"]) {
            setup.layer_mut("_NAV").unwrap().set(part, PartValue::Key(keycode(key))).unwrap();
        }
    };
    // HELLO is there already, so the last text has no room
    let (given, problems) = sent("_NAV", change);
    let [first, second, third] = [0, 1, 2].map(|at| PartId::new(PartKind::Key, at).unwrap());
    let last = |name: &str| Place::Keycode(name.into());
    let key = Place::Part("_NAV".into(), second, PartField::Key);
    assert_eq!(at(&problems), [&last("TEXT_63"), &key, &last("SHIFT_16"), &last("SHIFT_17")]);
    let keys: Vec<_> = given.keys().collect();
    assert_eq!(keys, [first, third].map(|part| Field::Of(part, PartField::Key)).iter().collect::<Vec<_>>());

    with(change, |ours, factory| {
        let file = layers_bin(ours, factory).made;
        let keycodes = read_keycodes(&file.keycodes, 1).unwrap();
        assert_eq!((keycodes.count, keycodes.entries.len(), keycodes.hold_modes.len()), (64, 63, 16));
    });
}

#[test]
fn a_name_that_nothing_has() {
    for layer in ["_QWERTY", "Atlas"] {
        let [key, encoder, pedal] =
            [PartKind::Key, PartKind::Encoder, PartKind::Pedal].map(|kind| PartId::new(kind, 0).unwrap());
        let (given, problems) = sent(layer, |setup| {
            let layer = setup.layer_mut(layer).unwrap();
            let values = [
                (key, PartValue::Key(keycode("KC_NOPE"))),
                (key, PartValue::Led(Led::Colour(colour("MOSS")))),
                (key, PartValue::Animation(PartAnimation { preset: "Glum".into(), tuning: Tuning::default() })),
                (key, PartValue::Haptic(KeyHaptic { effect: Some(HapticEffect("BANG".into())), when: None })),
                (encoder, PartValue::Ccw(keycode("LT(_NOWHERE, KC_A)"))),
                (encoder, PartValue::Cw(keycode("KC_A"))),
                (pedal, PartValue::Led(Led::Colour(colour("MUD")))),
                (pedal, PartValue::Key(keycode("KC_B"))),
            ];
            values.into_iter().for_each(|(part, value)| layer.set(part, value).unwrap());
            layer.settings.set(LayerValue::Colour(colour("MUD")));
        });
        let good = [(key, PartField::Led), (encoder, PartField::Cw), (pedal, PartField::Key)];
        let mut wanted: Vec<_> = good.map(|(part, field)| Field::Of(part, field)).into();
        if layer == "Atlas" {
            wanted.insert(0, Field::Own(LayerField::Label)); // it's always in a push
        }
        assert_eq!(given.into_keys().collect::<Vec<_>>(), wanted, "{layer}");
        let mut why: Vec<_> = problems.iter().map(Problem::to_string).collect();
        why.sort();
        assert_eq!(
            why,
            [
                "L_R1_C1 animation: there's no animation Glum",
                "L_R1_C1 haptic: BANG isn't OFF or one of the haptic effects",
                "L_R1_C1 key: there's no keycode KC_NOPE",
                "L_TOP_LOWER ccw: there's no layer _NOWHERE (in LT(_NOWHERE, KC_A))",
                "PEDAL_L_LEFT led: there's no colour MUD",
                "colour: there's no colour MUD",
            ]
            .map(|text| format!("layer {layer}, {text}")),
        );
    }
}

#[test]
fn a_layer_that_only_one_side_has() {
    let key = PartId::new(PartKind::Key, 0).unwrap();
    let (given, problems) = sent("_NAV", |setup| {
        setup.layers.retain(|layer| layer.name != "_MOUSE");
        setup.layers.push(Layer::new("_GAMES", When::Key));
        setup.layer_mut("_NAV").unwrap().set(key, PartValue::Key(keycode("KC_A"))).unwrap();
    });
    assert_eq!(given.into_keys().collect::<Vec<_>>(), [Field::Of(key, PartField::Key)]);
    let why: Vec<_> = problems.iter().map(Problem::to_string).collect();
    assert_eq!(
        why,
        [
            "layer _GAMES: the keyboard has no such layer: its layers are part of its firmware",
            "layer _MOUSE: the keyboard has it and this setup doesn't, so it stays as its firmware has it",
        ]
    );
}
