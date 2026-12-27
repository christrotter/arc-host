//! What the strip shows.

use sim::Power;
use wire::signals::{LayerLook, Mouse, Palette, Signal};

use crate::*;

const PALETTE: Palette = Palette { is_rainbow: false, colours: [[1, 2, 3], [4, 5, 6], [7, 8, 9]] };
const TWINKLES: [u64; 6] = [80; 6];

fn look(colour: [u8; 3]) -> Signal {
    Signal::Layer(LayerLook { layer: 4, colour, animation: None })
}

fn colour(wled: &Wled, id: usize) -> Value {
    wled.segment(id)["col"][0].clone()
}

/// The keyboard says something by itself.
fn say(bench: &Bench, keyboard: Place, signals: &[Signal]) {
    bench.say(keyboard, signals.iter().map(Signal::packet).collect());
}

/// Plugs it in, and waits until its strip has answered and it has said its own layer, which it does once it's told of its
/// app layer. What a test has it say comes after that then.
#[track_caller]
fn plug(machine: &Machine, bench: &Bench, keyboard: Place) {
    let told = || machine.has_logged("has no app layer");
    wait_until("the service logs", || machine.folder.join("logs/service.jsonl").exists());
    let before = told();
    machine.plug(bench, keyboard);
    wait_until("its strip has answered", || !machine.status()["wled"]["state"].is_null());
    wait_until("it's told that it has no app layer", || told() > before);
}

fn sleep_in(bench: &Bench, keyboard: Place, palette: Option<Palette>) {
    let said = bench.keyboard(keyboard, |keyboard| keyboard.sleep(palette));
    bench.say(keyboard, said);
}

/// The segments that only show what they did before once the strip wakes: the mouse's, the bezel's top and drag scroll's.
/// The others are told again anyway.
fn others(wled: &Wled) -> [Value; 3] {
    [2, 3, 5].map(|id| wled.segment(id))
}

#[test]
fn the_strip_shows_what_the_keyboard_does() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    plug(&machine, &bench, keyboard);
    say(&bench, keyboard, &[look([10, 20, 30]), Signal::Mouse(Mouse::Toggled), Signal::DragScroll(true)]);
    wait_until("the layer's colour", || colour(&wled, 1) == json!([10, 20, 30]));
    wait_until("the mouse and drag scroll", || wled.segment(2)["fx"] == 12 && wled.segment(5)["on"] == true);
    say(&bench, keyboard, &[Signal::Mouse(Mouse::Off(300)), Signal::DragScroll(false)]);
    wait_until("both go off", || wled.segment(2)["on"] == false && wled.segment(5)["on"] == false);
    wait_until("the app can say that it's fine", || machine.status()["wled"]["state"] == "fine");
    let address = wled.address()[7..].trim_end_matches("/json/state").to_string();
    assert_eq!(machine.status()["wled"], json!({"address": address, "state": "fine", "why": null}));
}

#[test]
fn it_sleeps_with_the_keyboard() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    plug(&machine, &bench, keyboard);
    wled.set(3, "col", json!([[42, 42, 42], [0, 0, 0], [0, 0, 0]]));
    let before = others(&wled);
    sleep_in(&bench, keyboard, Some(PALETTE));
    wait_until("all of it sparkles", || wled.effects() == TWINKLES);
    assert_eq!(wled.segment(3)["col"], json!([[1, 2, 3], [0, 0, 0], [7, 8, 9]]));
    wait_until("the app can say so", || machine.status()["wled"]["why"] == "it's asleep, as the keyboard is");
    // what comes meanwhile waits
    say(&bench, keyboard, &[look([10, 20, 30])]);
    sleep(Duration::from_millis(100));
    assert_eq!(wled.effects(), TWINKLES);
    // the keyboard says its layer again as it wakes
    sleep_in(&bench, keyboard, None);
    wait_until("it's as it was, with the layer of now", || {
        others(&wled) == before && colour(&wled, 1) == json!([0, 20, 30]) && !wled.effects().contains(&80)
    });
    // WLED would fade a segment out as it sparkles
    let posts = wled.state().posts.clone();
    let off = posts.iter().find(|post| post["seg"][0]["id"] == 2 && post["seg"][1]["id"] == 5).unwrap();
    assert_eq!(off["tt"], 0, "those that were off go off at once");
}

/// The old host's strip stayed asleep until the keyboard next slept and woke.
#[test]
fn a_wake_that_gets_lost_doesnt_matter() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    plug(&machine, &bench, keyboard);
    sleep_in(&bench, keyboard, Some(PALETTE));
    wait_until("it sparkles", || wled.effects() == TWINKLES);
    // it wakes, and nobody hears that
    bench.keyboard(keyboard, |keyboard| _ = keyboard.sleep(None));
    wait_until("the keyboard said with its layers that it's awake", || !wled.effects().contains(&80));
}

/// It starts again while the strip sleeps, for an update.
#[test]
fn it_wakes_after_the_service_was_away() {
    let (bench, keyboard, wled) = bench_with_wled();
    let mut machine = Machine::new(&bench);
    plug(&machine, &bench, keyboard);
    wled.set(3, "col", json!([[42, 42, 42], [0, 0, 0], [0, 0, 0]]));
    let before = others(&wled);
    sleep_in(&bench, keyboard, Some(PALETTE));
    wait_until("it sparkles", || wled.effects() == TWINKLES);
    machine.stop();
    assert_eq!(wled.effects(), TWINKLES);
    bench.unplug(keyboard, Power::Goes);
    let data = machine.folder.join("data");
    let again = Machine::with(&bench, Pretend::default(), |config| config.data = data);
    plug(&again, &bench, keyboard);
    wait_until("it's as it was", || others(&wled) == before && !wled.effects().contains(&80));
}

/// The keyboard went to sleep on one computer and woke up on another, which doesn't have what the strip showed before.
#[test]
fn another_computer_can_wake_it() {
    let (bench, keyboard, wled) = bench_with_wled();
    let first = Machine::new(&bench);
    plug(&first, &bench, keyboard);
    sleep_in(&bench, keyboard, Some(PALETTE));
    wait_until("it sparkles", || wled.effects() == TWINKLES);
    bench.unplug(keyboard, Power::Goes);
    let second = Machine::new(&bench);
    plug(&second, &bench, keyboard);
    wait_until("it's awake", || !wled.effects().contains(&80));
    wait_until("it's logged", || second.has_logged("another computer left WLED asleep") == 1);
    say(&bench, keyboard, &[look([10, 20, 30])]);
    wait_until("it shows the layer", || colour(&wled, 1) == json!([10, 20, 30]));

    // back on the first one, what that had saved is too old to be put back
    wled.set(3, "col", json!([[42, 42, 42], [0, 0, 0], [0, 0, 0]]));
    bench.unplug(keyboard, Power::Goes);
    plug(&first, &bench, keyboard);
    say(&bench, keyboard, &[look([30, 20, 10])]);
    wait_until("it shows the layer again", || colour(&wled, 1) == json!([30, 20, 10]));
    assert_eq!(colour(&wled, 3), json!([42, 42, 42]));
}

#[test]
fn a_strip_that_started_again_is_told_everything() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    plug(&machine, &bench, keyboard);
    say(&bench, keyboard, &[look([10, 20, 30]), Signal::Mouse(Mouse::On)]);
    let shows_it = || colour(&wled, 1) == json!([10, 20, 30]) && wled.segment(2)["on"] == true;
    wait_until("it shows the layer and the mouse", shows_it);
    // it has to have been seen before
    sleep(Duration::from_millis(100));
    wled.restart();
    assert_eq!(wled.segment(2)["on"], false);
    wait_until("it shows them again", shows_it);
    let state = || machine.status()["wled"]["state"].clone();
    // it's told only once WLED has answered
    wait_until("it's worth a word", || state() == "warning");
    wait_until("that's only worth a word for a while", || state() == "fine");

    // asleep, it sparkles again
    sleep_in(&bench, keyboard, Some(PALETTE));
    wait_until("it sparkles", || wled.effects() == TWINKLES);
    wled.state().uptime = 1000;
    sleep(Duration::from_millis(100));
    wled.restart();
    wait_until("it sparkles again", || wled.effects() == TWINKLES);
}

/// Nothing piles up while WLED doesn't answer.
#[test]
fn a_strip_that_was_away_shows_the_newest() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    plug(&machine, &bench, keyboard);
    say(&bench, keyboard, &[look([1, 1, 1])]);
    wait_until("it shows the layer", || colour(&wled, 1) == json!([1, 1, 1]));
    wled.state().is_stuck = true;
    for red in 2..100 {
        say(&bench, keyboard, &[look([red, 1, 1])]);
    }
    wait_until("the app can say so", || machine.status()["wled"]["state"] == "trouble");
    let warnings = || machine.log().iter().filter(|line| line["level"] == "warning").count();
    // the app hears it a moment before it's in the log
    wait_until("it's logged", || warnings() > 0);
    assert_eq!(warnings(), 1, "it's logged once");
    wled.state().posts.clear();
    wled.state().is_stuck = false;
    wait_until("it shows the last one", || colour(&wled, 1) == json!([99, 1, 1]));
    let layers = wled.state().posts.iter().filter(|post| post["seg"][0]["id"] == 1).count();
    assert_eq!(layers, 1, "{:?}", wled.state().posts);
    wait_until("the app can say that too", || machine.status()["wled"]["state"] != "trouble");
    wait_until("it's logged", || machine.has_logged("WLED answers again") == 1);
}

#[test]
fn only_the_keyboard_in_use_lights_it() {
    let (bench, keyboard, wled) = bench_with_wled();
    let spare = bench.add_keyboard(made_up::keyboard(2, Times::faster(FAST)));
    let machine = Machine::new(&bench);
    plug(&machine, &bench, keyboard);
    machine.plug(&bench, spare);
    say(&bench, spare, &[look([30, 20, 10])]);
    sleep(Duration::from_millis(100));
    say(&bench, keyboard, &[look([10, 20, 30])]);
    wait_until("it shows the layer of the one in use", || colour(&wled, 1) == json!([10, 20, 30]));
    let posts = json!(wled.state().posts).to_string();
    assert!(!posts.contains("[30,20,10]"), "{posts}");
}

#[test]
fn a_keyboard_without_wled_has_none() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    say(&bench, keyboard, &[look([1, 1, 1])]);
    assert_eq!(machine.status()["wled"], json!({"address": null, "state": null, "why": null}));
}
