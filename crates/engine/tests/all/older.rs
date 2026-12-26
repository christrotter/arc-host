//! What only firmware before 6.0 does: its two files for the layers, and live edits.

use serde_json::json;
use sim::{Fate, Power};
use wire::packet::Kind;

use crate::settings::{setting, settings, uses};
use wire::packet::crc32;

use crate::*;

/// Something else changed a file while the keyboard was plugged in, for example the old host.
#[test]
fn a_file_that_changes_under_us_is_read_again() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    let text = texts(&bench, keyboard)["layers.json"].replacen("YELLOW", "BLUE", 1);
    bench.keyboard(keyboard, |keyboard| keyboard.storage_mut().put("layers.json", text.clone().into(), 2, b"other"));
    wait_until("the new setup is there", || machine.setup(&id).texts["layers.json"] == text.as_bytes());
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

/// The cable's pulled between any two of the three files.
#[test]
fn not_a_file_of_a_save_without_the_others() {
    for last in 1..=3 {
        let (bench, keyboard) = bench();
        let machine = Machine::new(&bench);
        let id = machine.plug(&bench, keyboard);
        wait_until_settled(&bench, keyboard);
        let old = texts(&bench, keyboard);
        let all = [
            machine.change(&id, "_NAV", "R_R1_C4", "KC_F9"),
            machine.change(&id, "Grove", "R_R1_C4", "KC_F10"),
            setting(&machine, &id, "wled", json!("192.0.2.7")),
        ];
        // the note, layers.json, layers.bin, profiles.json and the old host's
        let mut commits = 0;
        bench.on_packet(move |_, packet| {
            commits += usize::from(packet[2..4] == [Kind::Files as u8, 6]);
            match commits == last + 1 {
                true => Fate::UnplugsAfter(Power::Goes),
                false => Fate::Arrives,
            }
        });
        machine.save(&id, &all).unwrap_err();
        bench.off_packet();
        machine.wait_until_gone();
        machine.plug(&bench, keyboard);
        wait_until_settled(&bench, keyboard);
        let now = texts(&bench, keyboard);
        assert_eq!(now["layers.json"].trim_end(), old["layers.json"].trim_end(), "cut off after {last}");
        assert_eq!(now["profiles.json"], old["profiles.json"], "cut off after {last}");
        assert_eq!(settings(&machine, &id).wled, None);
        machine.save(&id, &all).unwrap();
        assert_eq!(settings(&machine, &id).wled.as_deref(), Some("192.0.2.7"));
    }
}

#[test]
fn firmware_from_before_it_knew_of_motors() {
    let (bench, keyboard) = bench();
    let machine = Machine::new(&bench);
    let id = machine.plug(&bench, keyboard);
    wait_until("it has said what it's set to", || machine.setup(&id).has_settings);
    assert_eq!(settings(&machine, &id).haptic_motor, None);
    let failed = machine.save(&id, &[setting(&machine, &id, "hapticMotor", json!("erm"))]);
    let why = "its firmware has no setting for the haptic motors, which came with 5.50";
    assert_eq!(failed, Err(NotSaved::Failed(why.into())));
    machine.save(&id, &[setting(&machine, &id, "term", json!(180))]).unwrap();
    wait_until("the others work", || uses(&bench, keyboard, "tapping_term") == [181, 0]);
    assert_eq!(uses(&bench, keyboard, "haptic_motor"), [0]);
}
