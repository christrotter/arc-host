//! The keyboard's own settings, which count wherever no layer and no keycode says otherwise, and where WLED is.

use model::{HapticMotor, HoldMode, KeyboardField, KeyboardSettings, LayerField, Place};
use serde_json::{Value, json};
use wire::files::keyboard_json;

use crate::editor::{Choice, Editor, Field, Input, Section, Shape, Tab, View, layer_shapes, options, plain, shape};

/// What it's called where nothing around it says what it is.
pub fn title(field: KeyboardField) -> &'static str {
    match field {
        KeyboardField::HoldMode => "Keyboard, a key counts as held",
        KeyboardField::Term => "Keyboard, held after",
        KeyboardField::OneShot => "Keyboard, one-shot keys wait",
        KeyboardField::RightCpi => "Keyboard, moving the pointer",
        KeyboardField::LeftCpi => "Keyboard, scrolling with the left trackball",
        KeyboardField::DragCpi => "Keyboard, scrolling with the right trackball",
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
        KeyboardField::Haptic => "",
        KeyboardField::HapticMotor => "Motors",
        KeyboardField::Wled => "Address",
    }
}

/// How a key that's one thing tapped and another held can tell which it was.
pub fn hold_modes() -> Vec<Choice> {
    options(&HoldMode::ALL, &["after its time", "also with another key tapped meanwhile"])
}

pub fn shapes(field: KeyboardField) -> Vec<Shape> {
    // the slider goes in steps that a hand can hit
    let number = |step, unit| {
        let range = field.range().expect("it's a number");
        Input::Number { least: range.least, most: range.most, step, unit }
    };
    let input = match field {
        KeyboardField::HoldMode => Input::Choice { options: hold_modes() },
        KeyboardField::Term => number(5, "ms"),
        KeyboardField::OneShot => number(50, "ms"),
        KeyboardField::RightCpi | KeyboardField::LeftCpi | KeyboardField::DragCpi => number(100, "CPI"),
        KeyboardField::Haptic => return layer_shapes(LayerField::Haptic),
        KeyboardField::HapticMotor => Input::Choice { options: options(&HapticMotor::ALL, &["LRA", "ERM"]) },
        KeyboardField::Wled => Input::Wled,
    };
    vec![shape(&[], "", input, "")]
}

impl View<'_> {
    fn setting(&self, field: KeyboardField) -> Field {
        let of = |settings: &KeyboardSettings| keyboard_json(settings)[field.name()].take();
        let own = of(&self.stack.look.setup.keyboard);
        let own_is_null = own.is_null();
        let sources = [(own, String::new()), (of(&KeyboardSettings::built_in()), "the firmware".into())];
        let rows = self.rows(shapes(field), &sources);
        // the keyboard's config screen can write down what's built in, too
        let is_changed = rows.iter().any(|row| {
            let built_in = row.path.iter().fold(&sources[1].0, |value, name| &value[name.as_str()]);
            !row.own.is_null() && row.own != *built_in
        });
        let is_too_old = field == KeyboardField::HapticMotor && own_is_null;
        let cannot = match () {
            () if field.needs_restart() && !self.has_settings => {
                Some("The keyboard hasn't said what it's set to.".into())
            }
            () if is_too_old => {
                Some("Its firmware is for LRA motors only. From 5.50 on it can be set to ERM ones.".into())
            }
            () => None,
        };
        Field { cannot, is_changed, ..self.field(Place::Keyboard(field), short_title(field), rows) }
    }

    pub fn keyboard(&self) -> Editor {
        let section = |title, fields: &[KeyboardField]| {
            let fields = fields.iter().map(|field| self.setting(*field)).collect();
            Section { title, tabs: vec![Tab { title: "", fields }] }
        };
        let mut sections = vec![
            section("Keys", &[KeyboardField::HoldMode, KeyboardField::Term, KeyboardField::OneShot]),
            section("Trackballs", &[KeyboardField::RightCpi, KeyboardField::LeftCpi, KeyboardField::DragCpi]),
            section("Haptics", &[KeyboardField::HapticMotor, KeyboardField::Haptic]),
        ];
        let last = sections[0].tabs[0].fields.last_mut().and_then(|field| field.rows.last_mut());
        last.expect("they're listed above").note = Some(
            "Each half has these for itself. The ones of the half with the cable count, and those are here.".into(),
        );
        let motors = sections[2].tabs[0].fields.first_mut().expect("they're listed above");
        motors.rows[0].note = motors.cannot.is_none().then(|| {
            "Which kind is in the keyboard, on both halves. An LRA shakes and an ERM spins. Set to the wrong one, they \
             hardly move. Reset and backups leave this as it is."
                .into()
        });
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
