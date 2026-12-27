//! The other half's firmware, written through the cable between the halves.

use engine::{Level, NotWritten};
use flash::{ByCable, Record, Remark};
use sim::{Fate, Power};
use wire::firmware::Field;
use wire::other_half::{Left, Step};
use wire::packet::Kind;

use wire::packet::crc32;

use crate::*;

const IMAGE: &str = "fw-other.bin";

/// A build whose first bytes are its version, as the pretend keyboard has it.
pub fn build() -> (Vec<u8>, Vec<u8>) {
    sim::firmware_folder::keyboard_build([5, 49, 0])
}

/// A keyboard whose half with the cable has the build already, and the build's record.
fn half_done(bench: &Bench, keyboard: Place) -> (Vec<u8>, Record) {
    let (file, bytes) = build();
    bench.keyboard(keyboard, |keyboard| {
        let before = (keyboard.firmware.version, keyboard.firmware.crc);
        (keyboard.firmware.version, keyboard.firmware.crc) = ([5, 49, 0], crc32(&bytes));
        (keyboard.other_version, keyboard.other_crc) = (Some(before.0), Some(before.1));
    });
    let settings = vec![];
    let (size, crc) = (bytes.len() as u32, crc32(&bytes));
    (file, Record { version: [5, 49, 0], size, crc, link: 1, settings, remarks: vec![] })
}

/// The same, after the computer has seen the old firmware on the half with the cable.
fn ready(machine: &Machine, bench: &Bench, keyboard: Place) -> (String, Vec<u8>, Record) {
    let id = machine.plug(bench, keyboard);
    wait_until("its firmware is known", || {
        machine.status(&id).is_some_and(|status| status.builds[0].as_ref().is_some_and(|build| build.crc.is_some()))
    });
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    let (file, mut record) = half_done(bench, keyboard);
    bench.plug(keyboard, machine.number);
    machine.wait_for(bench, keyboard);
    record.settings = fields(bench, keyboard);
    (id, file, record)
}

/// As the keyboard lists them.
pub fn fields(bench: &Bench, keyboard: Place) -> Vec<Field> {
    bench.keyboard(keyboard, |keyboard| {
        let ask = |index| wire::firmware::ask_field(index, 1);
        let (count, _) = wire::firmware::read_field(&keyboard.receive(&ask(0), Instant::now())[0]);
        (0..count).map(|at| wire::firmware::read_field(&keyboard.receive(&ask(at), Instant::now())[0]).1).collect()
    })
}

fn other(machine: &Machine, id: &str) -> Option<[u8; 3]> {
    machine.status(id).unwrap().builds[1].as_ref().map(|build| build.version)
}

fn has_image(bench: &Bench, keyboard: Place) -> bool {
    bench.keyboard(keyboard, |keyboard| keyboard.storage().get(IMAGE).is_some())
}

fn left(result: Result<(), NotWritten>) -> Left {
    let Err(NotWritten::Failed { left, .. }) = result else { panic!("{result:?}") };
    left
}

#[test]
fn both_halves_have_it_then() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let (id, file, record) = ready(&machine, &bench, keyboard);
    wait_until("the other half is known", || other(&machine, &id) == Some([5, 48, 1]));
    let files = texts(&bench, keyboard);
    machine.engine.write_other(&id, file.clone(), record.clone()).unwrap();
    let status = machine.status(&id).unwrap();
    assert_eq!((other(&machine, &id), status.stage), (Some([5, 49, 0]), Stage::Ready));
    assert_eq!(status.builds.map(|build| build.unwrap().crc), [Some(record.crc); 2]);
    assert!(!has_image(&bench, keyboard), "it takes no room any more");
    assert_eq!(texts(&bench, keyboard), files);

    let steps: Vec<_> = machine
        .events()
        .into_iter()
        .filter_map(|event| if let Event::WritingOther { step, .. } = event { Some(step) } else { None })
        .collect();
    let mut order = steps.clone();
    order.dedup();
    assert_eq!(
        order,
        [
            None,
            Some(Step::Checking),
            Some(Step::Reaching),
            Some(Step::Erasing),
            Some(Step::Writing),
            Some(Step::Starting)
        ]
    );

    // and it works as before
    machine.save(&id, &[machine.change(&id, "_NAV", "R_R1_C4", "KC_F9")]).unwrap();
    // again does no harm
    machine.engine.write_other(&id, file, record).unwrap();
}

#[test]
fn a_failure_says_whether_the_cable_may_come_out() {
    for (fails, expected) in
        [((15, 2), Left::AsItWas), ((5, 3), Left::Waiting), ((17, 5), Left::Without), ((10, 6), Left::Without)]
    {
        let (bench, keyboard) = bench();
        let machine = Machine::new(&bench);
        let (id, file, record) = ready(&machine, &bench, keyboard);
        bench.keyboard(keyboard, |keyboard| keyboard.other_fails = vec![fails]);
        assert_eq!(left(machine.engine.write_other(&id, file.clone(), record.clone())), expected);
        assert_eq!(machine.status(&id).unwrap().stage, Stage::Ready);
        assert!(has_image(&bench, keyboard), "another try is faster");
    }
}

/// The other half has nothing then, and can't say what it had.
#[test]
fn a_half_with_no_firmware_can_be_tried_again() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let (id, file, record) = ready(&machine, &bench, keyboard);
    bench.keyboard(keyboard, |keyboard| keyboard.other_fails = vec![(8, 6)]);
    assert_eq!(left(machine.engine.write_other(&id, file.clone(), record.clone())), Left::Without);
    wait_until("nothing's heard from it", || other(&machine, &id).is_none());
    machine.engine.write_other(&id, file, record).unwrap();
    assert_eq!(other(&machine, &id), Some([5, 49, 0]));
}

/// Firmware from 6.9 on sends what it runs itself, so nothing is put on it first.
#[test]
fn newer_firmware_sends_itself() {
    let (bench, keyboard) = bench();
    bench.keyboard(keyboard, |keyboard| keyboard.sends_itself = true);
    let machine = Machine::new(&bench);
    let (id, file, record) = ready(&machine, &bench, keyboard);
    machine.engine.write_other(&id, file, record).unwrap();
    assert_eq!(other(&machine, &id), Some([5, 49, 0]));
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.slow_ways.clone()), [false]);
    let events = machine.events();
    assert!(!events.iter().any(|event| matches!(event, Event::WritingOther { step: None, .. })), "nothing is sent");
    let is_logged = |words: &str| {
        events.iter().any(|event| matches!(event, Event::Log { level: Level::Info, text, .. } if text.contains(words)))
    };
    for words in ["bootloader: request taken", "method: fast, result 0", "times in ms: bootloader 700", "back with it"]
    {
        assert!(is_logged(words), "{words}");
    }
}

/// The loader didn't start in the other half, so the next try does without it.
#[test]
fn the_slow_way_is_next_if_the_loader_doesnt_start() {
    let (bench, keyboard) = bench();
    bench.keyboard(keyboard, |keyboard| keyboard.sends_itself = true);
    let machine = Machine::new(&bench);
    let (id, file, record) = ready(&machine, &bench, keyboard);
    bench.keyboard(keyboard, |keyboard| keyboard.other_fails = vec![(19, 4)]);
    assert_eq!(left(machine.engine.write_other(&id, file.clone(), record.clone())), Left::Waiting);
    // as it's told to the user
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    bench.plug(keyboard, machine.number);
    machine.wait_for(&bench, keyboard);
    machine.engine.write_other(&id, file, record).unwrap();
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.slow_ways.clone()), [false, true]);
    assert_eq!(other(&machine, &id), Some([5, 49, 0]));
}

#[test]
fn the_checks_are_made_whatever_the_app_says() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let (id, file, record) = ready(&machine, &bench, keyboard);
    let write = |file: &[u8], record: &Record| machine.engine.write_other(&id, file.into(), record.clone());
    let checks = |result: Result<(), NotWritten>| {
        let Err(NotWritten::Checks(remarks)) = result else { panic!("{result:?}") };
        remarks
    };
    let mut damaged = file.clone();
    damaged[600] ^= 1;
    assert!(matches!(checks(write(&damaged, &record))[..], [Remark::Changed]));
    let mut resets = record.clone();
    resets.settings.iter_mut().find(|field| field.name == "user_version").unwrap().format += 1;
    assert!(checks(write(&file, &resets)).contains(&Remark::ByCable(ByCable::Settings)));
    let another = Record { crc: 1, ..record.clone() };
    assert!(matches!(write(&file, &another), Err(NotWritten::NotBegun(_))), "the half with the cable hasn't got that");
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.other_writes), 0);
    assert!(!has_image(&bench, keyboard));
}

/// Nobody can say what would become of the settings of a half whose firmware was never on the one with the cable.
#[test]
fn an_unknown_other_half_isnt_touched() {
    let (bench, keyboard) = bench();
    let (file, mut record) = half_done(&bench, keyboard);
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    record.settings = fields(&bench, keyboard);
    let result = machine.engine.write_other(&id, file, record);
    assert_eq!(result, Err(NotWritten::Checks(vec![Remark::ByCable(ByCable::Settings)])));
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.other_writes), 0);
}

#[test]
fn the_cable_is_pulled_out() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let (id, file, record) = ready(&machine, &bench, keyboard);
    bench.on_packet(|_, packet| {
        let is_begin = packet[2] == Kind::Firmware as u8 && packet[3] == 8;
        if is_begin { Fate::UnplugsFirst(Power::Goes) } else { Fate::Arrives }
    });
    assert_eq!(left(machine.engine.write_other(&id, file, record)), Left::AsItWas);
    machine.wait_until_gone();
}
