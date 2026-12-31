//! The keyboard's own settings, which count wherever no layer and no keycode says otherwise, and where WLED is.

use model::{HoldMode, KeyboardField, KeyboardSettings, MOTORS, MotorKind, Place};
use serde_json::{Value, json};
use wire::files::{haptic_motor, keyboard_json};

use crate::editor::{
    Choice, Editor, Field, Input, Section, Shape, Tab, View, haptic_shapes, options, plain, shape, yes_or_no,
};

/// What it's called where nothing around it says what it is.
pub fn title(field: KeyboardField) -> &'static str {
    match field {
        KeyboardField::HoldMode => "Keyboard, a key counts as held",
        KeyboardField::Term => "Keyboard, held after",
        KeyboardField::OneShot => "Keyboard, one-shot keys wait",
        KeyboardField::RightCpi => "Keyboard, moving the pointer",
        KeyboardField::LeftCpi => "Keyboard, scrolling with the left trackball",
        KeyboardField::DragCpi => "Keyboard, scrolling with the right trackball",
        KeyboardField::RecordMotion => "Keyboard, record trackball motion",
        KeyboardField::Haptic => "Keyboard, haptics",
        KeyboardField::HapticMotor => "Keyboard, haptic motors",
        KeyboardField::Wled => "WLED's address",
    }
}

/// The same among the others.
fn short_title(field: KeyboardField) -> &'static str {
    match field {
        KeyboardField::HoldMode => "Counts as held",
        KeyboardField::Term => "Held after",
        KeyboardField::OneShot => "One-shot keys wait",
        KeyboardField::RightCpi => "Moving the pointer",
        KeyboardField::LeftCpi => "Scrolling with the left one",
        KeyboardField::DragCpi => "Scrolling with the right one",
        KeyboardField::RecordMotion => "Record trackball motion",
        KeyboardField::Haptic => "",
        KeyboardField::HapticMotor => "Motors",
        KeyboardField::Wled => "Address",
    }
}

/// How a key that's one thing tapped and another held can tell which it was.
pub fn hold_modes() -> Vec<Choice> {
    options(&HoldMode::ALL, &["after its time", "also with another key tapped meanwhile"])
}

const KINDS: [&str; 2] = ["LRA", "ERM"];
/// The motors on the list, in its order.
const MOTOR_TITLES: [&str; MOTORS.len()] = ["Vybronics VG0832012 (LRA)", "10 mm coin, 3 V (ERM)"];
const MOTOR: &str = "motor";

/// Which motors, then their values if the firmware can be set to those.
fn motor_shapes(value: &Value) -> Vec<Shape> {
    let motor = haptic_motor(value).ok().flatten();
    let kinds = options(&MotorKind::ALL, &KINDS);
    let Some(motor) = motor.filter(|motor| motor.drive.is_some()) else {
        return vec![shape(&[MOTOR], "", Input::Choice { options: kinds }, "")];
    };
    let mut all: Vec<_> = MOTORS
        .iter()
        .zip(MOTOR_TITLES)
        .map(|(motor, title)| Choice { value: json!(motor.name), title: title.into() })
        .collect();
    // it's only there once something is changed: there's nothing to it without that
    let own = kinds.into_iter().find(|kind| value[MOTOR] == kind.value);
    all.extend(own.map(|kind| Choice { title: format!("Custom {}", kind.title), ..kind }));
    let kind_name = MotorKind::ALL[motor.kind as usize].0;
    let name = motor.known().map_or(kind_name, |known| known.name);
    let number = |i: usize, unit| {
        let knob = motor.kind.knobs()[i];
        Input::Number { least: knob.least, most: knob.most, step: knob.step as u32, unit }
    };
    let choice = |i: usize, titles: &[&str]| {
        let values = motor.kind.knobs()[i].least..;
        let options = values.zip(titles).map(|(value, title)| Choice { value: json!(value), title: (*title).into() });
        Input::Choice { options: options.collect() }
    };
    let values = match motor.kind {
        MotorKind::Lra => vec![
            ("Voltage", number(0, "mV")),
            ("Peak voltage", number(1, "mV")),
            ("Resonance", number(2, "Hz")),
            ("Brakes", choice(3, &["1×", "2×", "3×", "4×", "6×", "8×", "16×", "not at all"])),
            ("Corrects itself", choice(4, &["gently", "medium", "strongly", "very strongly"])),
        ],
        MotorKind::Erm => vec![
            ("Voltage", number(0, "mV")),
            ("Spins up in", choice(1, &["40 to 60 ms", "60 to 80 ms", "100 to 140 ms", "over 140 ms"])),
            ("Longer push at the start", number(2, "ms")),
            ("Longer braking", number(3, "ms")),
        ],
    };
    let knobs = motor.kind.knobs().iter().zip(values);
    let values = knobs.map(|(knob, (title, input))| shape(&[name, knob.name], title, input, ""));
    [shape(&[MOTOR], "Motor", Input::Choice { options: all }, "")].into_iter().chain(values).collect()
}

/// `value` is what it's set to, which decides what there is to set for the motors.
pub fn shapes(field: KeyboardField, value: &Value) -> Vec<Shape> {
    // the slider goes in steps that a hand can hit
    let number = |step, unit| {
        let range = field.range().expect("it's a number");
        Input::Number { least: range.least as i32, most: range.most as i32, step, unit }
    };
    let input = match field {
        KeyboardField::HoldMode => Input::Choice { options: hold_modes() },
        KeyboardField::Term => number(5, "ms"),
        KeyboardField::OneShot => number(50, "ms"),
        KeyboardField::RightCpi | KeyboardField::LeftCpi | KeyboardField::DragCpi => number(100, "CPI"),
        KeyboardField::RecordMotion => yes_or_no(),
        KeyboardField::Haptic => return haptic_shapes(),
        KeyboardField::HapticMotor => return motor_shapes(value),
        KeyboardField::Wled => Input::Wled,
    };
    vec![shape(&[], "", input, "")]
}

impl View<'_> {
    fn setting(&self, field: KeyboardField) -> Field {
        let of = |settings: &KeyboardSettings| keyboard_json(settings)[field.name()].take();
        let own = of(&self.stack.look.setup.keyboard);
        let own_is_null = own.is_null();
        let shapes = shapes(field, &own);
        let feel = (field == KeyboardField::HapticMotor && shapes.len() > 1).then(|| own.clone());
        let sources = [(own, String::new()), (of(&KeyboardSettings::built_in()), "the firmware".into())];
        let mut rows = self.rows(shapes, &sources);
        // it always says all of it, so there's nothing to clear
        if field.stays() {
            rows.iter_mut().for_each(|row| row.clear = None);
        }
        // the keyboard's config screen can write down what's built in, too
        let is_changed = rows.iter().any(|row| {
            let built_in = row.path.iter().fold(&sources[1].0, |value, name| &value[name.as_str()]);
            !row.own.is_null() && row.own != *built_in
        });
        let cannot = match () {
            () if field.needs_restart() && !self.has_settings => {
                Some("The keyboard hasn't said what it's set to.".into())
            }
            () if field == KeyboardField::HapticMotor && own_is_null => {
                Some("Its firmware is for LRA motors only. From 5.50 on it can be set to ERM ones.".into())
            }
            () if field == KeyboardField::RecordMotion && own_is_null => {
                Some("Its firmware can't. It can from 6.6 on, on both halves.".into())
            }
            () => None,
        };
        Field { cannot, is_changed, feel, ..self.field(Place::Keyboard(field), short_title(field), rows) }
    }

    pub fn keyboard(&self) -> Editor {
        let section = |title, fields: &[KeyboardField]| {
            let fields = fields.iter().map(|field| self.setting(*field)).collect();
            Section { title, column: "", tabs: vec![Tab { title: "", fields }] }
        };
        let mut sections = vec![
            section("Keys", &[KeyboardField::HoldMode, KeyboardField::Term, KeyboardField::OneShot]),
            section(
                "Trackballs",
                &[KeyboardField::RightCpi, KeyboardField::LeftCpi, KeyboardField::DragCpi, KeyboardField::RecordMotion],
            ),
            section("Haptics", &[KeyboardField::HapticMotor, KeyboardField::Haptic]),
        ];
        let last = sections[0].tabs[0].fields.last_mut().and_then(|field| field.rows.last_mut());
        last.expect("they're listed above").note = Some(
            "Each half has these for itself. The ones of the half with the cable count, and those are here.".into(),
        );
        let record = sections[1].tabs[0].fields.last_mut().expect("they're listed above");
        record.rows[0].note = record.cannot.is_none().then(|| {
            "For the Trackball page. Only how far the balls roll and when a mouse button is pressed is kept, on this \
             computer. Reset and backups leave this as it is."
                .into()
        });
        // Reset leaves it
        record.is_changed = false;
        let motors = sections[2].tabs[0].fields.first_mut().expect("they're listed above");
        motors.rows[0].note = motors.cannot.is_none().then(|| {
            "Which kind is in the keyboard, on both halves. An LRA shakes and an ERM spins. Set to the wrong one, they \
             hardly move. Reset and backups leave this as it is."
                .into()
        });
        if motors.feel.is_some() {
            motors.rows.last_mut().expect("they have values").note = Some(
                "Each change plays on both halves at once, and keys feel like that for half a minute. Save to keep it. \
                 To go back to a motor's own values, pick it above."
                    .into(),
            );
        }
        // Reset leaves them
        motors.is_changed = false;
        let is_changed = sections.iter().any(|section| section.tabs[0].fields.iter().any(|field| field.is_changed));
        Editor {
            title: "Settings".into(),
            words: Some("They count where a layer or a keycode says nothing else.".into()),
            sections,
            reset: is_changed.then(|| json!({"do": "reset", "at": {"keyboard": true}})),
            remove: None,
            uses: vec![],
        }
    }

    pub fn wled(&self) -> Editor {
        let mut field = self.setting(KeyboardField::Wled);
        field.is_changed = false;
        Editor {
            title: "WLED".into(),
            words: None,
            sections: vec![plain(vec![field])],
            reset: None,
            remove: None,
            uses: vec![],
        }
    }
}

/// A setting's value for the list of changes. Without one it's what the firmware has.
pub fn built_in(field: KeyboardField) -> Value {
    keyboard_json(&KeyboardSettings::built_in())[field.name()].take()
}
