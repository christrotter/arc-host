//! The keyboard's own settings, which count wherever no layer and no keycode says otherwise, and where WLED is.

use model::{HoldMode, KeyboardField, KeyboardSettings, MOTORS, MotorKind, Place, TIMING};
use serde_json::{Value, json};
use wire::files::{haptic_motor, keyboard_json};

use crate::editor::{
    Choice, Editor, Field, Input, Section, Shape, Tab, View, haptic_shapes, options, plain, shape, yes_or_no,
};

/// What it's called where nothing around it says what it is.
pub fn title(field: KeyboardField) -> &'static str {
    match field {
        KeyboardField::HoldMode => "Keyboard, permissive hold",
        KeyboardField::Term => "Keyboard, tapping term",
        KeyboardField::OneShot => "Keyboard, one-shot timeout",
        KeyboardField::RightCpi => "Keyboard, pointer CPI",
        KeyboardField::LeftCpi => "Keyboard, scroll CPI",
        KeyboardField::DragCpi => "Keyboard, drag scroll CPI",
        KeyboardField::RecordMotion => "Keyboard, record trackball motion",
        KeyboardField::Haptic => "Keyboard, haptics",
        KeyboardField::HapticMotor => "Keyboard, haptic motor",
        KeyboardField::Wled => "WLED's address",
    }
}

/// The same among the others.
fn short_title(field: KeyboardField) -> &'static str {
    match field {
        KeyboardField::HoldMode => "Permissive hold",
        KeyboardField::Term => "Tapping term",
        KeyboardField::OneShot => "One-shot timeout",
        KeyboardField::RightCpi => "Pointer CPI",
        KeyboardField::LeftCpi => "Scroll CPI",
        KeyboardField::DragCpi => "Drag scroll CPI",
        KeyboardField::RecordMotion => "Record motion",
        KeyboardField::Haptic => "",
        KeyboardField::HapticMotor => "Motor",
        KeyboardField::Wled => "Address",
    }
}

/// How a key that's one thing tapped and another held can tell which it was.
pub fn hold_modes() -> Vec<Choice> {
    options(&HoldMode::ALL, &["Off", "On"])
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
            ("Rated voltage", number(0, "mV")),
            ("Peak voltage", number(1, "mV")),
            ("Resonance frequency", number(2, "Hz")),
            ("Brake factor", choice(3, &["1×", "2×", "3×", "4×", "6×", "8×", "16×", "Off"])),
            ("Loop gain", choice(4, &["Low", "Medium", "High", "Very high"])),
        ],
        MotorKind::Erm => vec![
            ("Rated voltage", number(0, "mV")),
            ("Rise time", choice(1, &["40-60 ms", "60-80 ms", "100-140 ms", "140+ ms"])),
            ("Overdrive time offset", number(2, "ms")),
            ("Brake time offset", number(3, "ms")),
        ],
    };
    let knobs = motor.kind.knobs().iter().zip(values);
    let values = knobs.map(|(knob, (title, input))| shape(&[name, knob.name], title, input, ""));
    let drive_times = (0..32).map(|i| format!("{:.1} ms", 0.5 + f64::from(i) / 10.0));
    let times = |all: [&str; 4]| all.map(|us| format!("{us} µs")).to_vec();
    let timing = [
        ("Drive time", std::iter::once("Auto".into()).chain(drive_times).collect()),
        ("Sample time", times(["150", "200", "250", "300"])),
        ("Blanking time", times(["15", "25", "50", "75"])),
        ("Dissipation time", times(["15", "25", "50", "75"])),
    ];
    let has_timing = motor.kind == MotorKind::Lra && motor.timing.is_some();
    let timing = TIMING.iter().zip(timing).filter(|_| has_timing).map(|(knob, (title, titles))| {
        let options = (knob.least..).zip(titles).map(|(value, title)| Choice { value: json!(value), title });
        shape(&[name, knob.name], title, Input::Choice { options: options.collect() }, "")
    });
    [shape(&[MOTOR], "", Input::Choice { options: all }, "")].into_iter().chain(values).chain(timing).collect()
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
        KeyboardField::RightCpi | KeyboardField::LeftCpi | KeyboardField::DragCpi => number(100, ""),
        KeyboardField::RecordMotion => {
            let ball = |side: &'static str, title| shape(&[side], title, yes_or_no(), "");
            return vec![ball("right", "Right trackball"), ball("left", "Left trackball")];
        }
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
            () if field == KeyboardField::HapticMotor && own_is_null => Some("Requires firmware 5.50".into()),
            () if field == KeyboardField::RecordMotion && own_is_null => Some("Requires firmware 6.6".into()),
            () => None,
        };
        Field { cannot, is_changed, feel, ..self.field(Place::Keyboard(field), short_title(field), rows) }
    }

    pub fn keyboard(&self) -> Editor {
        let section = |title, column, fields: &[KeyboardField]| {
            let fields = fields.iter().map(|field| self.setting(*field)).collect();
            Section { title, column, tabs: vec![Tab { title: "", fields }] }
        };
        let mut sections = vec![
            section("Tapping", "", &[KeyboardField::Term, KeyboardField::OneShot, KeyboardField::HoldMode]),
            section("Trackball", "", &[KeyboardField::RightCpi, KeyboardField::LeftCpi, KeyboardField::DragCpi]),
            section("Haptic", "haptic", &[KeyboardField::Haptic]),
            section("Motor", "hardware", &[KeyboardField::HapticMotor]),
        ];
        let motors = sections[3].tabs[0].fields.first_mut().expect("they're listed above");
        // Reset leaves them
        motors.is_changed = false;
        let is_changed = sections.iter().any(|section| section.tabs[0].fields.iter().any(|field| field.is_changed));
        Editor {
            title: "Settings".into(),
            words: None,
            sections,
            reset: is_changed.then(|| json!({"do": "reset", "at": {"keyboard": true}})),
            remove: None,
            uses: vec![],
        }
    }

    /// Which trackballs are recorded.
    pub fn motion(&self) -> Editor {
        self.alone("Record motion", KeyboardField::RecordMotion)
    }

    pub fn wled(&self) -> Editor {
        self.alone("WLED", KeyboardField::Wled)
    }

    /// One that Reset leaves.
    fn alone(&self, title: &str, field: KeyboardField) -> Editor {
        let mut field = self.setting(field);
        field.is_changed = false;
        Editor {
            title: title.into(),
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
