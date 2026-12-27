//! Firmware on whole boards, with pretend bootloaders.

use engine::{Firmware, Order, Step, Stopped};
use flash::{ByCable, PedalsBuild, Record, Remark};
use sim::{DriveFate, OtherFoot, Pedals, Power};

use crate::other_half::{build, fields};
use wire::packet::crc32;

use crate::*;

const OLD: [u8; 3] = [5, 48, 1];
const NEW: [u8; 3] = [5, 49, 0];

struct Set {
    bench: Bench,
    keyboard: Place,
    machine: Machine,
    id: String,
    file: Vec<u8>,
    record: Record,
}

/// A keyboard that's plugged in and may be flashed, and a build for it.
fn set() -> Set {
    let (bench, keyboard) = bench();
    bench.keyboard(keyboard, |keyboard| keyboard.may_flash = true);
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    bench.keyboard(keyboard, |keyboard| {
        keyboard.set("tapping_term", &[0, 170]);
        keyboard.set("cpi_left", &[9]);
    });
    let set = Set { file: vec![], record: record(&bench, keyboard), bench, keyboard, machine, id };
    wait_until("both halves' firmware is known", || {
        let builds = set.machine.status(&set.id).map(|status| status.builds);
        builds.is_some_and(|builds| builds.iter().all(|build| build.as_ref().is_some_and(|build| build.crc.is_some())))
    });
    Set { file: build().0, ..set }
}

fn record(bench: &Bench, keyboard: Place) -> Record {
    let bytes = build().1;
    let settings = fields(bench, keyboard);
    Record { version: NEW, size: bytes.len() as u32, crc: crc32(&bytes), link: 1, settings, remarks: vec![] }
}

impl Set {
    fn order(&self) -> Order {
        let firmware = Firmware::Keyboard { file: self.file.clone(), record: Some(self.record.clone()) };
        let accepted = self.machine.engine.look_over(&self.id, &firmware).unwrap_or_default();
        Order { board: self.id.clone(), firmware, accepted }
    }

    fn install(&self) -> Result<(), Stopped> {
        self.machine.engine.install(&self.order())
    }

    /// The version on the half with the cable, and on the other one.
    fn versions(&self) -> [Option<[u8; 3]>; 2] {
        self.bench.keyboard(self.keyboard, |keyboard| [Some(keyboard.firmware.version), keyboard.other_version])
    }

    fn is_set_as_it_was(&self) {
        let [term, cpi] = self
            .bench
            .keyboard(self.keyboard, |keyboard| ["tapping_term", "cpi_left"].map(|name| keyboard.is_set_to(name)));
        assert_eq!((term, cpi), (vec![0, 170], vec![9]));
    }

    fn steps(&self) -> Vec<Step> {
        steps(&self.machine)
    }

    /// The new firmware has the user's settings in another way, and starts with its own.
    fn resets(&mut self) {
        self.record.settings.iter_mut().find(|field| field.name == "user_version").unwrap().format = 2;
        self.bench.keyboard(self.keyboard, |keyboard| keyboard.next_format = Some(2));
    }

    /// Moves the cable as soon as it's asked for.
    fn move_cable(&self) {
        wait_until("the cable has to be moved", || is_at(&self.machine, Step::MoveCable));
        self.bench.unplug(self.keyboard, Power::Goes);
        self.machine.wait_until_gone();
        self.bench.keyboard(self.keyboard, |keyboard| keyboard.swap_cable());
        self.bench.plug(self.keyboard, self.machine.number);
    }
}

fn is_at(machine: &Machine, step: Step) -> bool {
    machine.engine.installing().is_some_and(|installing| installing.step == step)
}

fn steps(machine: &Machine) -> Vec<Step> {
    let step = |event| if let Event::Installing(installing) = event { Some(installing.step) } else { None };
    machine.events().into_iter().filter_map(step).collect()
}

/// While `during` runs, the install does too.
fn meanwhile(machine: &Machine, order: &Order, during: impl FnOnce()) -> Result<(), Stopped> {
    std::thread::scope(|scope| {
        let install = scope.spawn(|| machine.engine.install(order));
        during();
        let result = install.join().unwrap();
        if let Err(Stopped::NotBack(_)) = &result {
            // seen once, on a busy computer (issues.md)
            let (events, boards) = (machine.events(), machine.engine.boards());
            println!("{boards:#?}\n{:#?}", &events[events.len().saturating_sub(60)..]);
        }
        result
    })
}

#[test]
fn a_keyboard_gets_it_on_both_halves() {
    let set = set();
    assert_eq!(set.order().accepted, []);
    let files = texts(&set.bench, set.keyboard);
    set.install().unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
    set.is_set_as_it_was();
    assert_eq!(texts(&set.bench, set.keyboard), files);
    let expected = [Step::Checking, Step::Starting, Step::Copying, Step::Returning, Step::Settings, Step::OtherHalf];
    assert_eq!(set.steps(), expected);
    assert_eq!(set.machine.engine.installing(), None);
    let status = set.machine.status(&set.id).unwrap();
    assert_eq!((status.stage, status.is_active), (Stage::Ready, true));

    // again leaves it as it is
    assert_eq!(set.order().accepted, [Remark::IsOnIt]);
    set.install().unwrap();
    assert_eq!(set.bench.keyboard(set.keyboard, |keyboard| keyboard.other_writes), 1);
}

/// Another keyboard is plugged in all the time: it's never touched, and doesn't come in use.
#[test]
fn another_keyboard_isnt_touched() {
    let set = set();
    let other = set.bench.add_keyboard(keyboard(2));
    let other_id = set.machine.plug(&set.bench, other);
    set.install().unwrap();
    assert_eq!(set.bench.keyboard(other, |keyboard| keyboard.firmware.version), OLD);
    let was_active = |event: &Event| matches!(event, Event::Log { board: Some(board), text, .. } if *board == other_id && text.contains("in use now"));
    assert!(!set.machine.events().iter().any(was_active));
}

#[test]
fn another_ones_bootloader_isnt_touched() {
    let set = set();
    let other = set.bench.add_keyboard(keyboard(2));
    set.machine.plug(&set.bench, other);
    set.bench.start_bootloader(other);
    set.install().unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
    assert!(set.bench.is_in_bootloader(other));
}

#[test]
fn a_bootloader_that_says_no_serial_is_known_by_its_port() {
    let set = set();
    let other = set.bench.add_keyboard(keyboard(2));
    set.machine.plug(&set.bench, other);
    set.bench.hide_serials();
    set.bench.start_bootloader(other);
    set.install().unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
    assert!(set.bench.is_in_bootloader(other));
}

/// The other half can't be told to put its settings back, so the cable has to move.
#[test]
fn settings_that_are_reset_are_written_back_on_both_halves() {
    written_back_on_both_halves(set());
}

/// It starts with the install then, not with its files.
#[test]
fn newer_firmware_gets_its_settings_back_on_both_halves_too() {
    let set = set();
    set.bench.keyboard(set.keyboard, |keyboard| keyboard.sends_itself = true);
    written_back_on_both_halves(set);
}

fn written_back_on_both_halves(mut set: Set) {
    set.resets();
    assert_eq!(set.order().accepted, [Remark::ByCable(ByCable::Settings)]);
    meanwhile(&set.machine, &set.order(), || {
        set.move_cable();
    })
    .unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
    assert_eq!(set.bench.keyboard(set.keyboard, |keyboard| keyboard.other_writes), 0);
    let set_to = |set: &Set| set.bench.keyboard(set.keyboard, |keyboard| keyboard.is_set_to("tapping_term"));
    assert_eq!(set_to(&set), [0, 0], "the right half never had another one");
    set.bench.unplug(set.keyboard, Power::Goes);
    set.bench.keyboard(set.keyboard, |keyboard| keyboard.swap_cable());
    set.is_set_as_it_was();
}

#[test]
fn a_copy_that_ends_early_counts_by_what_comes_back() {
    let set = set();
    set.bench.set_drive_fates(vec![DriveFate::GoesEarly, DriveFate::TakesNothing]);
    set.install().unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
}

#[test]
fn what_went_wrong_can_be_tried_again() {
    let cases = [
        (vec![DriveFate::TakesNothing; 3], "NotCopied"),
        (vec![DriveFate::ForgetsIt], "NotTaken"),
        (vec![DriveFate::CantStart], "InBootloader"),
    ];
    for (fates, expected) in cases {
        let mut set = set();
        set.resets();
        set.bench.set_drive_fates(fates);
        let order = set.order();
        let why = set.machine.engine.install(&order).unwrap_err();
        assert!(format!("{why:?}").starts_with(expected), "{why:?}");
        assert_eq!(set.versions()[0], Some(OLD));
        meanwhile(&set.machine, &order, || set.move_cable()).unwrap();
        assert_eq!(set.versions(), [Some(NEW); 2]);
        set.bench.unplug(set.keyboard, Power::Goes);
        set.bench.keyboard(set.keyboard, |keyboard| keyboard.swap_cable());
        set.is_set_as_it_was();
    }
}

#[test]
fn it_can_be_stopped_while_nothing_is_written() {
    let mut set = set();
    set.resets();
    let order = set.order();
    let has_stripes = || set.bench.keyboard(set.keyboard, |keyboard| keyboard.has_stripes);
    let stopped = meanwhile(&set.machine, &order, || {
        wait_until("the cable has to be moved", || is_at(&set.machine, Step::MoveCable));
        let second = set.machine.engine.install(&order);
        assert!(matches!(second, Err(Stopped::NotBegun(_))), "one at a time");
        wait_until("the keyboard shows it", has_stripes);
        set.machine.engine.cancel_install();
    });
    assert_eq!(stopped, Err(Stopped::Cancelled { has_half: true }));
    assert_eq!(set.versions(), [Some(NEW), Some(OLD)]);
    wait_until("the stripes are gone", || !has_stripes());
    // and it goes on from there
    meanwhile(&set.machine, &order, || set.move_cable()).unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
}

#[test]
fn what_the_user_hasnt_seen_stops_it() {
    let mut set = set();
    set.record.link = 9;
    let mut order = set.order();
    assert_eq!(order.accepted, [Remark::CutsLink]);
    order.accepted.clear();
    assert_eq!(set.machine.engine.install(&order), Err(Stopped::Checks(vec![Remark::CutsLink])));
    // some can't be accepted at all
    set.file[600] ^= 1;
    let order = set.order();
    assert!(matches!(set.machine.engine.install(&order), Err(Stopped::Checks(_))));
    assert_eq!((set.versions(), set.steps().contains(&Step::Starting)), ([Some(OLD); 2], false));
}

#[test]
fn a_failure_of_the_other_half_is_told_apart() {
    let set = set();
    set.bench.keyboard(set.keyboard, |keyboard| keyboard.other_fails = vec![(8, 6)]);
    let why = set.install().unwrap_err();
    assert!(matches!(why, Stopped::OtherHalf(_)));
    assert!(why.to_string().contains("Leave the USB cable in"), "{why}");
    set.install().unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
}

/// The first half's storage takes a while after its flash. The other half doesn't wait for it, but the install does.
#[test]
fn the_other_half_doesnt_wait_for_the_files() {
    let set = set();
    set.bench.keyboard(set.keyboard, |keyboard| {
        (keyboard.sends_itself, keyboard.mounts_after_other) = (true, true);
        keyboard.other_fails = vec![(20, 6)];
    });
    let why = set.install().unwrap_err();
    assert!(why.to_string().contains("Leave the USB cable in"), "{why}");
    // the same without the other half's firmware, which nothing waits for
    set.install().unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
    set.is_set_as_it_was();
    assert_eq!(set.machine.status(&set.id).unwrap().stage, Stage::Ready);
    assert_eq!(set.bench.keyboard(set.keyboard, |keyboard| keyboard.other_writes), 2);
    set.machine.save(&set.id, &[set.machine.change(&set.id, "_NAV", "R_R1_C4", "KC_F9")]).unwrap();
}

/// A build with another link, for a keyboard whose halves are asked about each other this often before they've met.
fn with_another_link(meets_after: usize) -> Set {
    let mut set = set();
    set.record.link = 9;
    set.bench.keyboard(set.keyboard, |keyboard| (keyboard.sends_itself, keyboard.meets_after) = (true, meets_after));
    assert_eq!(set.order().accepted, [Remark::CutsLink]);
    set
}

/// A link that counts as another one often still works, and the halves need a moment after a start.
#[test]
fn halves_that_meet_late_are_waited_for() {
    let set = with_another_link(8);
    set.install().unwrap();
    assert_eq!(set.versions(), [Some(NEW); 2]);
    assert!(!set.steps().contains(&Step::MoveCable));
    assert_eq!(set.bench.keyboard(set.keyboard, |keyboard| keyboard.other_writes), 1);
}

#[test]
fn halves_that_never_meet_need_the_cable() {
    let set = with_another_link(usize::MAX);
    assert_eq!(set.install(), Err(Stopped::WhichOther));
    assert_eq!(set.versions(), [Some(NEW), Some(OLD)]);
    assert_eq!(set.bench.keyboard(set.keyboard, |keyboard| keyboard.other_writes), 0);
}

/// A build for each foot, with the version in front.
fn pedals_build() -> PedalsBuild {
    let file = |is_left| sim::firmware_folder::pedal_build([1, 9, 0], is_left);
    PedalsBuild { name: "made up".into(), version: [1, 9, 0], left: file(true), right: file(false) }
}

fn feet(bench: &Bench, version: [u8; 3]) -> [Place; 2] {
    let known = made_up::pedals(times());
    let layers = keyboard(1).firmware.board.layers;
    let chips = [[7; 12], [8; 12]];
    [0, 1].map(|at: usize| {
        let mut foot = Pedals::new(known.known.clone(), layers.clone(), chips[at], times());
        (foot.is_left, foot.version, foot.may_flash) = (at == 0, version, version >= [1, 8, 0]);
        foot.other = (version >= [1, 8, 0]).then(|| OtherFoot { chip: chips[1 - at], version, crc: 1 });
        bench.add_pedals(foot)
    })
}

#[test]
fn each_pedal_gets_its_own() {
    for version in [[1, 8, 0], [1, 7, 0]] {
        let bench = Bench::default();
        let [left, right] = feet(&bench, version);
        let machine = Machine::new(&bench);
        let id = |foot| bench.pedals(foot, |pedals| pedals.serial());
        let is_ready = |id: &str| machine.status(id).is_some_and(|status| status.builds[0].is_some());
        bench.plug(left, machine.number);
        wait_until("the pedals are ready", || is_ready(&id(left)));

        // the user starts it before there's an install
        assert!(!machine.engine.has_pedal_in_bootloader());
        bench.start_bootloader(left);
        wait_until("it's seen", || machine.engine.has_pedal_in_bootloader() && machine.engine.boards().is_empty());
        bench.unplug(left, Power::Goes);
        bench.plug(left, machine.number);
        wait_until("it's back", || is_ready(&id(left)) && !machine.engine.has_pedal_in_bootloader());

        let firmware = Firmware::Pedals(pedals_build());
        let accepted = machine.engine.look_over(&id(left), &firmware).unwrap();
        let by_hand = version < [1, 8, 0];
        assert_eq!(accepted, if by_hand { vec![Remark::ByHand] } else { vec![] });
        let order = Order { board: id(left), firmware, accepted };
        let start = |foot| {
            if by_hand {
                wait_until("the user has to start it", || is_at(&machine, Step::ByHand));
                bench.start_bootloader(foot);
            }
        };
        meanwhile(&machine, &order, || {
            start(left);
            wait_until("the cable has to be moved", || is_at(&machine, Step::MoveCable));
            bench.unplug(left, Power::Goes);
            bench.plug(right, machine.number);
            start(right);
        })
        .unwrap();
        for foot in [left, right] {
            assert_eq!(bench.pedals(foot, |pedals| pedals.version), [1, 9, 0]);
        }
    }
}
