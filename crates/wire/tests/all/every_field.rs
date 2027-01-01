//! Every field on every kind of layer, the way an edit goes: it's set, written to the keyboard's files, read back, and
//! sent to the boards. It arrives, or the gaps table says why it doesn't. A new field, or a new kind of layer, doesn't
//! compile here until it has something to test it with.

use std::collections::BTreeSet;

use model::*;
use wire::gaps::{GAPS, Of, gap};
use wire::layers_bin::Source;
use wire::numbers::{Field, Given, LedNumber, Number};

use crate::made_up::{Files, boards, colour, keycode, names, send, setup, when};

/// What a part's field is tried with: every kind of thing that it can be.
fn part_values(part: PartId, field: PartField) -> Vec<PartValue> {
    let mut keycodes = ["KC_A", "LT(_NAV, KC_SPC)", "NEXT_TAB", "COPY", "HELLO", "FLIP"].map(keycode).to_vec();
    if part.kind() == PartKind::Pedal {
        keycodes.push(keycode("PD_NEXT"));
    }
    let numbers = [Hs(12, 200), Hs(12, 0), Hs(0, 0), Hs(255, 0), Hs(255, 255), Hs(254, 255)].map(Colour::Hs);
    let colours = ["MOSS", "Turquoise", "WHITE", "BLACK"].map(colour).into_iter().chain(numbers).map(Led::Colour);
    let leds: Vec<_> = [Led::Off, Led::Base].into_iter().chain(colours).collect();
    let tuned = Tuning {
        period: Some(900),
        depth: Some(30),
        colour: Some(colour("MOSS")),
        colour2: Some(Colour::Hs(Hs(1, 2))),
        stagger: Some(true),
        ..Default::default()
    };
    let animations = [Tuning::default(), tuned].map(|tuning| PartAnimation { preset: "Glow".into(), tuning });
    let effects = [HapticEffect::OFF, "SHARP_CLICK_100"].map(|name| HapticEffect(name.into()));
    let [_, click] = effects.clone();
    let key_haptics = [
        KeyHaptic { effect: Some(click.clone()), when: None },
        KeyHaptic { effect: None, when: Some(HapticWhen::Press) },
        KeyHaptic { effect: Some(click), when: Some(HapticWhen::Release) },
    ];
    match field {
        PartField::Key => keycodes.into_iter().map(PartValue::Key).collect(),
        PartField::Ccw => keycodes.into_iter().map(PartValue::Ccw).collect(),
        PartField::Cw => keycodes.into_iter().map(PartValue::Cw).collect(),
        PartField::Led => leds.into_iter().map(PartValue::Led).collect(),
        PartField::CcwLed => leds.into_iter().map(PartValue::CcwLed).collect(),
        PartField::CwLed => leds.into_iter().map(PartValue::CwLed).collect(),
        PartField::Animation => {
            let bright = Tuning {
                brightness: Some(7),
                dim: Some(0),
                colour2: Some(colour("MOSS")),
                colour3: Some(colour("MOSS")),
                ..Default::default()
            };
            let one = Tuning {
                rest: Some(Rest::Colour),
                rest_colour: Some(RestColour::Colour(colour("MOSS"))),
                rest_brightness: Some(0),
                ..Default::default()
            };
            let off = Tuning {
                rest: Some(Rest::Colour),
                rest_colour: Some(RestColour::Off),
                rest_brightness: Some(7),
                ..Default::default()
            };
            let volumes = [Tuning::default(), bright, one, off];
            let volumes = volumes.map(|tuning| PartAnimation { preset: VOLUME.into(), tuning }).into_iter();
            let volumes = volumes.filter(|_| part.kind() == PartKind::Encoder);
            animations.into_iter().chain(volumes).map(PartValue::Animation).collect()
        }
        PartField::Turn => Turn::ALL.map(|(_, turn)| PartValue::Turn(turn)).into(),
        PartField::Haptic => key_haptics.map(PartValue::Haptic).into(),
        PartField::CcwHaptic => effects.map(PartValue::CcwHaptic).into(),
        PartField::CwHaptic => effects.map(PartValue::CwHaptic).into(),
        PartField::Label => vec![PartValue::Label("volume".into())],
    }
}

fn layer_values(field: LayerField) -> Vec<LayerValue> {
    let animation = |targets: Option<Vec<Target>>| LayerAnimation {
        preset: "Glow".into(),
        tuning: Tuning { depth: Some(10), ..Default::default() },
        targets,
    };
    let targets = [None, Some(vec![Target::Fin]), Some(vec![Target::Wled]), Some(vec![Target::Leds, Target::Wled])];
    let ball = Ball {
        mode: Some(BallMode::Scroll),
        cpi: Some(800),
        // only some firmware has it: `a_speed_for_scrolling`
        scroll_cpi: None,
        divisor: Some(3),
        invert_x: Some(true),
        invert_y: Some(false),
        swap_xy: Some(true),
    };
    let automouse = Automouse { on: Some(false), timeout: Some(650) };
    let trackballs = [
        Trackball { right: Ball { invert_x: None, ..ball.clone() }, left: ball, automouse },
        Trackball { left: Ball { mode: Some(BallMode::Pointer), ..Default::default() }, ..Default::default() },
    ];
    let click = || Some(HapticEffect("SHARP_CLICK_100".into()));
    let off = Some(HapticEffect(HapticEffect::OFF.into()));
    let haptics = [
        LayerHaptic { ring: click(), upper: off, lower: click(), keys: click(), when: Some(HapticWhen::Both) },
        LayerHaptic { keys: click(), ..Default::default() },
    ];
    match field {
        LayerField::Label => ["Hi", "eight ch", ""].map(|text| LayerValue::Label(text.into())).into(),
        LayerField::Colour => {
            [colour("MOSS"), colour("WHITE"), Colour::Hs(Hs(255, 255))].map(LayerValue::Colour).into()
        }
        LayerField::Animation => targets.map(|targets| LayerValue::Animation(animation(targets))).into(),
        LayerField::Trackball => trackballs.map(LayerValue::Trackball).into(),
        LayerField::Haptic => haptics.map(LayerValue::Haptic).into(),
    }
}

/// Without saturation, every hue is the same white. And the files have two reds as the ones next to them.
fn shown(number: Number) -> Number {
    let shown = |hs| match hs {
        Hs(_, 0) => Hs(0, 0),
        Hs(255, 255) => Hs(0, 255),
        Hs(254, 255) => Hs(253, 255),
        other => other,
    };
    match number {
        Number::Led(LedNumber::Colour(hs)) => Number::Led(LedNumber::Colour(shown(hs))),
        Number::Colour(Some(hs)) => Number::Colour(Some(shown(hs))),
        other => other,
    }
}

#[derive(Clone, Debug)]
enum Value {
    Own(LayerValue),
    Of(PartId, PartValue),
}

fn values(field: Field) -> Vec<Value> {
    match field {
        Field::Own(own) => layer_values(own).into_iter().map(Value::Own).collect(),
        Field::Of(part, of) => part_values(part, of).into_iter().map(|value| Value::Of(part, value)).collect(),
    }
}

/// What a field is tried with in this round: another value than its neighbours', so that a mix-up shows.
fn value(field: Field, round: usize) -> Value {
    let (values, at) = (values(field), if let Field::Of(part, of) = field { part.index() + of as usize } else { 0 });
    values[(round + at) % values.len()].clone()
}

fn every_field_on(name: &str) {
    boards().into_iter().for_each(|board| every_field_with(board, name));
}

fn every_field_with(board: Board, name: &str) {
    let (names, untouched) = (names(), setup());
    fn look<'a>(setup: &'a Setup, names: &'a Names, board: &'a Board) -> Lookup<'a> {
        Lookup::new(setup, names, board, Os::MacOs)
    }
    let factory = look(&untouched, &names, &board);
    let (factory_files, mut hit) = (Files::new(&factory), BTreeSet::new());
    let rounds = Field::all().map(|field| values(field).len()).max().unwrap();
    // half of the parts at a time, as an app layer can't have all of it at once
    for (round, half) in (0..rounds).flat_map(|round| [(round, 0), (round, 1)]) {
        let is_in = |field: &Field| !matches!(field, Field::Of(part, _) if part.index() % 2 != half);
        let values: Vec<_> = Field::all().filter(is_in).map(|field| (field, value(field, round))).collect();
        let mut setup = setup();
        let layer = setup.layer_mut(name).unwrap();
        for (_, value) in values.iter().cloned() {
            match value {
                Value::Own(value) => layer.settings.set(value),
                Value::Of(part, value) => layer.set(part, value).unwrap(),
            }
        }
        let (edited, layer) = (look(&setup, &names, &board), setup.layer(name).unwrap());
        let mut files = factory_files.clone();
        let saved = files.save(&edited);
        let (saved, saved_layer) = (look(&saved, &names, &board), saved.layer(name).unwrap());
        let ours = Source { file: &files.layers, look: &saved };
        let (mut given, problems) = send(ours, Source { file: &factory_files.layers, look: &factory }, saved_layer);

        let mut stopped = BTreeSet::new();
        for (field, value) in values {
            let what = format!("{}: {value:?}", field.on(name));
            let wanted = Number::of(&edited, layer, field).map(shown);
            let given = given.remove(&field).map_or(Number::unset(field), shown);
            let gap = match &value {
                Value::Own(_) => None,
                Value::Of(part, value) => gap(&edited, &layer.when, *part, value),
            };
            hit.extend(gap.map(|gap| gap.what));
            match gap.map(|gap| gap.of) {
                None => assert_eq!(Ok(given), wanted, "{what}"),
                Some(Of::Changed(_)) => assert_ne!(Ok(given), wanted, "{what}: that's no gap"),
                Some(Of::Stopped(_)) => {
                    assert_eq!(given, Number::unset(field), "{what}: it was sent");
                    assert!(wanted.is_err(), "{what}: nothing stops it");
                    stopped.insert(field.on(name));
                }
                Some(Of::Other) => unreachable!("it isn't about a value"),
            }
        }
        // nothing else has been set, and nothing else is said to be wrong
        given.retain(|field, number| *number != Number::unset(*field));
        assert_eq!(given, Given::new());
        for problem in problems {
            assert!(stopped.contains(&problem.at), "{problem}");
        }
    }
    let about_values = GAPS.iter().filter(|gap| gap.is_on(&board, &when(name)) && !matches!(gap.of, Of::Other));
    assert_eq!(hit, about_values.map(|gap| gap.what).collect(), "a gap that nothing here runs into");
}

#[test]
fn every_field_on_the_bottom_layer() {
    every_field_on("_QWERTY");
}

#[test]
fn every_field_on_the_trackballs_layer() {
    every_field_on("_MOUSE");
}

#[test]
fn every_field_on_a_layer_that_a_key_turns_on() {
    every_field_on("_NAV");
}

#[test]
fn every_field_on_an_app_layer() {
    every_field_on("Atlas");
}

#[test]
fn a_speed_for_scrolling_on_every_layer() {
    let (names, factory) = (names(), setup());
    let field = Field::Own(LayerField::Trackball);
    for (board, name) in boards().into_iter().flat_map(|board| NAMES.map(|name| (board.clone(), name))) {
        let mut edited = setup();
        let left = Ball { cpi: Some(400), scroll_cpi: Some(300), ..Default::default() };
        let own = Trackball { left, ..Default::default() };
        edited.layer_mut(name).unwrap().settings.set(LayerValue::Trackball(own));
        let look = |setup| Lookup::new(setup, &names, &board, Os::MacOs);
        let layer = edited.layer(name).unwrap();
        let wanted = Number::of(&look(&edited), layer, field);
        if !board.has_scroll_speed {
            let why = wanted.unwrap_err();
            assert!(why.ends_with("the keyboard can do it from firmware 6.15 on"), "{why}");
            continue;
        }
        let (before, mut files) = (Files::new(&look(&factory)), Files::new(&look(&factory)));
        files.save(&look(&edited));
        let ours = Source { file: &files.layers, look: &look(&edited) };
        let (mut given, problems) = send(ours, Source { file: &before.layers, look: &look(&factory) }, layer);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(given.remove(&field), wanted.ok(), "{name}");
    }
}
const NAMES: [&str; 4] = ["_QWERTY", "_MOUSE", "_NAV", "Atlas"];
