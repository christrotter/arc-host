//! The requests and what's read in their replies, against the old host's. `requests.json` has what its clients sent to
//! a pretend board, what that answered, with bytes that are all different, and what they read in it. `docs/core.md`
//! says what makes it.

use serde_json::{Value, json};
use wire::ident::{self, Feature, Ident, Product};
use wire::packet::{Packet, Status, crc32, read_keycode};
use wire::storage::{self, PER_PACKET, Request};
use wire::{firmware, layers, pedals, push};

use crate::{bytes_of, hex, hexes};

// the numbers that every request has there
const FILE_ID: u8 = 0x12;
const ID: u16 = 0x1234;

/// Checks all of a client's exchanges, one after another.
struct Theirs(serde_json::Map<String, Value>);

impl Theirs {
    fn same(&mut self, what: &str, ours: impl IntoIterator<Item = Packet>, read: impl Fn(&[Packet]) -> Value) {
        let theirs = self.0.remove(what).unwrap_or_else(|| panic!("there's no {what:?}"));
        assert_eq!(ours.into_iter().map(hex).collect::<Vec<_>>(), hexes(&theirs["packets"]), "{what}");
        let replies: Vec<Packet> = hexes(&theirs["replies"]).iter().map(|reply| bytes_of(reply)).collect();
        assert_eq!(read(&replies), theirs["read"], "{what}");
    }

    fn files<'a>(
        &mut self,
        what: &str,
        ours: impl IntoIterator<Item = Request<'a>>,
        read: impl Fn(&[Packet]) -> Value,
    ) {
        let ours: Vec<_> = ours.into_iter().collect();
        self.same(what, ours.iter().map(|request| request.packet(FILE_ID)), |replies| {
            for (request, reply) in ours.iter().zip(replies) {
                assert!(request.is_answered(FILE_ID, reply) && !request.is_answered(FILE_ID + 1, reply), "{request:?}");
                assert_eq!(storage::refused(reply), Ok(()));
            }
            read(replies)
        });
    }
}

#[test]
fn every_request_is_the_old_hosts() {
    let mut theirs = Theirs(serde_json::from_str(include_str!("../requests.json")).unwrap());
    let nothing = |_: &[Packet]| Value::Null;

    theirs.files("files info", [Request::Info], |r| {
        let info = storage::read_info(&r[0]);
        json!([if info.is_ready { 3 } else { 0 }, info.used_kb, info.total_kb])
    });
    // it asks for one past the end
    theirs.files("files list", (0..3).map(Request::List), |r| {
        assert!(r.iter().all(|reply| storage::read_list(reply).0 == 2));
        r[..2].iter().map(|reply| storage::read_list(reply).1).collect()
    });
    theirs.files("files meta", [Request::Meta { name: "a-file-of-21-letters.j", version: 3 }], |r| {
        let storage::Meta { size, crc, mtime, generation, writer } = storage::read_meta(&r[0]);
        json!([size, crc, mtime, generation, writer])
    });
    let file: Vec<u8> = (100..150).collect();
    let size = file.len() as u32;
    let begin = || Request::Begin { name: "layers.json", size };
    let mut pieces = file.chunks(PER_PACKET).zip([0, 22, 44]).map(|(bytes, offset)| Request::Data { offset, bytes });
    let commit = Request::Commit { size, crc: crc32(&file), mtime: 0x6789_ABCD, writer: "a-name-too-long" };
    theirs.files("files write", [begin()].into_iter().chain(pieces.by_ref()).chain([commit]), |r| {
        assert_eq!([1, 2, 3].map(|piece| storage::next_offset(&r[piece])), [22, 44, size]);
        json!(storage::new_generation(&r[4]))
    });
    let piece = Request::Data { offset: 0, bytes: &file[..PER_PACKET] };
    theirs.files("files write, dropped", [begin(), piece, Request::Abort], |_| json!(true));
    let read = [0, 22].map(|offset| Request::Read { name: "profiles.json", version: 5, offset });
    theirs.files("files read", read, |r| r.iter().flat_map(storage::read_bytes).copied().collect());
    theirs.files("files delete", [Request::Delete { name: "layers.bin" }], nothing);
    let sync = [
        Request::SyncBegin { push: 0x0102_0304, pull: 0x0506_0708 },
        Request::SyncEnd { is_ok: true },
        Request::SyncEnd { is_ok: false },
    ];
    theirs.files("files sync", sync, nothing);

    theirs.same("ident", [ident::ask(ID)], |r| {
        assert_eq!(Ident::read(&r[0], ID + 1), None);
        let ident = Ident::read(&r[0], ID).unwrap();
        assert_eq!((ident.product, ident.is_master, ident.is_left), (Product::Keyboard, true, true));
        use Feature::*;
        let features = [Profiles, Keycodes, Files, Layers, FirmwareInfo, FirmwareSettings].map(|f| ident.feature(f));
        json!([ident.version.map(|part| part.to_string()).join("."), features])
    });

    theirs.same("layers info", [layers::ask_info(ID)], |r| {
        let layers::Info { status, layout_id, layers, cells, live, last_live, from, .. } = layers::read_info(&r[0]);
        assert_eq!(status, None, "there's no status 71");
        json!([71, layout_id, layers, cells, live, last_live, from])
    });
    theirs.same("layers names", (0..2).map(|layer| layers::ask_name(layer, ID)), |r| {
        let (names, apps): (Vec<_>, Vec<_>) =
            r.iter().map(layers::read_name).map(|layer| (layer.name, layer.is_app_place)).unzip();
        json!([names, apps])
    });
    let keycodes = |r: &[Packet]| {
        assert!(r.iter().all(|reply| read_keycode(reply).0 == 2));
        r.iter().map(read_keycode).map(|(_, name, number)| (name, json!(number))).collect()
    };
    theirs.same("keycodes", (0..2).map(|index| push::ask_keycode(index, ID)), keycodes);

    theirs.same("pedals info", [pedals::ask_info(ID)], |r| {
        let info = pedals::read_info(&r[0]);
        assert_eq!((info.status, info.other_foot_has_it), (None, Some(true)));
        json!([info.format, 71, info.layout_id, info.crc, info.keyboard_layout_id, 1, info.is_waiting])
    });
    theirs.same("pedals keycodes", (0..2).map(|index| pedals::ask_keycode(index, ID)), keycodes);
    let mut from = 0;
    let pieces = std::iter::from_fn(|| {
        let (piece, next) = pedals::piece(&file, from, ID)?;
        from = next;
        Some(piece)
    });
    let write: Vec<_> = [pedals::begin(&file, ID)].into_iter().chain(pieces).chain([pedals::commit(ID)]).collect();
    theirs.same("pedals write", write, |r| {
        assert!(r.iter().all(|reply| pedals::read_taken(reply) == pedals::Taken::Yes));
        Value::Null
    });

    theirs.same("firmware info", [false, true].map(|is_other| firmware::ask_build(is_other, ID)), |r| {
        let read = |reply: &Packet| {
            let firmware::Build { version, is_left, crc, size, qmk, link: _ } = firmware::read_build(reply).unwrap();
            let side = if is_left { "left" } else { "right" };
            // it reads the crc whether it's ready or not
            let theirs = u32::from_be_bytes(reply[15..19].try_into().unwrap());
            assert_eq!(crc.unwrap_or(theirs), theirs);
            json!([version.map(|part| part.to_string()).join("."), side, crc.is_some(), theirs, size, qmk])
        };
        r.iter().map(read).collect()
    });
    theirs.same("firmware fields", (0..2).map(|index| firmware::ask_field(index, ID)), |r| {
        let read = |reply: &Packet| {
            let (count, firmware::Field { name, at, size, .. }) = firmware::read_field(reply);
            assert_eq!(count, 2);
            json!([name, at, size])
        };
        r.iter().map(read).collect()
    });
    let most = firmware::MOST_READ as u8;
    let pieces = [(0, most), (most.into(), 30 - most)].map(|(at, size)| firmware::ask_memory(at, size, ID));
    theirs.same("firmware settings", pieces, |r| {
        r.iter().flat_map(|reply| firmware::read_memory(reply).unwrap()).collect()
    });
    let pieces = file[..20].chunks(firmware::MOST_WRITTEN).zip([0x0102, 0x0112]);
    theirs.same("firmware settings write", pieces.map(|(bytes, at)| firmware::write_memory(at, bytes, ID)), |r| {
        assert!(r.iter().all(firmware::is_written));
        Value::Null
    });
    theirs.same("firmware restart", [firmware::restart(ID)], |r| {
        assert!(firmware::restarts(&r[0]));
        Value::Null
    });

    assert!(theirs.0.is_empty(), "not looked at: {:?}", theirs.0.keys());
}

/// The numbers that the boards answer with, as their firmware has them.
#[test]
fn answers_are_the_firmwares() {
    let reply = |at: usize, number: u8| {
        let mut reply = [0; 32];
        reply[at] = number;
        reply
    };
    use Status::*;
    let statuses = [None, Applied, Pending, OtherFirmware, Damaged, Refused, SafeStart, Stale];
    assert_eq!((0..9).map(Status::read).collect::<Vec<_>>(), [&statuses.map(Some)[..], &[Option::None]].concat());

    let refused: Vec<_> = (0..=10).map(|n| storage::refused(&reply(5, n)).err()).collect();
    {
        use storage::Refused::*;
        let all = [NotFound, Busy, BadRequest, IoError, NoStorage, Checksum, Size, OutOfOrder, NoSpace, Unknown(10)];
        assert_eq!(refused, [&[Option::None], &all.map(Some)[..]].concat());
    }
    // out of range, and without its key
    assert_eq!((firmware::read_memory(&reply(9, 1)), firmware::is_written(&reply(9, 2))), (Option::None, false));
    assert!(!firmware::restarts(&reply(6, 2)));
    assert_eq!(firmware::read_build(&reply(7, 0x0E)), Option::None, "it knows nothing about that half");
    {
        use layers::LiveTaken::*;
        let taken: Vec<_> = (0..6).map(|n| layers::read_live_taken(&reply(6, n))).collect();
        assert_eq!(taken, [Some(Yes), Some(Full), Some(Bad), Some(Refused), Some(OtherFirmware), Option::None]);
    }
    {
        use pedals::Taken::*;
        let taken = (0..9).map(|n| {
            let mut reply = reply(6, n);
            reply[7..9].copy_from_slice(&[1, 2]);
            pedals::read_taken(&reply)
        });
        let all = [Yes, Busy, TooBig, From(0x0102), NotBegun, Damaged, OtherFirmware, Incomplete, Unknown(8)];
        assert_eq!(taken.collect::<Vec<_>>(), all);
    }
    {
        use push::Taken::*;
        let ack = |status: u8| [&[0xF0, 0x22, 0x0A, 4, 0x12, 0x34, status][..], &[0; 25]].concat().try_into().unwrap();
        let taken: Vec<_> = (0..5).map(|status| push::read_ack(&ack(status), ID)).collect();
        assert_eq!(taken, [Some(Applied), Some(Staged), Some(Incomplete), Some(Unsupported), Option::None]);
        assert_eq!(push::read_ack(&ack(0), ID + 1), Option::None);
    }
}
