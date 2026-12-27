//! What the boards are told and say: app layers, the pedals' keys, the time, meetings, and what passes from one board to
//! another.

use model::{LayerField, PartField, PartId};
use sim::{Fate, Power};
use wire::ident::Product;
use wire::layer_cells::read_layer;
use wire::numbers::{Field, Given, Number};
use wire::packet::{Kind, Packet};
use wire::pedals::read_block;
use wire::push::Push;
use wire::signals::{Meeting, OnOff, Signal, Volume};

use crate::*;

/// The packets that begin and end an app layer on its way to the keyboard, and where the first one's sum is.
const BEGIN: [u8; 2] = if HAS_LAYER_FILES { [Kind::Layers as u8, 8] } else { [Kind::Profile as u8, 1] };
const END: [u8; 2] = if HAS_LAYER_FILES { [Kind::Layers as u8, 10] } else { [Kind::Profile as u8, 3] };

/// What the pedals have on each of their layers, however they take them.
fn theirs(pedals: &Pedals) -> BTreeMap<u8, Given> {
    if pedals.version >= [2, 0, 0] {
        let all = pedals.cells().into_iter().map(|cells| read_layer(Product::Pedals, &cells).unwrap());
        return (0..).zip(all).collect();
    }
    read_block(pedals.block()).unwrap_or_default()
}

/// Whether they have what this keyboard's setup says, on all of its own layers.
fn have_it(machine: &Machine, pedals: &Pedals, id: &str) -> bool {
    let (Some(known), setup) = (machine.engine.pedals(), machine.setup(id)) else { return false };
    if !known.takes_layers {
        return pedals.block() == setup.block(&known);
    }
    let cells = pedals.cells();
    setup.pedal_layers(&known).into_iter().all(|(layer, wanted)| cells[layer as usize] == wanted)
}

fn label_of(pedals: &Pedals, place: u8) -> Option<String> {
    if pedals.version < [2, 0, 0] {
        return label(pedals.app_layer().clone());
    }
    match theirs(pedals)[&place].get(&Field::Own(LayerField::Label))? {
        Number::Label(text) => Some(String::from_utf8_lossy(text).trim_end_matches('\0').to_string()),
        other => panic!("{other:?} isn't a label"),
    }
}

fn label(push: Push) -> Option<String> {
    (push != Push::default()).then(|| String::from_utf8_lossy(&push.label).trim_end_matches('\0').to_string())
}

fn app_layer(name: &str, matches: Value) -> Value {
    let settings = json!({"label": name, "colour": "BLUE"});
    json!({"layer": name, "was": null, "now": {"when": {"match": matches}, "settings": settings}})
}

/// A machine with a keyboard that has a layer for a browser, for a site in it, and for an editor.
fn with_apps(bench: &Bench, keyboard: Place) -> (Machine, String) {
    let machine = Machine::new(bench);
    let id = machine.plug(bench, keyboard);
    machine.save(&id, &app_layers()).unwrap();
    (machine, id)
}

fn app_layers() -> [Value; 3] {
    [
        app_layer("Browser", json!([{"bundleId": "com.example.browser"}])),
        app_layer("Site", json!([{"domain": "docs.example.net"}])),
        app_layer("Editor", json!([{"bundleId": "com.example.editor"}])),
    ]
}

/// The app layers that a board was given, and whether that was timed.
fn pushed(machine: &Machine, id: &str) -> Vec<(Option<String>, bool)> {
    let given = |event| match event {
        Event::Pushed { board, layer, ms } if board == id => Some((layer, ms.is_some())),
        _ => None,
    };
    machine.events().into_iter().filter_map(given).collect()
}

#[test]
fn the_app_in_front_gives_the_layer() {
    let (bench, keyboard) = bench();
    let pedals = bench.add_pedals(pedals());
    let (machine, id) = with_apps(&bench, keyboard);
    let place = machine.setup(&id).board.app_place().unwrap();
    bench.plug(pedals, machine.number);
    let is = |name: Option<&str>| {
        let theirs = bench.pedals(pedals, |pedals| label_of(pedals, place));
        app_label(&bench, keyboard).as_deref() == name && theirs.as_deref() == name
    };
    machine.front("com.example.editor", None);
    wait_until("both have the editor's", || is(Some("Editor")));
    machine.front("com.example.browser", None);
    wait_until("both have the browser's", || is(Some("Browser")));
    machine.front("com.example.browser", Some("docs.example.net"));
    wait_until("both have the site's", || is(Some("Site")));
    machine.front("com.example.other", None);
    wait_until("both have none", || is(None));
    wait_until("the app says so", || machine.status(&id).unwrap().app_layer.is_none());

    // an edit to the layer that's on shows at once
    machine.front("com.example.editor", None);
    wait_until("both have the editor's", || is(Some("Editor")));
    let label = json!({"layer": "Editor", "field": "label", "was": "Editor", "now": "Edits"});
    machine.save(&id, &[label]).unwrap();
    wait_until("both have the new label", || is(Some("Edits")));

    // and each switch was timed
    let name = |name: &str| Some(name.to_string());
    let edited = [(name("Editor"), true), (name("Editor"), false)];
    let switches = [(None, false), (name("Editor"), true), (name("Browser"), true), (name("Site"), true), (None, true)];
    assert_eq!(pushed(&machine, &id), [&switches[..], &edited].concat());
}

/// A board also gets or loses an app layer long after something came to be in front.
#[test]
fn only_an_app_switch_is_timed() {
    let bench = Bench::default();
    let [one, two] = [1, 2].map(|number| bench.add_keyboard(keyboard(number)));
    let (machine, first) = with_apps(&bench, one);
    let second = machine.plug(&bench, two);
    machine.save(&second, &app_layers()).unwrap();
    let has = |keyboard, name: Option<&str>| app_label(&bench, keyboard).as_deref() == name;
    machine.front("com.example.editor", None);
    wait_until("the one in use has the editor's", || has(one, Some("Editor")));
    machine.engine.pick(Some(second.clone()));
    wait_until("only the other one has it", || has(one, None) && has(two, Some("Editor")));
    machine.engine.stop();
    let editor = || Some("Editor".to_string());
    assert_eq!(pushed(&machine, &first), [(None, false), (editor(), true), (None, false)]);
    assert_eq!(pushed(&machine, &second), [(None, false), (editor(), false), (None, false)]);
}

/// Before the keyboard's own keycodes and files are known, an app layer would lack keys (the old host's issues 22 and
/// 57).
#[test]
fn nothing_is_shown_until_the_setup_is_there() {
    let (bench, keyboard) = bench();
    let packets = Arc::new(Mutex::new(Vec::new()));
    let seen = packets.clone();
    bench.on_packet(move |_, packet| {
        seen.lock().unwrap().push(*packet);
        Fate::Arrives
    });
    let machine = Machine::new(&bench);
    machine.front("com.example.atlas", None);
    let id = machine.plug(&bench, keyboard);
    wait_until("it has the app layer", || machine.status(&id).unwrap().app_layer.is_some());
    let expected = machine.setup(&id);
    let front = Front { bundle_id: Some("com.example.atlas".into()), ..Default::default() };
    let expected = expected.app_layer(&front, None);
    match HAS_LAYER_FILES {
        true => assert!(bench.keyboard(keyboard, |keyboard| keyboard.cells().contains(&expected.cells))),
        false => assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.app_layer().clone()), expected.push),
    }
    let begun = packets.lock().unwrap().iter().filter(|packet| packet[2..4] == BEGIN).count();
    assert_eq!(begun, 1, "it's pushed once, and right");
}

/// A keyboard that comes to be in use before its own setup is known doesn't get the last one's app layer.
#[test]
fn a_keyboard_never_gets_anothers_app_layer() {
    let bench = Bench::default();
    let [one, two] = [1, 2].map(|number| bench.add_keyboard(keyboard(number)));
    let (machine, _) = with_apps(&bench, one);
    machine.front("com.example.editor", None);
    wait_until("the first one has the editor's", || app_label(&bench, one).as_deref() == Some("Editor"));
    let second = bench.keyboard(two, |keyboard| keyboard.id());
    machine.engine.pick(Some(second.clone()));
    let pushed = Arc::new(Mutex::new(Vec::new()));
    let seen = pushed.clone();
    bench.on_packet(move |to, packet| {
        if to == two && packet[2..4] == BEGIN {
            seen.lock().unwrap().push(packet[if HAS_LAYER_FILES { 8..12 } else { 12..20 }].to_vec());
        }
        Fate::Arrives
    });
    machine.plug(&bench, two);
    assert!(machine.status(&second).unwrap().is_active);
    wait_until("it was told", || !pushed.lock().unwrap().is_empty());
    assert!(
        matches!(&pushed.lock().unwrap()[..], [one] if one.iter().all(|byte| *byte == 0)),
        "it has no layer for the editor"
    );
}

#[test]
fn a_push_that_gets_lost_is_sent_again() {
    let (bench, keyboard) = bench();
    let (machine, _) = with_apps(&bench, keyboard);
    let mut left = 4;
    // the first tries are lost, and then the first one of the next look
    bench.on_packet(move |_, packet| {
        if packet[2..4] == END && left > 0 {
            left -= 1;
            return if left % 2 == 0 { Fate::IsLost } else { Fate::ReplyIsLost };
        }
        Fate::Arrives
    });
    machine.front("com.example.editor", None);
    wait_until("it has it even so", || app_label(&bench, keyboard).as_deref() == Some("Editor"));
}

/// The keyboard shows the last one, however fast they follow each other.
#[test]
fn the_newest_app_wins() {
    let (bench, keyboard) = bench();
    let (machine, id) = with_apps(&bench, keyboard);
    for _ in 0..50 {
        for app in ["com.example.browser", "com.example.other", "com.example.editor"] {
            machine.front(app, None);
        }
    }
    wait_until("it's the editor's", || app_label(&bench, keyboard).as_deref() == Some("Editor"));
    sleep(Duration::from_millis(50));
    assert_eq!(app_label(&bench, keyboard).as_deref(), Some("Editor"));
    assert_eq!(machine.status(&id).unwrap().app_layer.as_deref(), Some("Editor"));
}

/// An app layer that another computer left on goes.
#[test]
fn a_layer_from_another_computer_goes() {
    let (bench, keyboard) = bench();
    let (first, id) = with_apps(&bench, keyboard);
    first.front("com.example.editor", None);
    wait_until("it has the editor's", || app_label(&bench, keyboard).is_some());
    bench.unplug(keyboard, Power::Stays);
    assert!(app_label(&bench, keyboard).is_some(), "it stays on by itself");
    let second = Machine::new(&bench);
    assert_eq!(second.plug(&bench, keyboard), id);
    wait_until("it goes", || app_label(&bench, keyboard).is_none());
}

#[test]
fn the_pedals_get_their_keys() {
    let bench = Bench::default();
    let [one, two] = [1, 2].map(|number| bench.add_keyboard(keyboard(number)));
    let pedals = bench.add_pedals(pedals());
    let machine = Machine::new(&bench);
    bench.plug(pedals, machine.number);
    let first = machine.plug(&bench, one);
    let theirs = || bench.pedals(pedals, |pedals| theirs(pedals));
    let have = |id: &str| bench.pedals(pedals, |pedals| have_it(&machine, pedals, id));
    wait_until("they have the keyboard's", || have(&first));

    // a change to one of them, while another one is held down
    let before = theirs();
    bench.pedals(pedals, |pedals| pedals.hold_a_pedal(true));
    machine.save(&first, &[machine.change(&first, "_NAV", "PEDAL_L_TOE", "KC_F9")]).unwrap();
    sleep(Duration::from_millis(30));
    assert_eq!(theirs(), before, "it waits for the pedal");
    // and another one while that's still waiting
    machine.save(&first, &[machine.change(&first, "_NAV", "PEDAL_L_LEFT", "KC_F8")]).unwrap();
    bench.pedals(pedals, |pedals| pedals.hold_a_pedal(false));
    wait_until("they have both changes", || have(&first));
    assert_ne!(theirs(), before);

    // another keyboard has another setup
    let second = machine.plug(&bench, two);
    machine.engine.pick(Some(second.clone()));
    wait_until("they have the other keyboard's", || have(&second));
    // and they keep it when there's no keyboard
    let kept = theirs();
    bench.unplug(one, Power::Goes);
    wait_until("the first one is gone", || machine.status(&first).is_none());
    bench.unplug(two, Power::Goes);
    sleep(Duration::from_millis(150));
    assert_eq!(theirs(), kept);
    // nor do they lose it with their power
    bench.unplug(pedals, Power::Goes);
    assert_eq!(theirs(), kept);
}

/// Packets get lost on the way to the pedals too.
#[test]
fn their_keys_get_there_in_packets_that_get_lost() {
    let (bench, keyboard) = bench();
    let pedals = bench.add_pedals(pedals());
    let mut count = 0;
    bench.on_packet(move |board, packet| {
        if board != pedals || ![Kind::PedalLayers as u8, Kind::Layers as u8].contains(&packet[2]) {
            return Fate::Arrives;
        }
        count += 1;
        match count % 5 {
            0 => Fate::IsLost,
            3 => Fate::ReplyIsLost,
            _ => Fate::Arrives,
        }
    });
    let machine = Machine::new(&bench);
    bench.plug(pedals, machine.number);
    let id = machine.plug(&bench, keyboard);
    wait_until("they have them", || bench.pedals(pedals, |pedals| have_it(&machine, pedals, &id)));
}

/// The boards get their new firmware one at a time, so each has to work with the other's old one.
#[test]
fn one_board_can_be_older_than_the_other() {
    let bench = Bench::default();
    let keyboard = bench.add_keyboard(keyboard(1));
    let other = if HAS_LAYER_FILES { made_up::pedals(times()) } else { made_up::new_pedals(times()) };
    let pedals = bench.add_pedals(other);
    let (machine, id) = with_apps(&bench, keyboard);
    let place = machine.setup(&id).board.app_place().unwrap();
    bench.plug(pedals, machine.number);
    wait_until("they have the keyboard's", || bench.pedals(pedals, |pedals| have_it(&machine, pedals, &id)));
    machine.save(&id, &[machine.change(&id, "_NAV", "PEDAL_L_TOE", "KC_F9")]).unwrap();
    let toe = Field::Of(PartId::from_name("PEDAL_L_TOE").unwrap(), PartField::Key);
    let nav = machine.setup(&id).board.layer("_NAV").unwrap();
    let has = || bench.pedals(pedals, |pedals| theirs(pedals)[&nav].get(&toe) == Some(&Number::Keycode(0x0042)));
    wait_until("they have the change", has);

    let is = |name: Option<&str>| {
        let theirs = bench.pedals(pedals, |pedals| label_of(pedals, place));
        app_label(&bench, keyboard).as_deref() == name && theirs.as_deref() == name
    };
    machine.front("com.example.editor", None);
    wait_until("both have the editor's", || is(Some("Editor")));
    machine.front("com.example.other", None);
    wait_until("both have none", || is(None));
}

#[test]
fn layers_and_keys_pass_between_the_boards() {
    let bench = Bench::default();
    let [one, two] = [1, 2].map(|number| bench.add_keyboard(keyboard(number)));
    let pedals = bench.add_pedals(pedals());
    let machine = Machine::new(&bench);
    bench.plug(pedals, machine.number);
    machine.plug(&bench, one);
    machine.plug(&bench, two);
    let follows = || bench.pedals(pedals, |pedals| pedals.follows(Instant::now()));
    let nav = 4;
    let say = |place, is_on| {
        let packets = bench.keyboard(place, |keyboard| keyboard.set_layer(nav, is_on));
        bench.say(place, packets);
    };
    say(one, true);
    wait_until("the pedals are on _NAV too", || follows() == Some(1 << nav));
    say(one, false);
    wait_until("and off it", || follows() == Some(0));
    let passed = Arc::new(Mutex::new(Vec::new()));
    let seen = passed.clone();
    bench.on_packet(move |to, packet| {
        if to == pedals && packet[2] == 0x14 {
            seen.lock().unwrap().push(packet[4..8].to_vec());
        }
        Fate::Arrives
    });
    say(two, true);
    wait_until("the keyboard in use says its layers again", || passed.lock().unwrap().len() >= 3);
    bench.off_packet();
    assert!(passed.lock().unwrap().iter().all(|on| *on == [0; 4]), "the other keyboard's layers don't count");

    // a pedal that turns a layer on
    let key = |is_pressed| bench.pedals(pedals, |pedals| pedals.layer_key(is_pressed, 1, nav));
    let is_on = |place| bench.keyboard(place, |keyboard| keyboard.layers().contains(&nav));
    bench.say(pedals, vec![key(true)]);
    wait_until("the keyboard has the layer on", || is_on(one));
    bench.say(pedals, vec![key(false)]);
    wait_until("and off", || !is_on(one));
}

#[test]
fn the_keyboard_is_told_the_time_and_how_a_meeting_stands() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    wait_until("it has the time", || bench.keyboard(keyboard, |keyboard| keyboard.clock().is_some()));
    let clock = bench.keyboard(keyboard, |keyboard| keyboard.clock().unwrap());
    assert_eq!(clock[4..11], [26, 12, 25, 5, 9, 30, 15]);

    let meeting = Meeting { app: 4, mic: OnOff::Live, camera: OnOff::Off };
    machine.engine.set_meeting(meeting);
    wait_until("it knows about the meeting", || bench.keyboard(keyboard, |keyboard| keyboard.meeting() == meeting));
    machine.engine.set_meeting(Meeting::default());
    let is_over = || bench.keyboard(keyboard, |keyboard| keyboard.meeting() == Meeting::default());
    wait_until("it knows that it's over", is_over);
}

#[test]
fn the_keyboard_is_told_how_loud_the_computer_is() {
    let (bench, _) = bench();
    let [older, newer] =
        [made_up::new_keyboard(5, Times::faster(FAST)), made_up::newest_keyboard(6, Times::faster(FAST))]
            .map(|keyboard| bench.add_keyboard(keyboard));
    let told = Arc::new(Mutex::new(Vec::new()));
    let seen = told.clone();
    bench.on_packet(move |to, packet| {
        if packet[2] == 0x19 {
            seen.lock().unwrap().push(to);
        }
        Fate::Arrives
    });
    let machine = Machine::new(&bench);
    let half = Some(Volume { level: 128, is_muted: false });
    machine.engine.set_volume(half);
    let knows = |volume| bench.keyboard(newer, |keyboard| keyboard.volume(Instant::now())) == volume;
    machine.plug(&bench, newer);
    wait_until("it knows how loud it is", || knows(half));
    let count = told.lock().unwrap().len();
    wait_until("it's told again and again, as it forgets it", || told.lock().unwrap().len() >= count + 3);
    let muted = half.map(|volume| Volume { is_muted: true, ..volume });
    machine.engine.set_volume(muted);
    wait_until("it knows that it's muted", || knows(muted));
    machine.engine.set_volume(None);
    wait_until("it knows that there's no volume", || knows(None));

    bench.unplug(newer, Power::Goes);
    machine.engine.set_volume(half);
    machine.plug(&bench, older);
    wait_until("the older one has the time", || bench.keyboard(older, |keyboard| keyboard.clock().is_some()));
    assert!(!told.lock().unwrap().contains(&older), "it doesn't know what that is");
}

/// The keyboard shows that the computer is there for as long as it hears from it. The old host said so while its parts
/// were stuck (its issue 8).
#[test]
fn a_stuck_part_stops_the_heartbeat() {
    let (bench, keyboard) = bench();
    // on a busy computer the engine's own parts can be late too, but not by this much
    let timing = Timing { stuck: Duration::from_secs(2), ..Timing::faster(FAST) };
    let machine = Machine::with(&bench, timing, Limits::default());
    machine.plug(&bench, keyboard);
    let has_host = || bench.keyboard(keyboard, |keyboard| keyboard.has_host(Instant::now()).0);
    wait_until("it shows that the computer's there", has_host);
    machine.engine.sign("the window watcher");
    // first, as one late heartbeat on a busy computer looks the same to the keyboard
    let is_logged = || machine.logged().iter().any(|text| text.starts_with("the window watcher hangs"));
    wait_until("it's logged", is_logged);
    wait_until("the keyboard doesn't show it any more", || !has_host());
    machine.engine.sign("the window watcher");
    wait_until("it does again", has_host);
}

#[test]
fn what_the_keyboard_says_gets_to_the_app() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let says = |wanted: Signal| {
        machine.events().iter().any(|event| {
            matches!(event, Event::Said { board, is_active: true, signal } if *board == id && *signal == wanted)
        })
    };
    bench.say(keyboard, vec![Signal::Screensaver.packet()]);
    wait_until("the sleep key", || says(Signal::Screensaver));
    let is_telemetry = |event: &Event| matches!(event, Event::Said { signal: Signal::Telemetry(_), .. });
    wait_until("telemetry", || machine.events().iter().any(is_telemetry));
}

/// While it writes its other half's firmware the keyboard takes no packets, and one more could spoil it.
#[test]
fn a_keyboard_that_is_flashing_is_left_alone() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    machine.plug(&bench, keyboard);
    let count = Arc::new(AtomicU32::new(0));
    let packets = count.clone();
    bench.on_packet(move |_, _| {
        packets.fetch_add(1, Ordering::Relaxed);
        Fate::Arrives
    });
    let flashing = |is_flashing: bool| -> Packet {
        let mut packet = [0; 32];
        packet[..4].copy_from_slice(&[0xF0, 0x22, Kind::Firmware as u8, 8]);
        packet[6] = if is_flashing { 0xFF } else { 0 };
        packet
    };
    bench.say(keyboard, vec![flashing(true)]);
    sleep(Duration::from_millis(50));
    count.store(0, Ordering::Relaxed);
    sleep(Duration::from_millis(100));
    assert_eq!(count.load(Ordering::Relaxed), 0);
    bench.say(keyboard, vec![flashing(false)]);
    wait_until("it's talked to again", || count.load(Ordering::Relaxed) > 0);
}
