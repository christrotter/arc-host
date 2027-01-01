//! What the strip shows.

use sim::Power;
use wire::signals::{LayerLook, Mouse, Palette, Signal, Sleep};

use crate::*;

const PALETTE: Palette = Palette { is_rainbow: false, colours: [[1, 2, 3], [4, 5, 6], [7, 8, 9]] };
const SLEEP: Sleep = Sleep { palette: PALETTE, replace_ms: 10_000, wake_ms: 3000 };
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

fn sleep_in(bench: &Bench, keyboard: Place, sleep: Option<Sleep>) {
    let said = bench.keyboard(keyboard, |keyboard| keyboard.sleep(sleep));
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
    machine.plug(&bench, keyboard);
    say(&bench, keyboard, &[look([10, 20, 30]), Signal::Mouse(Mouse::Toggled), Signal::DragScroll(true)]);
    wait_until("the layer's colour", || colour(&wled, 1) == json!([10, 20, 30]));
    wait_until("the mouse and drag scroll", || wled.segment(2)["fx"] == 12 && wled.segment(5)["on"] == true);
    say(&bench, keyboard, &[Signal::Mouse(Mouse::Off(300)), Signal::DragScroll(false)]);
    wait_until("both go off", || wled.segment(2)["on"] == false && wled.segment(5)["on"] == false);
    wait_until("the app can say that it's fine", || machine.status()["wled"]["state"] == "fine");
    let address = wled.address()[7..].trim_end_matches("/json/state").to_string();
    assert_eq!(machine.status()["wled"], json!({"address": address, "state": "fine", "why": null}));
}

/// Only the mouse layer that's locked on shows, not the one that comes and goes as a ball moves.
#[test]
fn moving_the_mouse_shows_nothing() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    let lit = |wled: &Wled| {
        let state = wled.state();
        let mut segments = state.posts.iter().filter_map(|post| post["seg"].as_array()).flatten();
        segments.any(|segment| segment["id"] == 2 && segment["on"] == true)
    };
    say(&bench, keyboard, &[Signal::Mouse(Mouse::On), look([10, 20, 30])]);
    wait_until("the layer's colour", || colour(&wled, 1) == json!([10, 20, 30]));
    say(&bench, keyboard, &[Signal::Mouse(Mouse::Off(300)), Signal::DragScroll(true)]);
    wait_until("drag scroll", || wled.segment(5)["on"] == true);
    assert!(!lit(&wled));
    say(&bench, keyboard, &[Signal::Mouse(Mouse::Toggled)]);
    wait_until("it's locked on", || wled.segment(2)["on"] == true);
    say(&bench, keyboard, &[Signal::Mouse(Mouse::On)]);
    wait_until("it's only moving again", || wled.segment(2)["on"] == false);
}

#[test]
fn it_sleeps_with_the_keyboard() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    wled.set(3, "col", json!([[42, 42, 42], [0, 0, 0], [0, 0, 0]]));
    let before = others(&wled);
    sleep_in(&bench, keyboard, Some(SLEEP));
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
    // as long as on the keyboard: led by led in 10 s, and back with a fade of 3 s
    let how = |sleeps: bool| {
        let is_it =
            |post: &&Value| post["seg"][0]["fx"] == 80 && sleeps || post["bs"] == 0 && post["tt"] != 0 && !sleeps;
        posts.iter().filter(is_it).map(|post| (post["tt"].clone(), post["bs"].clone())).collect::<Vec<_>>()
    };
    assert_eq!(how(true), [(json!(100), json!(1))], "once, though the keyboard says it twice");
    assert_eq!(how(false), [(json!(30), json!(0))]);
}

/// Firmware before 6.4 doesn't say how long it takes, as it does it at once.
#[test]
fn it_sleeps_with_older_firmware() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    sleep_in(&bench, keyboard, Some(Sleep { replace_ms: 0, wake_ms: 0, ..SLEEP }));
    wait_until("it sparkles", || wled.effects() == TWINKLES);
    let posts = wled.state().posts.clone();
    let asleep = posts.iter().find(|post| post["seg"][0]["fx"] == 80).unwrap();
    assert_eq!((&asleep["tt"], &asleep["bs"]), (&json!(20), &Value::Null));
    sleep_in(&bench, keyboard, None);
    wait_until("it's awake", || !wled.effects().contains(&80));
}

/// The old host's strip stayed asleep until the keyboard next slept and woke.
#[test]
fn a_wake_that_gets_lost_doesnt_matter() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    sleep_in(&bench, keyboard, Some(SLEEP));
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
    machine.plug(&bench, keyboard);
    wled.set(3, "col", json!([[42, 42, 42], [0, 0, 0], [0, 0, 0]]));
    let before = others(&wled);
    sleep_in(&bench, keyboard, Some(SLEEP));
    wait_until("it sparkles", || wled.effects() == TWINKLES);
    machine.stop();
    assert_eq!(wled.effects(), TWINKLES);
    bench.unplug(keyboard, Power::Goes);
    let data = machine.folder.join("data");
    let again = Machine::with(&bench, Pretend::default(), |config| config.data = data);
    again.plug(&bench, keyboard);
    wait_until("it's as it was", || others(&wled) == before && !wled.effects().contains(&80));
}

/// The keyboard went to sleep on one computer and woke up on another, which doesn't have what the strip showed before.
#[test]
fn another_computer_can_wake_it() {
    let (bench, keyboard, wled) = bench_with_wled();
    let first = Machine::new(&bench);
    first.plug(&bench, keyboard);
    sleep_in(&bench, keyboard, Some(SLEEP));
    wait_until("it sparkles", || wled.effects() == TWINKLES);
    bench.unplug(keyboard, Power::Goes);
    let second = Machine::new(&bench);
    second.plug(&bench, keyboard);
    wait_until("it's awake", || !wled.effects().contains(&80));
    assert_eq!(second.has_logged("another computer left WLED asleep"), 1);
    say(&bench, keyboard, &[look([10, 20, 30])]);
    wait_until("it shows the layer", || colour(&wled, 1) == json!([10, 20, 30]));

    // back on the first one, what that had saved is too old to be put back
    wled.set(3, "col", json!([[42, 42, 42], [0, 0, 0], [0, 0, 0]]));
    bench.unplug(keyboard, Power::Goes);
    first.plug(&bench, keyboard);
    say(&bench, keyboard, &[look([30, 20, 10])]);
    wait_until("it shows the layer again", || colour(&wled, 1) == json!([30, 20, 10]));
    assert_eq!(colour(&wled, 3), json!([42, 42, 42]));
}

#[test]
fn a_strip_that_started_again_is_told_everything() {
    let (bench, keyboard, wled) = bench_with_wled();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    say(&bench, keyboard, &[look([10, 20, 30]), Signal::Mouse(Mouse::Toggled)]);
    let shows_it = || colour(&wled, 1) == json!([10, 20, 30]) && wled.segment(2)["on"] == true;
    wait_until("it shows the layer and the mouse", shows_it);
    // it has to have been seen before
    sleep(Duration::from_millis(100));
    wled.restart();
    assert_eq!(wled.segment(2)["on"], false);
    wait_until("it shows them again", shows_it);
    let state = || machine.status()["wled"]["state"].clone();
    assert_eq!(state(), "warning");
    wait_until("that's only worth a word for a while", || state() == "fine");

    // asleep, it sparkles again
    sleep_in(&bench, keyboard, Some(SLEEP));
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
    machine.plug(&bench, keyboard);
    say(&bench, keyboard, &[look([1, 1, 1])]);
    wait_until("it shows the layer", || colour(&wled, 1) == json!([1, 1, 1]));
    wled.state().is_stuck = true;
    for red in 2..100 {
        say(&bench, keyboard, &[look([red, 1, 1])]);
    }
    wait_until("the app can say so", || machine.status()["wled"]["state"] == "trouble");
    let warnings = || machine.log().iter().filter(|line| line["level"] == "warning").count();
    // the app can say so a moment before the log does
    wait_until("it's logged", || warnings() > 0);
    wled.state().posts.clear();
    wled.state().is_stuck = false;
    wait_until("it shows the last one", || colour(&wled, 1) == json!([99, 1, 1]));
    let layers = wled.state().posts.iter().filter(|post| post["seg"][0]["id"] == 1).count();
    assert_eq!(layers, 1);
    wait_until("the app can say that too", || machine.status()["wled"]["state"] != "trouble");
    assert_eq!(warnings(), 1, "it's logged once");
    assert_eq!(machine.has_logged("WLED answers again"), 1);
}

#[test]
fn only_the_keyboard_in_use_lights_it() {
    let (bench, keyboard, wled) = bench_with_wled();
    let spare = bench.add_keyboard(made_up::keyboard(2, Times::faster(FAST)));
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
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
