//! The service on a pretend keyboard and pedals, to try the app and the command line without a board:
//!
//!     cargo run --example pretend [FOLDER [CASE]]
//!
//! It keeps its files in FOLDER, and knows what's in front on this computer. The keyboard is made up, or it's what a folder
//! like one of `crates/wire/tests/cases` has. It takes commands, a line each: `plug` and `unplug`, with `keyboard`,
//! `pedals` or `second` (another keyboard), and `press keyboard` for a key on it. Ctrl-C ends it.

use std::path::PathBuf;
use std::sync::Arc;
use std::{env, fs, io, process, thread};

use engine::Timing;
use service::{Config, Service, ThisComputer};
use sim::{Bench, Power, Times, made_up};

fn main() {
    let stop = os::Stop::catch();
    let bench = Bench::default();
    let computer = bench.add_computer();
    let (keyboard, pedals) = match env::args_os().nth(2).map(PathBuf::from) {
        None => (made_up::keyboard(1, Times::real()), made_up::pedals(Times::real())),
        Some(folder) => {
            let case = |name: &str| fs::read(folder.join(name)).unwrap_or_else(|why| panic!("{name}: {why}"));
            (made_up::keyboard_of(&case, 1, Times::real()), made_up::pedals_of(&case, Times::real()))
        }
    };
    let (keyboard, pedals) = (bench.add_keyboard(keyboard), bench.add_pedals(pedals));
    let second = bench.add_keyboard(made_up::keyboard(2, Times::real()));
    let number = computer.number();
    for board in [keyboard, pedals] {
        bench.plug(board, number);
    }
    let folder = env::args_os().nth(1).map_or_else(|| env::temp_dir().join("arc-host-pretend"), PathBuf::from);
    let config = Config {
        data: folder.join("data"),
        logs: folder.join("logs"),
        meeting_helper: folder.join("arc-meeting"),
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
                ("press", true) if which != "pedals" => {
                    for is_down in [true, false] {
                        let said = bench.keyboard(board, |keyboard| keyboard.hold_a_key(is_down));
                        bench.say(board, said);
                    }
                }
                _ => eprintln!("can't {line} now"),
            }
        }
    });
    os::watch_front(move |app, since| service.front(app, since));
}
