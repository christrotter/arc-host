//! The service on a pretend keyboard and pedals, to try the app and the command line without a board:
//!
//!     cargo run --example pretend
//!
//! It has a folder of its own, and what's in front on this computer. Ctrl-C ends it.

use std::path::PathBuf;
use std::sync::Arc;
use std::{env, process, thread};

use engine::Timing;
use service::{Config, Service, ThisComputer};
use sim::{Bench, Times, made_up};

fn main() {
    let stop = os::Stop::catch();
    let bench = Bench::default();
    let computer = bench.add_computer();
    let keyboard = bench.add_keyboard(made_up::keyboard(1, Times::real()));
    let pedals = bench.add_pedals(made_up::pedals(Times::real()));
    for board in [keyboard, pedals] {
        bench.plug(board, computer.number());
    }
    let folder = env::args_os().nth(1).map_or_else(|| env::temp_dir().join("arc-host-pretend"), PathBuf::from);
    let config = Config {
        data: folder.join("data"),
        logs: folder.join("logs"),
        meeting_helper: folder.join("arc-meeting"),
        // it isn't about the boards that the old host has
        only: Some(Vec::from([
            bench.keyboard(keyboard, |keyboard| keyboard.serial()),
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
    os::watch_front(move |app, since| service.front(app, since));
}
