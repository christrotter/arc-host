//! The service on a pretend keyboard and pedals, to try the app and the command line without a board:
//!
//!     cargo run --example pretend [FOLDER [CASE]]
//!
//! It keeps its files in FOLDER, and knows what's in front on this computer. The keyboard is made up, or it's what a folder
//! like one of `crates/wire/tests/cases` has. With `ARC_PRETEND_NEW` set they have firmware 6.6 and 2.0. It takes
//! commands, a line each: `plug` and `unplug`, with `keyboard`, `pedals` or `second` (another keyboard), `press keyboard`
//! for a key on it, `roll keyboard` for a push of its right ball and a click (it says so only while it's set to record
//! that), `bootloader pedals` for its button, `start console` and `stop console` as if somebody ran `qmk console`,
//! `selftest keyboard` for a self-test in which a haptic chip doesn't answer, and `swap keyboard` to unplug it and plug its
//! other half in. Ctrl-C ends it. `FOLDER/firmware/arcboard_mk22` is a pretend firmware folder, to install from and to
//! build in. With `ARC_PRETEND_WEEKS` set its trackballs and its scans have a made-up history: the right ball got 40% harder to roll in 42
//! days, then was cleaned, and the left one stays as it is.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, io, process, thread};

use engine::Timing;
use service::{Config, Service, ThisComputer};
use sim::rolling::{self, Hand};
use sim::{Bench, Power, Times, firmware_folder, made_up};
use wire::signals::{Moved, Roll};

fn main() {
    let started = Instant::now();
    let stop = os::Stop::catch();
    let bench = Bench::default();
    let computer = bench.add_computer();
    let (keyboard, pedals) = match env::args_os().nth(2).map(PathBuf::from) {
        None if env::var_os("ARC_PRETEND_NEW").is_some() => {
            (made_up::newest_keyboard(1, Times::real()), made_up::new_pedals(Times::real()))
        }
        None => (made_up::keyboard(1, Times::real()), made_up::pedals(Times::real())),
        Some(folder) => {
            let case = |name: &str| fs::read(folder.join(name)).unwrap_or_else(|why| panic!("{name}: {why}"));
            (made_up::keyboard_of(&case, 1, Times::real()), made_up::pedals_of(&case, Times::real()))
        }
    };
    let (keyboard, pedals) = (bench.add_keyboard(keyboard), bench.add_pedals(pedals));
    let second = bench.add_keyboard(made_up::keyboard(2, Times::real()));
    let number = computer.number();
    for board in [keyboard, second] {
        bench.keyboard(board, |keyboard| keyboard.may_flash = true);
    }
    bench.pedals(pedals, |pedals| pedals.may_flash = pedals.version >= [1, 8, 0]);
    for board in [keyboard, pedals] {
        bench.plug(board, number);
    }
    let folder = env::args_os().nth(1).map_or_else(|| env::temp_dir().join("arc-host-pretend"), PathBuf::from);
    let factory = bench.keyboard(keyboard, |keyboard| keyboard.firmware.factory.clone());
    let firmware = folder.join("firmware");
    firmware_folder::write(&firmware, &factory).expect("the folder can be written");
    if env::var_os("ARC_PRETEND_WEEKS").is_some() {
        let id = bench.keyboard(keyboard, |keyboard| keyboard.id());
        make_scans(&folder.join("logs"), &id).expect("the folder can be written");
        make_weeks(&folder.join("data/trackball").join(id)).expect("the folder can be written");
    }
    let config = Config {
        data: folder.join("data"),
        logs: folder.join("logs"),
        meeting_helper: folder.join("arc-meeting"),
        dfu_util: Some(folder.join("firmware/dfu-util")),
        // it isn't about the boards that the old host has
        only: Some(Vec::from([
            bench.keyboard(keyboard, |keyboard| keyboard.serial()),
            bench.keyboard(second, |keyboard| keyboard.serial()),
            bench.pedals(pedals, |pedals| pedals.serial()),
        ])),
        timing: Timing::default(),
        faster: 1,
    };
    println!("ARC_HOST_SOCKET='{}'", config.data.join(os::SOCKET).display());
    let service = match Service::start(computer, Arc::new(ThisComputer::new()), config) {
        Ok(service) => Arc::new(service),
        Err(why) => {
            eprintln!("{why}");
            process::exit(1);
        }
    };
    let ours = service.clone();
    thread::spawn(move || {
        stop.wait();
        ours.stop();
        process::exit(0);
    });
    thread::spawn(move || {
        for line in io::stdin().lines().map_while(Result::ok) {
            let (what, which) = line.split_once(' ').unwrap_or_default();
            if line == "plug bare" {
                // the second keyboard's chip, so `plug second` is that half once it has its firmware
                let serial = bench.keyboard(second, |keyboard| keyboard.serial());
                let serial = flash::dfu_serial(&serial).expect("it has a chip");
                firmware_folder::plug_bare_half(&firmware, &serial).expect("the folder can be written");
                continue;
            }
            if let "start console" | "stop console" = line.as_str() {
                bench.qmk_console(what == "start");
                continue;
            }
            let board = match which {
                "keyboard" => keyboard,
                "pedals" => pedals,
                "second" => second,
                _ => {
                    eprintln!("not a command: {line}");
                    continue;
                }
            };
            match (what, bench.is_plugged_in(board)) {
                ("plug", false) => bench.plug(board, number),
                ("unplug", true) => bench.unplug(board, Power::Goes),
                ("bootloader", true) => bench.start_bootloader(board),
                ("swap", is_in) if which != "pedals" => {
                    if is_in {
                        bench.unplug(board, Power::Goes);
                    }
                    thread::sleep(Duration::from_secs(2));
                    bench.keyboard(board, |keyboard| keyboard.swap_cable());
                    bench.plug(board, number);
                }
                ("press", true) if which != "pedals" => {
                    for is_down in [true, false] {
                        let said = bench.keyboard(board, |keyboard| keyboard.hold_a_key(is_down));
                        bench.say(board, said);
                    }
                }
                ("roll", true) if which != "pedals" => {
                    // a push that dies away, then a click
                    let time = started.elapsed().as_millis() as u32;
                    let speeds: Vec<_> =
                        (0..20).map(|i| [if i < 4 { 12 * i } else { 48 - 3 * i.min(16) }, i % 3]).collect();
                    let mut said = vec![];
                    for (i, some) in speeds.chunks(5).enumerate() {
                        let mut roll = Roll {
                            is_left: false,
                            has_cable: true,
                            is_last: i == 3,
                            cpi: 500,
                            count: 5,
                            readings: [[0; 2]; 5],
                        };
                        roll.readings.copy_from_slice(some);
                        said.push((time + 50 * i as u32, Moved::Ball(roll)));
                    }
                    said.extend([(time + 300, Moved::Buttons(1)), (time + 380, Moved::Buttons(0))]);
                    for (time, what) in said {
                        let packets = bench.keyboard(board, |keyboard| keyboard.moves(Instant::now(), time, what));
                        bench.say(board, packets);
                    }
                }
                ("selftest", true) if which != "pedals" => {
                    bench.keyboard(board, |keyboard| keyboard.self_test(1, Some("no answer")));
                }
                _ => eprintln!("can't {line} now"),
            }
        }
    });
    os::watch_front(move |app, since| service.front(app, since));
}

/// 60 days of recordings, up to yesterday, and a cleaning.
fn make_weeks(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder.join("recordings"))?;
    let today = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() / 86_400);
    let name = |day: u64| rolling::date(today - 60 + day);
    for day in (0..60).filter(|day| day % 7 != 6) {
        let friction = if day < 42 { 1.0 + 0.4 * day as f64 / 42.0 } else { 1.0 };
        let of = |is_left, friction| {
            let hand = Hand { friction, moves: if is_left { 60 } else { 200 }, haste: 1.0 };
            rolling::recording(&name(day), day * 2 + u64::from(is_left), is_left, &hand)
        };
        fs::write(folder.join(format!("recordings/{}.jsonl", name(day))), of(false, friction) + &of(true, 1.0))?;
    }
    let mark = format!(r#"{{"ball":"right","date":"{}","mm":0.0,"what":"cleaned"}}"#, name(42));
    fs::write(folder.join("marks.jsonl"), mark + "\n")
}

/// Two days of a keyboard's seconds until now, as the log has them: a check of its files every 79 s, slower while it's
/// typed on, and a night without it.
fn make_scans(logs: &Path, id: &str) -> io::Result<()> {
    const DAYS: u64 = 2;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let mut lines =
        String::from("time,device,second,scans,longest_us,storage_ms,idle_ms,other_ms,pages,erases,host_packets\n");
    for ago in (1..DAYS * 86_400).rev().filter(|ago| !(50_000..75_000).contains(ago)) {
        let (at, noise) = (now - ago, ago * 7_919 % 97);
        let typing = if at / 1_800 % 3 == 0 { 110 } else { 0 };
        let (scans, longest, storage) =
            if at % 79 < 7 { (1_350 + noise, 3_600, 364) } else { (3_130 - noise / 3 - typing, 1_100 + noise * 9, 0) };
        let time = service::written_at_second(at);
        lines += &format!("{time},{id},{},{scans},{longest},{storage}.0,300.0,0.0,0,0,0\n", at % 65_536);
    }
    fs::create_dir_all(logs)?;
    fs::write(logs.join("telemetry.csv"), lines)
}
