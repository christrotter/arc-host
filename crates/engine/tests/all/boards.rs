//! Which boards there are, which keyboard is in use, and what happens as they come and go.

use engine::drives::Drives;
use engine::usb::{Found, Link, Usb};
use sim::{Fate, Power};

use crate::*;

fn active(machine: &Machine) -> Vec<String> {
    machine.engine.boards().into_iter().filter(|board| board.is_active).filter_map(|board| board.id).collect()
}

/// Whether a keyboard shows that a computer's there, and whether it's told that another keyboard is in use.
fn has_host(bench: &Bench, keyboard: Place) -> (bool, bool) {
    bench.keyboard(keyboard, |keyboard| keyboard.has_host(Instant::now()))
}

#[test]
fn one_keyboard_at_a_time_is_in_use() {
    let bench = Bench::default();
    let [one, two] = [1, 2].map(|number| bench.add_keyboard(made_up::keyboard(number, times())));
    let machine = Machine::new(&bench);
    machine.front("com.example.atlas", None);
    let first = machine.plug(&bench, one);
    assert_eq!(active(&machine), [first.as_str()], "the only one is");
    let second = machine.plug(&bench, two);
    assert_eq!(active(&machine), [first.as_str()], "another one doesn't take over");
    let has_app_layer = |place| bench.keyboard(place, |keyboard| !keyboard.app_layer().entries.is_empty());
    wait_until("only the one in use has the app layer", || has_app_layer(one) && !has_app_layer(two));
    wait_until("both know which it is", || {
        has_host(&bench, one) == (true, false) && has_host(&bench, two) == (false, true)
    });

    // the user picks the other one
    machine.engine.pick(Some(second.clone()));
    assert_eq!(active(&machine), [second.as_str()]);
    wait_until("the app layer moves with that", || !has_app_layer(one) && has_app_layer(two));
    wait_until("both know that", || has_host(&bench, one) == (false, true) && has_host(&bench, two) == (true, false));

    bench.unplug(two, Power::Goes);
    wait_until("the one that's left takes over", || active(&machine) == [first.as_str()]);
    machine.plug(&bench, two);
    assert_eq!(active(&machine), [second.as_str()], "the picked one is in use whenever it's there");
}

/// The boards are let go one after another, and the last one isn't in use because it's the only one left.
#[test]
fn letting_go_of_two_keyboards_changes_nothing() {
    // whichever of them goes first, when the engine stops and when another program gets the boards
    for (slow, is_stop) in [(0, true), (1, true), (0, false), (1, false)] {
        let bench = Bench::default();
        let places = [1, 2].map(|number| bench.add_keyboard(made_up::keyboard(number, times())));
        let machine = Machine::new(&bench);
        let first = machine.plug(&bench, places[0]);
        let second = machine.plug(&bench, places[1]);
        assert_eq!(active(&machine), [first.as_str()]);
        let before = machine.logged().len();
        // its thread can't end before this packet has gone
        bench.on_packet(move |place, _| {
            if place == places[slow] {
                sleep(Duration::from_millis(60));
            }
            Fate::Arrives
        });
        if is_stop {
            machine.engine.stop();
        } else {
            machine.engine.stay_away(Some("another program has them".into()));
        }
        machine.wait_until_gone();
        let case = format!("slow: {slow}, stop: {is_stop}");
        assert_eq!(machine.logged()[before..], ["no keyboard is in use now"], "{case}");
        let kept: Value = serde_json::from_slice(&std::fs::read(machine.folder.join("boards.json")).unwrap()).unwrap();
        assert_eq!(kept["last"], json!(first), "{case}, and not {second}");
    }
}

/// A computer that takes a moment to open a board, as real ones do.
struct Slow<T>(T);

impl<T: Usb> Usb for Slow<T> {
    fn boards(&mut self) -> Result<Vec<Found>, String> {
        self.0.boards()
    }

    fn open(&mut self, board: &Found) -> Result<Arc<dyn Link>, String> {
        sleep(Duration::from_millis(30));
        self.0.open(board)
    }

    fn drives(&self) -> Arc<dyn Drives> {
        self.0.drives()
    }
}

/// They're opened one after another, and the first isn't in use because it's the only one so far.
#[test]
fn starting_with_two_keyboards_goes_on_with_the_last_one() {
    for last in [0, 1] {
        let bench = Bench::default();
        let places = [1, 2].map(|number| bench.add_keyboard(made_up::keyboard(number, times())));
        let machine = Machine::new(&bench);
        let id = machine.plug(&bench, places[last]);
        let other = machine.plug(&bench, places[1 - last]);
        machine.engine.stop();

        let (computer, host) = (bench.add_computer(), Arc::new(Ears::default()));
        for place in places {
            bench.unplug(place, Power::Goes);
            bench.plug(place, computer.number());
        }
        let folder = machine.folder.clone();
        let engine = Engine::start(Slow(computer), host.clone(), Timing::faster(FAST), folder, Limits::default());
        wait_until("both are ready", || {
            engine.boards().iter().filter(|board| board.stage == Stage::Ready).count() == 2
        });
        engine.stop();
        let in_use = |event: &Event| match event {
            Event::Log { board, text, .. } if text == "this keyboard is in use now" => board.clone(),
            _ => None,
        };
        let used: Vec<_> = host.0.lock().unwrap().iter().filter_map(in_use).collect();
        assert_eq!(used, [id], "last: {last}, and never {other}");
    }
}

#[test]
fn the_cable_can_be_in_either_half() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    machine.save(&id, &[machine.change(&id, "_NAV", "R_R1_C4", "KC_F9")]).unwrap();
    wait_until("the other half has it too", || bench.keyboard(keyboard, |keyboard| keyboard.has_copied()));
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    bench.keyboard(keyboard, |keyboard| keyboard.swap_cable());
    assert_eq!(machine.plug(&bench, keyboard), id, "it's the same keyboard");
    assert_eq!(machine.key(&id, "_NAV", "R_R1_C4"), "KC_F9");
    let status = machine.status(&id).unwrap();
    assert_ne!(status.serial, id, "it's plugged in at the right half");
    assert!(status.is_active);
}

#[test]
fn firmware_that_is_too_old_is_left_alone() {
    let bench = Bench::default();
    let mut old = made_up::keyboard(1, times());
    old.firmware.version = [5, 47, 9];
    let keyboard = bench.add_keyboard(old);
    let packets = Arc::new(Mutex::new(Vec::new()));
    let seen = packets.clone();
    bench.on_packet(move |_, packet| {
        seen.lock().unwrap().push(packet[2]);
        Fate::Arrives
    });
    let machine = Machine::new(&bench);
    bench.plug(keyboard, machine.number);
    let is_told = |status: &Status| matches!(&status.stage, Stage::Trouble(why) if why.contains("older than 5.48"));
    wait_until("the app can say so", || machine.engine.boards().iter().any(is_told));
    sleep(Duration::from_millis(100));
    let packets = packets.lock().unwrap();
    assert!(packets.iter().all(|kind| *kind == wire::packet::Kind::Ident as u8), "{packets:?}");
    assert_eq!(machine.logged().iter().filter(|text| text.contains("older")).count(), 1, "it's logged once");
}

/// Connecting and unplugging at bad moments left threads behind in the old host (its issues 3 and 4). Stopping waits for
/// all of them, so this would never end.
#[test]
fn every_thread_ends() {
    let (bench, keyboard) = bench();
    let pedals = bench.add_pedals(made_up::pedals(times()));
    let machine = Machine::new(&bench);
    for wait in (0..40).chain([80, 120, 160]) {
        bench.plug(keyboard, machine.number);
        bench.plug(pedals, machine.number);
        sleep(Duration::from_millis(3 * wait));
        bench.unplug(keyboard, if wait % 2 == 0 { Power::Goes } else { Power::Stays });
        bench.unplug(pedals, Power::Stays);
    }
    machine.wait_until_gone();
    // and it works as if nothing had happened
    let id = machine.plug(&bench, keyboard);
    machine.save(&id, &[machine.change(&id, "_NAV", "R_R1_C4", "KC_F9")]).unwrap();
    let start = Instant::now();
    machine.engine.stop();
    assert!(start.elapsed() < Duration::from_secs(1), "it took {:?}", start.elapsed());
}

#[test]
fn stopping_waits_for_a_save() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    machine.front("com.example.atlas", None);
    let id = machine.plug(&bench, keyboard);
    let has_app_layer = || bench.keyboard(keyboard, |keyboard| !keyboard.app_layer().entries.is_empty());
    wait_until("it has the app layer", has_app_layer);
    // its first layers.bin would look like the save's
    wait_until_settled(&bench, keyboard);
    let change = wire::files::Change::read(&machine.change(&id, "_NAV", "R_R1_C4", "KC_F9")).unwrap();
    let is_writing = Arc::new(Mutex::new(false));
    let seen = is_writing.clone();
    bench.on_packet(move |_, packet| {
        *seen.lock().unwrap() |= packet[2..4] == [wire::packet::Kind::Files as u8, 5];
        Fate::Arrives
    });
    std::thread::scope(|scope| {
        let saving = scope.spawn(|| machine.engine.save(&id, vec![change]));
        wait_until("a file is on its way", || *is_writing.lock().unwrap());
        machine.engine.stop();
        saving.join().unwrap().unwrap();
    });
    assert!(texts(&bench, keyboard)["layers.json"].contains("KC_F9"));
    assert!(!has_app_layer(), "nobody would change it any more");
}

/// The old host, for one, has the boards to itself while it runs.
#[test]
fn boards_can_be_left_to_another_program() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    machine.front("com.example.atlas", None);
    let id = machine.plug(&bench, keyboard);
    let app_layer = || bench.keyboard(keyboard, |keyboard| keyboard.app_layer().clone());
    wait_until("it has the app layer", || !app_layer().entries.is_empty());
    machine.engine.stay_away(Some("the old app is running".into()));
    machine.wait_until_gone();
    let packets = Arc::new(AtomicU32::new(0));
    let count = packets.clone();
    bench.on_packet(move |_, _| {
        count.fetch_add(1, Ordering::Relaxed);
        Fate::Arrives
    });
    sleep(Duration::from_millis(100));
    assert_eq!(packets.load(Ordering::Relaxed), 0);
    assert!(!app_layer().entries.is_empty(), "what it shows is up to the other one now");
    assert_eq!(machine.engine.away().unwrap(), "the old app is running");
    machine.engine.stay_away(None);
    assert_eq!(machine.wait_for(&bench, keyboard), id);
}

#[test]
fn only_the_named_board_is_opened() {
    let bench = Bench::default();
    let [one, two] = [1, 2].map(|number| bench.add_keyboard(made_up::keyboard(number, times())));
    let only = vec![bench.keyboard(two, |keyboard| keyboard.serial())];
    let machine = Machine::with(&bench, Timing::faster(FAST), Limits { only: Some(only), away: None });
    bench.plug(one, machine.number);
    let id = machine.plug(&bench, two);
    sleep(Duration::from_millis(50));
    let boards = machine.engine.boards();
    assert_eq!(boards.iter().map(|board| board.id.clone()).collect::<Vec<_>>(), [Some(id)]);
}
