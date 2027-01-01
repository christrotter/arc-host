//! The keyboard's own settings, which it has in its memory and only reads when it starts, and where WLED is. And what its
//! firmware is.

use model::{HapticEffect, HapticMotor, HoldMode, KeyboardSettings, MotorKind, Recorded};
use serde_json::json;
use sim::{Fate, Power};
use wire::packet::Kind;
use wire::signals::Demo;

use crate::*;

pub fn setting(machine: &Machine, id: &str, field: &str, now: Value) -> Value {
    let was = machine.setup(id).json(None)["keyboard"][field].clone();
    json!({"keyboard": field, "was": was, "now": now})
}

pub fn settings(machine: &Machine, id: &str) -> KeyboardSettings {
    machine.setup(id).setup.keyboard.clone()
}

/// What it goes by. Nothing while it's starting again.
pub fn uses(bench: &Bench, keyboard: Place, name: &str) -> Vec<u8> {
    bench.keyboard(keyboard, |keyboard| if keyboard.has_power() { keyboard.uses(name) } else { vec![] })
}

/// Waits until it's gone and back.
#[track_caller]
fn wait_for_restart(machine: &Machine, bench: &Bench, keyboard: Place, id: &str) {
    wait_until("it's back", || {
        bench.is_plugged_in(keyboard) && machine.status(id).is_some_and(|status| status.stage == Stage::Ready)
    });
}

/// How it's doing while it starts again, as the app hears of it.
fn stages(machine: &Machine, id: &str, until: impl Fn() -> bool) -> Vec<(Stage, bool)> {
    let mut all = Vec::new();
    while !until() {
        let status = machine.status(id).unwrap_or_else(|| panic!("the app lost sight of it after {all:?}"));
        let now = (status.stage, status.is_active);
        if all.last() != Some(&now) {
            all.push(now);
        }
        sleep(Duration::from_micros(200));
    }
    all
}

#[test]
fn a_setting_counts_once_the_keyboard_has_started_again() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let haptic_motor = HAS_LAYER_FILES.then_some(HapticMotor::only(MotorKind::Lra));
    let unset = KeyboardSettings { haptic_motor, ..Default::default() };
    assert_eq!(settings(&machine, &id), unset, "nothing was ever set on it");
    wait_until_settled(&bench, keyboard);
    let files = texts(&bench, keyboard);
    let before = machine.setup(&id);
    let changes = [
        setting(&machine, &id, "term", json!(180)),
        setting(&machine, &id, "holdMode", json!("permissive")),
        setting(&machine, &id, "rightCpi", json!(1600)),
        setting(&machine, &id, "haptic", json!({"keys": "OFF", "when": "release"})),
    ];
    let checked = machine.engine.check(&id, &changes.iter().map(|c| Change::read(c).unwrap()).collect::<Vec<_>>());
    assert!(checked.unwrap().restarts, "the app can say so before");
    assert!(machine.save(&id, &changes).unwrap().restarts);
    let stages = stages(&machine, &id, || {
        !Arc::ptr_eq(&before, &machine.setup_or(&id, &before)) && {
            let status = machine.status(&id);
            bench.is_plugged_in(keyboard) && status.is_some_and(|status| status.stage == Stage::Ready)
        }
    });
    assert_eq!(stages, [(Stage::Restarting, true)], "it's the one in use all the time, and never just gone");
    wait_for_restart(&machine, &bench, keyboard, &id);
    assert_eq!(uses(&bench, keyboard, "tapping_term"), [181, 0]);
    assert_eq!(uses(&bench, keyboard, "hold_mode"), [2]);
    assert_eq!(uses(&bench, keyboard, "cpi_right"), [16]);
    assert_eq!(uses(&bench, keyboard, "haptic_effect"), [0, 0, 0, 1]);
    assert_eq!(uses(&bench, keyboard, "haptic_when"), [3]);
    let now = settings(&machine, &id);
    assert_eq!((now.term, now.hold_mode, now.right_cpi), (Some(180), Some(HoldMode::Permissive), Some(1600)));
    assert_eq!(texts(&bench, keyboard), files, "it isn't in a file");

    // and back to what's built in
    machine.save(&id, &[setting(&machine, &id, "term", Value::Null)]).unwrap();
    wait_until("it goes by what's built in", || uses(&bench, keyboard, "tapping_term") == [0, 0]);
}

impl Machine {
    /// While it's starting again there's none.
    fn setup_or(&self, id: &str, other: &Arc<Loaded>) -> Arc<Loaded> {
        self.engine.setup(id).unwrap_or_else(|| other.clone())
    }
}

#[test]
fn another_keyboard_doesnt_take_over_while_one_restarts() {
    let bench = Bench::default();
    let [one, two] = [1, 2].map(|number| bench.add_keyboard(keyboard(number)));
    let machine = Machine::new(&bench);
    let first = machine.plug(&bench, one);
    let second = machine.plug(&bench, two);
    machine.save(&first, &[setting(&machine, &first, "oneShot", json!(900))]).unwrap();
    wait_until("it has started again", || uses(&bench, one, "oneshot_timeout") == 901u16.to_le_bytes());
    machine.wait_for(&bench, one);
    let is_active = |id: &str| machine.status(id).unwrap().is_active;
    assert!(is_active(&first) && !is_active(&second));
    assert!(!machine.logged().contains(&"no keyboard is in use now".into()));
}

/// Its settings, its layers and its app layers are the user's to change, whichever one they type on.
#[test]
fn a_keyboard_that_isnt_in_use_can_be_saved_to() {
    let bench = Bench::default();
    let [one, two] = [1, 2].map(|number| bench.add_keyboard(keyboard(number)));
    let machine = Machine::new(&bench);
    let first = machine.plug(&bench, one);
    let second = machine.plug(&bench, two);
    for place in [one, two] {
        wait_until_settled(&bench, place);
    }
    let before = texts(&bench, one);
    let all = [
        machine.change(&second, "_NAV", "R_R1_C4", "KC_F9"),
        machine.change(&second, "Grove", "R_R1_C4", "KC_F10"),
        setting(&machine, &second, "oneShot", json!(900)),
    ];
    assert!(machine.save(&second, &all).unwrap().restarts);
    wait_until("it has started again", || uses(&bench, two, "oneshot_timeout") == 901u16.to_le_bytes());
    machine.wait_for(&bench, two);
    wait_until_settled(&bench, two);
    let now = texts(&bench, two);
    assert!(now[&file("_NAV")].contains("KC_F9") && now[&file("Grove")].contains("KC_F10"));
    assert_eq!(texts(&bench, one), before, "the one in use has what it had");
    assert_eq!(uses(&bench, one, "oneshot_timeout"), [0, 0]);
    let is_active = |id: &str| machine.status(id).unwrap().is_active;
    assert!(is_active(&first) && !is_active(&second), "and it's still the one in use");
}

/// On its own screen, for one, and there it counts at once.
#[test]
fn a_setting_can_change_elsewhere() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let mine = setting(&machine, &id, "leftCpi", json!(300));
    bench.keyboard(keyboard, |keyboard| keyboard.set("cpi_left", &[8]));
    let refused = machine.save(&id, &[mine]).unwrap_err();
    let NotSaved::Refused(refused) = refused else { panic!("{refused:?}") };
    assert_eq!(refused[0].1, wire::files::Refused::Changed(Some(json!(800))), "even if the app hasn't heard of it yet");
    bench.keyboard(keyboard, |keyboard| keyboard.set("cpi_left", &[9]));
    wait_until("the app hears of it", || settings(&machine, &id).left_cpi == Some(900));
}

#[test]
fn one_save_for_everything() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let all = [
        machine.change(&id, "_NAV", "R_R1_C4", "KC_F9"),
        machine.change(&id, "Grove", "R_R1_C4", "KC_F10"),
        setting(&machine, &id, "wled", json!("192.0.2.7")),
        setting(&machine, &id, "dragCpi", json!(200)),
    ];
    assert!(machine.save(&id, &all).unwrap().restarts);
    wait_until("it has started again", || uses(&bench, keyboard, "cpi_dragscroll") == [2]);
    machine.wait_for(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let now = texts(&bench, keyboard);
    assert!(now[&file("_NAV")].contains("KC_F9") && now[&file("Grove")].contains("KC_F10"));
    if !HAS_LAYER_FILES {
        let old_hosts =
            bench.keyboard(keyboard, |keyboard| keyboard.storage().text("qmk-hid-host.json").unwrap().to_string());
        assert!(old_hosts.contains(r#""http://192.0.2.7/json/state""#), "{old_hosts}");
    }
    assert_eq!(settings(&machine, &id).wled.as_deref(), Some("192.0.2.7"));

    // WLED alone takes no restart
    let saved = machine.save(&id, &[setting(&machine, &id, "wled", json!("strip.local"))]).unwrap();
    assert!(!saved.restarts);
    assert_eq!(settings(&machine, &id).wled.as_deref(), Some("strip.local"));
}

#[test]
fn settings_that_dont_get_there() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let is = |packet: &wire::packet::Packet, sub: u8| packet[2..4] == [Kind::Firmware as u8, sub];
    bench.on_packet(move |_, packet| if is(packet, 4) { Fate::IsLost } else { Fate::Arrives });
    let both = [machine.change(&id, "_NAV", "R_R1_C4", "KC_F9"), setting(&machine, &id, "term", json!(180))];
    let failed = machine.save(&id, &both);
    let why = "the rest is saved, but it couldn't write its settings: it didn't answer";
    assert_eq!(failed, Err(NotSaved::Failed(why.into())));
    assert_eq!((settings(&machine, &id).term, machine.key(&id, "_NAV", "R_R1_C4")), (None, json!("KC_F9")));

    // it has them, but doesn't start again
    bench.on_packet(move |_, packet| if is(packet, 5) { Fate::IsLost } else { Fate::Arrives });
    let saved = machine.save(&id, &[setting(&machine, &id, "term", json!(180))]).unwrap();
    assert!(!saved.restarts);
    assert_eq!(settings(&machine, &id).term, Some(180));
    wait_until("the app can say so", || {
        let warning = machine.status(&id).unwrap().warning.unwrap_or_default();
        warning == "it goes by its new settings once it's been unplugged and plugged in again"
    });
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    assert_eq!(uses(&bench, keyboard, "tapping_term"), [181, 0]);
    assert_eq!(machine.status(&id).unwrap().warning, None);
}

#[test]
fn one_trackball_can_be_recorded() {
    let bench = Bench::default();
    let keyboard = bench.add_keyboard(made_up::newest_keyboard(1, Times::faster(FAST)));
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let now = || settings(&machine, &id).record_motion.unwrap();
    let save = |right: bool, left: bool| {
        let change = setting(&machine, &id, "recordMotion", json!({"right": right, "left": left}));
        let saved = machine.save(&id, &[change]).unwrap();
        machine.wait_for(&bench, keyboard);
        assert_eq!(now(), Recorded { right, left });
        saved.restarts
    };
    assert_eq!(now(), Recorded::NONE);
    assert!(save(false, true), "it starts to record");
    assert!(!save(true, false), "it records already, and sends both");
    assert!(!save(true, true));
    assert!(!save(false, true));
    // which one is on the keyboard, so another computer has it too
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    assert_eq!(now(), Recorded { right: false, left: true });
    assert!(save(false, false));
    assert!(save(true, true), "what it was before doesn't come back");
}

#[test]
fn a_backup_has_the_settings_too() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let first = [setting(&machine, &id, "wled", json!("192.0.2.7")), setting(&machine, &id, "term", json!(180))];
    machine.save(&id, &first).unwrap();
    wait_until("it has started again", || uses(&bench, keyboard, "tapping_term") == [181, 0]);
    machine.wait_for(&bench, keyboard);
    let backup = machine.engine.backups(&id).pop().unwrap();
    machine.save(&id, &[setting(&machine, &id, "wled", Value::Null)]).unwrap();
    machine.save(&id, &[setting(&machine, &id, "term", json!(300))]).unwrap();
    wait_until("it has started again", || uses(&bench, keyboard, "tapping_term") == 301u16.to_le_bytes());
    machine.wait_for(&bench, keyboard);

    let back = machine.setup(&id).changes_to(&backup.files).unwrap();
    assert_eq!(back.len(), 2);
    machine.engine.save(&id, back).unwrap();
    wait_until("it has started again", || uses(&bench, keyboard, "tapping_term") == [181, 0]);
    machine.wait_for(&bench, keyboard);
    let now = settings(&machine, &id);
    assert_eq!((now.wled.as_deref(), now.term), (Some("192.0.2.7"), Some(180)));
    // one from before that has no settings, so they stay
    let mut older = backup.files.clone();
    older.remove("keyboard.json").unwrap();
    assert_eq!(machine.setup(&id).changes_to(&older), Ok(vec![]));
}

/// They're part of the board, so only the user changes what it's set to.
#[test]
fn which_motors_it_has() {
    let (bench, keyboard) = bench();
    if !HAS_LAYER_FILES {
        bench.keyboard(keyboard, |keyboard| keyboard.firmware.version = [5, 50, 0]);
    }
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let motor = || settings(&machine, &id).haptic_motor;
    wait_until("it says what it's set to", || motor() == Some(HapticMotor::only(MotorKind::Lra)));
    machine.save(&id, &[setting(&machine, &id, "term", json!(180))]).unwrap();
    wait_until("it has started again", || uses(&bench, keyboard, "tapping_term") == [181, 0]);
    machine.wait_for(&bench, keyboard);
    let backup = machine.engine.backups(&id).pop().unwrap();

    machine.save(&id, &[setting(&machine, &id, "hapticMotor", json!("erm"))]).unwrap();
    wait_until("it goes by the other one", || uses(&bench, keyboard, "haptic_motor") == [2]);
    machine.wait_for(&bench, keyboard);
    wait_until("the app has it too", || motor() == Some(HapticMotor::only(MotorKind::Erm)));
    assert_eq!(machine.setup(&id).changes_to(&backup.files), Ok(vec![]), "a backup leaves it");

    machine.save(&id, &[setting(&machine, &id, "hapticMotor", Value::Null)]).unwrap();
    wait_until("it's as it was built", || uses(&bench, keyboard, "haptic_motor") == [1]);
}

/// The values can be too much for a motor, so what gets to the keyboard is checked here.
#[test]
fn what_its_motors_need() {
    let (bench, keyboard) = bench();
    let version = if HAS_LAYER_FILES { [6, 3, 0] } else { [5, 50, 0] };
    bench.keyboard(keyboard, |keyboard| keyboard.firmware.version = version);
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until("it says what it's set to", || settings(&machine, &id).haptic_motor.is_some());
    let motor = |values: Value| setting(&machine, &id, "hapticMotor", json!({"motor": "lra", "lra": values}));
    let effect = HapticEffect("STRONG_CLICK_100".into());
    let soft = HapticMotor { kind: MotorKind::Lra, drive: Some([1_000, 1_200, 175, 3, 1]), timing: None };
    if !HAS_LAYER_FILES {
        let failed = machine.save(&id, &[motor(json!({"rated": 1_000}))]);
        let why = "its firmware has the motors' values built in. They can be set from 6.3 on";
        assert_eq!(failed, Err(NotSaved::Failed(why.into())));
        assert!(machine.engine.play_as(&id, &soft, &effect).unwrap_err().contains("from 6.3 on"));
        // the ones that it has are fine
        machine.save(&id, &[setting(&machine, &id, "hapticMotor", json!("coin10mm"))]).unwrap();
        wait_until("it's that kind", || uses(&bench, keyboard, "haptic_motor") == [2]);
        return;
    }
    machine.engine.play_as(&id, &soft, &effect).unwrap();
    wait_until("it's tried", || {
        bench.keyboard(keyboard, |keyboard| keyboard.tried()) == Some([1, 21, 25, 76, 14, 0, 4, 2, 2])
    });
    assert_eq!(uses(&bench, keyboard, "haptic_drive"), [0; 4], "and not saved");
    assert!(machine.save(&id, &[motor(json!({"rated": 2_000}))]).is_err(), "more than its motor can take");
    machine.save(&id, &[setting(&machine, &id, "term", json!(180))]).unwrap();
    wait_until("it has started again", || uses(&bench, keyboard, "tapping_term") == [181, 0]);
    assert_eq!(uses(&bench, keyboard, "haptic_drive"), [0; 4], "nothing else changes them");
    machine.wait_for(&bench, keyboard);
    machine.save(&id, &[motor(json!({"rated": 1_000, "peak": 1_200, "resonance": 175}))]).unwrap();
    wait_until("it goes by them", || uses(&bench, keyboard, "haptic_drive") == [21, 25, 76, 14]);
    machine.wait_for(&bench, keyboard);
    wait_until("the app has them too", || settings(&machine, &id).haptic_motor == Some(soft));
    machine.save(&id, &[setting(&machine, &id, "hapticMotor", json!("coin10mm"))]).unwrap();
    wait_until("another kind has its own", || uses(&bench, keyboard, "haptic_drive") == [61, 3, 0, 0]);
    assert_eq!(uses(&bench, keyboard, "haptic_motor"), [2]);
}

/// From 6.17 on. Before that it's said that it can't be, as the keyboard would take no notice.
#[test]
fn the_timing_of_its_motors() {
    if !HAS_LAYER_FILES {
        return;
    }
    let values = json!({"driveTime": 17, "sampleTime": 0});
    for version in [[6, 16, 0], [6, 17, 0]] {
        let (bench, keyboard) = bench();
        bench.keyboard(keyboard, |keyboard| keyboard.firmware.version = version);
        let machine = Machine::new(&bench);
        let id = machine.plug(&bench, keyboard);
        wait_until("it says what it's set to", || settings(&machine, &id).haptic_motor.is_some());
        let save =
            || machine.save(&id, &[setting(&machine, &id, "hapticMotor", json!({"motor": "lra", "lra": values}))]);
        if version < [6, 17, 0] {
            let why = "its firmware has the motors' timing built in. It can be set from 6.17 on";
            assert_eq!(save(), Err(NotSaved::Failed(why.into())));
            continue;
        }
        save().unwrap();
        wait_until("it goes by it", || uses(&bench, keyboard, "haptic_timing") == [17, 1, 2, 2]);
        machine.wait_for(&bench, keyboard);
        let timing = || settings(&machine, &id).haptic_motor.and_then(|motor| motor.timing);
        wait_until("the app has it too", || timing() == Some([17, 0, 1, 1]));
    }
}

#[test]
fn which_firmware_is_on_which_half() {
    let (bench, keyboard) = bench();
    let pedals = bench.add_pedals(pedals());
    bench.keyboard(keyboard, |keyboard| keyboard.other_version = None);
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let is = bench.keyboard(keyboard, |keyboard| keyboard.firmware.version);
    let builds = || machine.status(&id).unwrap().builds;
    wait_until("it says which one it is", || builds()[0].is_some());
    let [Some(this), None] = builds() else { panic!("{:?}", builds()) };
    assert_eq!((this.version, this.is_left, this.crc), (is, true, Some(0xC0FF_EE01)));
    // the other half takes a while, and it can be flashed by itself
    for version in [[5, 48, 0], is] {
        bench.keyboard(keyboard, |keyboard| keyboard.other_version = Some(version));
        wait_until("the other half's is there", || {
            builds()[1].as_ref().is_some_and(|other| other.version == version && !other.is_left)
        });
    }
    bench.plug(pedals, machine.number);
    let is_known = |status: &Status| status.product == wire::ident::Product::Pedals && status.builds[0].is_some();
    wait_until("the pedals say it too", || machine.engine.boards().iter().any(is_known));
    let pedals = machine.engine.boards().into_iter().find(is_known).unwrap();
    let crc = pedals.builds[0].as_ref().unwrap().crc;
    assert_eq!((crc, &pedals.builds[1]), (HAS_LAYER_FILES.then_some(1), &None), "1.7 knows no more than its version");
}

#[test]
fn two_halves_set_to_the_same_side() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let warning = || machine.status(&id).unwrap().warning;
    assert_eq!(warning(), None);
    bench.keyboard(keyboard, |keyboard| keyboard.has_wrong_side = true);
    wait_until("the app says so", || {
        warning().is_some_and(|warning| warning.starts_with("both halves are set to left"))
    });
    sleep(3 * Timing::faster(FAST).check);
    let is_it = |event: &Event| matches!(event, Event::Log { text, .. } if text.starts_with("both halves are set"));
    assert_eq!(machine.events().iter().filter(|event| is_it(event)).count(), 1, "the log has it once");
    bench.keyboard(keyboard, |keyboard| keyboard.has_wrong_side = false);
    wait_until("it's gone", || warning().is_none());
}

#[test]
fn it_shows_off() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    for (demo, number) in [(Some(Demo::Animations), 1), (None, 0)] {
        machine.engine.demo(&id, demo).unwrap();
        wait_until("it does", || bench.keyboard(keyboard, |keyboard| keyboard.demo()) == number);
    }
    assert!(machine.engine.demo(&id, Some(Demo::Wave)).is_err(), "its firmware is too old");
    assert!(machine.engine.demo("nobody", Some(Demo::Animations)).is_err());
}

/// Its firmware comes with a template, and the next one with a later version of it. This computer has seen both.
#[test]
fn the_template_that_a_setup_was_made_from() {
    let bench = Bench::default();
    let version = |text: &[u8], number: &str| -> Vec<u8> {
        let mut file: Value = serde_json::from_slice(text).unwrap();
        file["template"] = json!({"id": "made-up", "version": number});
        serde_json::to_vec(&file).unwrap()
    };
    let mut first = if HAS_LAYER_FILES { made_up::just_flashed(1, times()) } else { made_up::keyboard(1, times()) };
    first.firmware.factory = version(&first.firmware.factory, "1.0.0");
    let ours = version(&first.storage().get("layers.json").unwrap().bytes.clone(), "1.0.0");
    first.storage_mut().put("layers.json", ours, 1, b"madeup");
    let keyboard = bench.add_keyboard(first);
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let versions = || {
        let loaded = machine.setup(&id);
        let number = |setup: &model::Setup| setup.template.as_ref().unwrap().version.clone();
        (loaded.template_of(&loaded.setup).map(number), number(loaded.factory()))
    };
    assert_eq!(versions(), (Some("1.0.0".into()), "1.0.0".into()));
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    // somebody flashes it
    bench.keyboard(keyboard, |keyboard| {
        keyboard.firmware.factory = version(&keyboard.firmware.factory.clone(), "1.1.0");
    });
    machine.plug(&bench, keyboard);
    assert_eq!(versions(), (Some("1.0.0".into()), "1.1.0".into()));
    // another computer has only seen the new one
    let other = Machine::new(&bench);
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    other.plug(&bench, keyboard);
    assert!(other.setup(&id).template_of(&other.setup(&id).setup).is_none());
}
