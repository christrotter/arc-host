//! Saving: the keyboard has the setup, every computer works the same, and it's never left with half a save.

use model::{Lookup, Os, PartId, PartKind, Setup};
use serde_json::json;
use sim::{Bench, Fate, Place, Power};
use wire::files::{Change, LayersFile, Refused, read_names};
use wire::layers_bin::{Source, layers_bin};
use wire::memory::Memory;
use wire::packet::Kind;

use crate::*;

/// What a keyboard would have of its layers if it had just started with the files that it has now.
pub fn by_files(bench: &Bench, keyboard: Place) -> Memory {
    bench.keyboard(keyboard, |keyboard| {
        let board = &keyboard.firmware.board;
        let names = read_names(&keyboard.firmware.names).unwrap();
        let read = |text: &[u8]| -> (LayersFile, Setup) { LayersFile::read(text).unwrap() };
        let (factory, ours) =
            (read(&keyboard.firmware.factory), read(&keyboard.storage().get("layers.json").unwrap().bytes));
        let look = |setup| Lookup::new(setup, &names, board, Os::MacOs);
        let (factory_look, look) = (look(&factory.1), look(&ours.1));
        let made =
            layers_bin(Source { file: &ours.0, look: &look }, Source { file: &factory.0, look: &factory_look }).made;
        let mut memory = Memory::built_in(&factory_look);
        memory.take(&made.cells, board).unwrap();
        memory
    })
}

/// The first test that the plan asks for.
#[test]
fn a_change_goes_with_the_keyboard() {
    let (bench, keyboard) = bench();
    let (first, second) = (Machine::new(&bench), Machine::new(&bench));
    let id = first.plug(&bench, keyboard);
    first.save(&id, &[first.change(&id, "_NAV", "R_R1_C4", "KC_F9")]).unwrap();

    bench.unplug(keyboard, Power::Stays);
    first.wait_until_gone();
    second.plug(&bench, keyboard);
    assert!(first.engine.setup(&id).is_none(), "it isn't there any more");
    assert_eq!(second.key(&id, "_NAV", "R_R1_C4"), "KC_F9");
    wait_until_settled(&bench, keyboard);
}

/// A save that needs both files: a key on one of the keyboard's layers, and one on an app layer.
fn both_files(machine: &Machine, id: &str) -> Vec<Change> {
    let changes =
        [machine.change(id, "_SYMBOLS", "R_R1_C4", "KC_F9"), machine.change(id, "Grove", "R_R1_C4", "KC_F10")];
    changes.iter().map(|change| Change::read(change).unwrap()).collect()
}

/// The second test that the plan asks for: the cable's pulled at each point of a save, and the keyboard goes to another
/// computer.
#[test]
fn a_save_is_never_half_done() {
    // which packets there are, from one that isn't cut off
    let count = |cut: Option<(usize, Fate)>| -> (Vec<u8>, bool) {
        let (bench, keyboard) = bench();
        let (first, second) = (Machine::new(&bench), Machine::new(&bench));
        let id = first.plug(&bench, keyboard);
        wait_until_settled(&bench, keyboard);
        let old = texts(&bench, keyboard);
        let changes = both_files(&first, &id);
        let packets = Arc::new(Mutex::new(Vec::new()));
        let count = packets.clone();
        bench.on_packet(move |_, packet| {
            if packet[2] != Kind::Files as u8 && packet[2] != Kind::Layers as u8 {
                return Fate::Arrives;
            }
            let mut packets = count.lock().unwrap();
            packets.push(if packet[2] == Kind::Files as u8 { packet[3] } else { 0x80 | packet[3] });
            cut.filter(|(at, _)| *at == packets.len() - 1).map_or(Fate::Arrives, |(_, fate)| fate)
        });
        let saved = first.engine.save(&id, changes.clone());
        bench.off_packet();
        let packets = std::mem::take(&mut *packets.lock().unwrap());
        if cut.is_none() {
            saved.unwrap();
            wait_until_settled(&bench, keyboard);
            return (packets, true);
        }
        // one that was cut off after the last packet can be saved even so
        if bench.is_plugged_in(keyboard) {
            bench.unplug(keyboard, Power::Goes);
        }
        first.wait_until_gone();
        second.plug(&bench, keyboard);
        wait_until_settled(&bench, keyboard);
        let now = texts(&bench, keyboard);
        // a file can get another end when a live edit is taken back
        let is_same = |name: &str| now[name].trim_end() == old[name].trim_end();
        assert_eq!(is_same("layers.json"), is_same("profiles.json"), "half of it, cut off at {cut:?}");
        // and then the save can be done again
        let is_old = is_same("layers.json");
        second.engine.save(&id, changes).unwrap();
        wait_until_settled(&bench, keyboard);
        let after = texts(&bench, keyboard);
        assert!(after["layers.json"].contains("KC_F9") && after["profiles.json"].contains("KC_F10"));
        assert!(!(saved.is_ok() && is_old), "it said that it was saved, cut off at {cut:?}");
        (packets, is_old)
    };
    let (packets, _) = count(None);
    // every packet that isn't a piece of a file, and each file's first, middle and last piece
    let is_piece = |at: &usize| packets[*at] == 5;
    let mut points: Vec<usize> = (0..packets.len()).filter(|at| !is_piece(at)).collect();
    let mut start = 0;
    while let Some(first) = (start..packets.len()).find(is_piece) {
        let last = (first..packets.len()).find(|at| !is_piece(at)).unwrap() - 1;
        points.extend([first, (first + last) / 2, last]);
        start = last + 1;
    }
    points.sort();
    points.dedup();
    let fates = [Power::Stays, Power::Goes].map(|power| [Fate::UnplugsFirst(power), Fate::UnplugsAfter(power)]);
    let cuts: Vec<_> = points.iter().flat_map(|at| fates.concat().into_iter().map(|fate| (*at, fate))).collect();
    let next = AtomicU32::new(0);
    let old = AtomicU32::new(0);
    std::thread::scope(|scope| {
        // they mostly wait
        for _ in 0..24 {
            scope.spawn(|| {
                while let Some(cut) = cuts.get(next.fetch_add(1, Ordering::Relaxed) as usize) {
                    old.fetch_add(u32::from(count(Some(*cut)).1), Ordering::Relaxed);
                }
            });
        }
    });
    let (old, all) = (old.into_inner() as usize, cuts.len());
    println!(
        "{} packets, cut off {all} times: {old} times it had the old setup, {} the new one",
        packets.len(),
        all - old
    );
    assert!(old > 0 && old < all);
}

#[test]
fn another_computers_change_to_the_same_part_is_asked_about() {
    let (bench, keyboard) = bench();
    let (first, second) = (Machine::new(&bench), Machine::new(&bench));
    let id = first.plug(&bench, keyboard);
    // an edit begins on the first computer
    let ours = [first.change(&id, "_NAV", "L_R1_C1", "KC_F1"), first.change(&id, "_NAV", "L_R1_C2", "KC_F2")];
    bench.unplug(keyboard, Power::Goes);
    first.wait_until_gone();
    // meanwhile the same key and another one are changed on the second
    second.plug(&bench, keyboard);
    let theirs = [second.change(&id, "_NAV", "L_R1_C1", "KC_F3"), second.change(&id, "_NAV", "L_R1_C3", "KC_F4")];
    second.save(&id, &theirs).unwrap();
    bench.unplug(keyboard, Power::Goes);
    second.wait_until_gone();

    first.plug(&bench, keyboard);
    let before = texts(&bench, keyboard);
    let Err(NotSaved::Refused(refused)) = first.save(&id, &ours) else { panic!("it was saved") };
    assert_eq!(refused.len(), 1, "only the one that both changed: {refused:?}");
    assert_eq!(refused[0].1, Refused::Changed(Some(json!("KC_F3"))));
    assert_eq!(texts(&bench, keyboard), before, "none of it was saved");
    // the user keeps theirs for that one
    first.save(&id, &ours[1..]).unwrap();
    let text = &texts(&bench, keyboard)["layers.json"];
    assert!(["KC_F2", "KC_F3", "KC_F4"].iter().all(|keycode| text.contains(keycode)));
}

#[test]
fn an_edit_shows_before_its_files_are_there() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let before = bench.keyboard(keyboard, |keyboard| keyboard.shown().clone());
    // nothing of a file arrives, so the files never get there
    bench.on_packet(|_, packet| if packet[2..4] == [Kind::Files as u8, 5] { Fate::IsLost } else { Fate::Arrives });
    let has = machine.setup(&id).json(None);
    let failed = std::thread::scope(|scope| {
        let saving = scope.spawn(|| machine.save(&id, &[machine.change(&id, "_QWERTY", "L_R1_C2", "KC_F9")]));
        wait_until("the keyboard shows it", || bench.keyboard(keyboard, |keyboard| *keyboard.shown() != before));
        assert!(!saving.is_finished());
        saving.join().unwrap()
    });
    // the files never got there, so it's taken back
    assert_eq!(failed, Err(NotSaved::Failed("couldn't write layers.json: it didn't answer".into())));
    bench.off_packet();
    let shown = bench.keyboard(keyboard, |keyboard| keyboard.shown().clone());
    assert_eq!(shown, before);
    assert_eq!(machine.setup(&id).json(None), has);
    wait_until_settled(&bench, keyboard);
}

/// In the made-up setup this key is the only one that leads to the bootloader.
#[test]
fn the_last_way_to_the_bootloader_stays() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let before = texts(&bench, keyboard);
    let refused = machine.save(&id, &[machine.change(&id, "_QWERTY", "L_R1_C1", "KC_F9")]);
    let Err(NotSaved::Failed(why)) = refused else { panic!("{refused:?}") };
    assert!(why.contains("bootloader"), "{why}");
    assert_eq!(texts(&bench, keyboard), before);
    // with another one it can go
    let another = machine.change(&id, "_QWERTY", "R_R1_C2", "QK_BOOT");
    machine.save(&id, &[another, machine.change(&id, "_QWERTY", "L_R1_C1", "KC_F9")]).unwrap();
    wait_until_settled(&bench, keyboard);
}

#[test]
fn packets_that_get_lost_are_sent_again() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let mut count = 0;
    bench.on_packet(move |_, _| {
        count += 1;
        match count % 41 {
            0 => Fate::IsLost,
            20 => Fate::ReplyIsLost,
            _ => Fate::Arrives,
        }
    });
    machine.engine.save(&id, both_files(&machine, &id)).unwrap();
    bench.off_packet();
    let now = texts(&bench, keyboard);
    assert!(now["layers.json"].contains("KC_F9") && now["profiles.json"].contains("KC_F10"));
    wait_until_settled(&bench, keyboard);
}

/// It has happened that a file was there though the keyboard never said so (the old host's issue 35).
#[test]
fn a_file_that_got_there_without_a_word_counts() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    bench.on_packet(|_, packet| if packet[2..4] == [Kind::Files as u8, 6] { Fate::ReplyIsLost } else { Fate::Arrives });
    machine.engine.save(&id, both_files(&machine, &id)).unwrap();
    bench.off_packet();
    wait_until_settled(&bench, keyboard);
    let now = texts(&bench, keyboard);
    assert!(now["layers.json"].contains("KC_F9") && now["profiles.json"].contains("KC_F10"));
}

/// A keyboard with too little room says so at the end of a file.
#[test]
fn a_save_that_there_is_no_room_for_changes_nothing() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let before = (texts(&bench, keyboard), bench.keyboard(keyboard, |keyboard| keyboard.shown().clone()));
    let has = machine.setup(&id).json(None);
    bench.keyboard(keyboard, |keyboard| keyboard.storage_mut().room = Some(1000));
    let refused = machine.engine.save(&id, both_files(&machine, &id));
    assert_eq!(refused, Err(NotSaved::Failed("couldn't start the save: it has no room left".into())));
    assert_eq!(texts(&bench, keyboard), before.0);
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.shown().clone()), before.1);
    assert_eq!(machine.setup(&id).json(None), has);
    // once there's room again it works
    bench.keyboard(keyboard, |keyboard| keyboard.storage_mut().room = None);
    machine.engine.save(&id, both_files(&machine, &id)).unwrap();
    wait_until_settled(&bench, keyboard);
}

/// For the log, and for `savetest`.
#[test]
fn a_save_says_how_long_it_took() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let took = || {
        let of = |event| if let Event::Saved { board, shown, ms } = event { Some((board, shown, ms)) } else { None };
        machine.events().into_iter().filter_map(of).collect::<Vec<_>>()
    };
    let one = [machine.change(&id, "_NAV", "R_R1_C4", "KC_F9")];
    machine.save(&id, &one).unwrap();
    let [(board, Some(shown), ms)] = &took()[..] else { panic!("{:?}", took()) };
    assert!(*board == id && shown < ms, "it showed after {shown} ms, and its files were there after {ms} ms");
    // the same again changes nothing
    machine.save(&id, &one).unwrap();
    assert_eq!(took().len(), 1);
    // too much to show before the files are there
    let keys = PartId::all().filter(|part| part.kind() == PartKind::Key);
    let all: Vec<_> = keys.map(|part| machine.change(&id, "_SYMBOLS", part.name(), "KC_F9")).collect();
    machine.save(&id, &all).unwrap();
    assert!(matches!(took()[..], [_, (_, None, _)]), "{:?}", took());
}

/// The way back from a save is another one, and `savetest` counts on it that the files are then what they were.
#[test]
fn taking_a_change_back_gives_the_same_files() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let before = texts(&bench, keyboard);
    for layer in ["_NAV", "Grove"] {
        let there = machine.change(&id, layer, "R_R1_C4", "KC_F9");
        let mut back = there.clone();
        (back["was"], back["now"]) = (there["now"].clone(), there["was"].clone());
        machine.save(&id, &[there]).unwrap();
        assert_ne!(texts(&bench, keyboard), before);
        machine.save(&id, &[back]).unwrap();
        assert_eq!(texts(&bench, keyboard), before);
    }
}

#[test]
fn a_backup_can_be_put_back() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let before = texts(&bench, keyboard);
    machine.engine.save(&id, both_files(&machine, &id)).unwrap();
    assert_ne!(texts(&bench, keyboard), before);
    let backups = machine.engine.backups(&id);
    assert_eq!(backups.len(), 2, "the one from the start, and this save's");
    let back = machine.setup(&id).changes_to(&backups[0].files).unwrap();
    assert_eq!(back.len(), 2);
    machine.engine.save(&id, back).unwrap();
    assert_eq!(texts(&bench, keyboard), before);
    wait_until_settled(&bench, keyboard);
    let broken = BTreeMap::from([("layers.json".to_string(), b"{".to_vec())]);
    assert!(machine.setup(&id).changes_to(&broken).is_err());
}

/// Something else changed a file while the keyboard was plugged in, for example the old host.
#[test]
fn a_file_that_changes_under_us_is_read_again() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let text = texts(&bench, keyboard)["layers.json"].replacen("YELLOW", "BLUE", 1);
    bench.keyboard(keyboard, |keyboard| keyboard.storage_mut().put("layers.json", text.clone().into(), 2, b"other"));
    wait_until("the new setup is there", || machine.setup(&id).texts.layers == text.as_bytes());
    wait_until("the keyboard has its layers.bin", || {
        bench.keyboard(keyboard, |keyboard| keyboard.in_use() == Some(crc32(text.as_bytes())))
    });
    // and one that's damaged is written again
    bench.keyboard(keyboard, |keyboard| keyboard.storage_mut().put("layers.bin", vec![1, 2, 3], 2, b"other"));
    bench.unplug(keyboard, Power::Goes);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
}

/// It was unplugged after it had the edit and before it had any of its files. It showed that for as long as it had power,
/// though its files don't have it.
#[test]
fn an_edit_that_was_never_saved_does_not_stay() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let before = texts(&bench, keyboard);
    let is_first_piece = |packet: &wire::packet::Packet| packet[2..4] == [Kind::Files as u8, 5];
    bench.on_packet(
        move |_, packet| {
            if is_first_piece(packet) { Fate::UnplugsFirst(Power::Stays) } else { Fate::Arrives }
        },
    );
    let refused = machine.save(&id, &[machine.change(&id, "_QWERTY", "L_R1_C2", "KC_F9")]);
    assert_eq!(refused, Err(NotSaved::Failed("it was unplugged".into())));
    bench.off_packet();
    assert_eq!(bench.keyboard(keyboard, |keyboard| keyboard.live_edits()), 1);
    machine.wait_until_gone();
    machine.plug(&bench, keyboard);
    wait_until_settled(&bench, keyboard);
    let after = texts(&bench, keyboard);
    assert_eq!(after["layers.json"].trim_end(), before["layers.json"].trim_end());
}
