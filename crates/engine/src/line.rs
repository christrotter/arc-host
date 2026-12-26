//! A board's connection, shared by the threads that use it: packets go out from any of them, and an answer finds
//! whoever asked.

use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::sleep;
use std::time::{Duration, Instant};

use wire::packet::Packet;

use crate::usb::{Gone, Link};

/// A board can be busy for a moment, so a write that fails is tried again before the board counts as gone.
const WRITES: u32 = 3;
const BETWEEN_WRITES: Duration = Duration::from_millis(20);
/// The most that the keyboard is left alone while it writes its other half's firmware.
const FLASHES_FOR: Duration = Duration::from_secs(20);

/// Looks whether a packet is the answer, and takes it if so.
type Taker = Box<dyn FnMut(&Packet) -> bool + Send>;

/// How often a request is sent before it counts as not answered.
const REQUESTS: u32 = 3;

pub struct Line {
    link: Arc<dyn Link>,
    waiting: Mutex<Waiting>,
    number: AtomicU16,
    /// when the thread that reads last did, and the one for the board's files last did something
    signs: Mutex<[Instant; 2]>,
}

#[derive(Default)]
struct Waiting {
    is_closed: bool,
    /// it takes no packets until then
    busy_until: Option<Instant>,
    all: Vec<(u16, Taker)>,
}

/// Something to start a number from that's another one each time.
pub fn seed() -> u16 {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(0) as u16
}

impl Line {
    pub fn new(link: Arc<dyn Link>) -> Line {
        let signs = Mutex::new([Instant::now(); 2]);
        Line { link, waiting: Mutex::default(), number: AtomicU16::new(seed()), signs }
    }

    pub fn last_read(&self) -> Instant {
        self.signs.lock().expect("nothing in here panics")[0]
    }

    pub fn last_work(&self) -> Instant {
        self.signs.lock().expect("nothing in here panics")[1]
    }

    /// The thread for the board's files is still at it.
    pub fn works(&self) {
        self.signs.lock().expect("nothing in here panics")[1] = Instant::now();
    }

    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().expect("nothing in here panics")
    }

    /// Another number each time, for the answer to say what it answers.
    pub fn number(&self) -> u16 {
        self.number.fetch_add(1, Ordering::Relaxed)
    }

    pub fn is_closed(&self) -> bool {
        self.waiting().is_closed
    }

    /// Nothing goes through it any more, and nothing waits for an answer.
    pub fn close(&self) {
        let mut waiting = self.waiting();
        waiting.is_closed = true;
        waiting.all.clear();
    }

    /// The keyboard has started to write its other half's firmware, or it's done.
    pub fn is_flashing(&self, is_flashing: bool) {
        self.waiting().busy_until = is_flashing.then(|| Instant::now() + FLASHES_FOR);
    }

    /// Whether it takes packets now.
    fn is_free(&self) -> Result<bool, Gone> {
        let waiting = self.waiting();
        if waiting.is_closed { Err(Gone) } else { Ok(waiting.busy_until.is_none_or(|until| Instant::now() > until)) }
    }

    /// A packet from another board, which is worth nothing later.
    pub fn pass_on(&self, packet: &Packet) {
        if self.is_free() == Ok(true) {
            // one that's gone finds out by itself
            _ = self.link.write(packet);
        }
    }

    pub fn send(&self, packet: &Packet) -> Result<(), Gone> {
        while !self.is_free()? {
            sleep(BETWEEN_WRITES);
        }
        for again in 1.. {
            match self.link.write(packet) {
                Ok(()) => return Ok(()),
                Err(Gone) if again < WRITES && !self.is_closed() => sleep(BETWEEN_WRITES),
                Err(Gone) => break,
            }
        }
        self.close();
        Err(Gone)
    }

    /// Sends some packets and waits for what `read` makes of the answer. `None` if there's none in this time.
    pub fn ask<T: Send + 'static>(
        &self,
        packets: &[Packet],
        wait: Duration,
        read: impl Fn(&Packet) -> Option<T> + Send + 'static,
    ) -> Result<Option<T>, Gone> {
        let (answer, answers) = channel();
        let number = self.number();
        let take = move |packet: &Packet| read(packet).is_some_and(|read| answer.send(read).is_ok());
        {
            let mut waiting = self.waiting();
            if waiting.is_closed {
                return Err(Gone);
            }
            waiting.all.push((number, Box::new(take)));
        }
        let sent = packets.iter().try_for_each(|packet| self.send(packet));
        let answer = sent.map(|()| answers.recv_timeout(wait));
        self.waiting().all.retain(|(other, _)| *other != number);
        match answer? {
            Ok(answer) => Ok(Some(answer)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(Gone),
        }
    }

    /// Sends one request, once, and hears all that comes in answer until the last of it, which it gives. `None` if there's
    /// nothing new for as long as `wait`.
    pub fn follow<T: Send + 'static>(
        &self,
        request: &Packet,
        wait: Duration,
        read: impl Fn(&Packet) -> Option<T> + Send + 'static,
        is_last: impl Fn(&T) -> bool,
        mut hear: impl FnMut(&T),
    ) -> Result<Option<T>, Gone> {
        const SIGN: Duration = Duration::from_millis(500);
        let (answer, answers) = channel();
        let number = self.number();
        // it's never taken, so that the thread that reads sees too that the keyboard is busy
        let take = move |packet: &Packet| {
            read(packet).is_some_and(|read| {
                _ = answer.send(read);
                false
            })
        };
        {
            let mut waiting = self.waiting();
            if waiting.is_closed {
                return Err(Gone);
            }
            waiting.all.push((number, Box::new(take)));
        }
        let mut ended = self.send(request).map(|()| None);
        let mut heard = Instant::now();
        while ended == Ok(None) && heard.elapsed() < wait {
            self.works();
            match answers.recv_timeout(SIGN.min(wait)) {
                Ok(news) => {
                    heard = Instant::now();
                    hear(&news);
                    if is_last(&news) {
                        self.waiting().all.retain(|(other, _)| *other != number);
                        return Ok(Some(news));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => ended = Err(Gone),
            }
        }
        self.waiting().all.retain(|(other, _)| *other != number);
        ended.map(|_: Option<()>| None)
    }

    /// Sends a request, the last of these packets, until its reply comes. It's safe to send any of ours again. `None` if
    /// none ever does.
    pub fn request(&self, packets: &[Packet], wait: Duration) -> Result<Option<Packet>, Gone> {
        let head = packets.last().map(|request| request[2..6].to_vec());
        for _ in 0..REQUESTS {
            self.works();
            let head = head.clone();
            let is_reply = move |reply: &Packet| (Some(&reply[2..6]) == head.as_deref()).then_some(*reply);
            if let Some(reply) = self.ask(packets, wait, is_reply)? {
                return Ok(Some(reply));
            }
        }
        Ok(None)
    }

    /// The next packet that isn't an answer to somebody. Only one thread reads.
    pub fn read(&self, wait: Duration) -> Result<Option<Packet>, Gone> {
        self.signs.lock().expect("nothing in here panics")[0] = Instant::now();
        if self.is_closed() {
            return Err(Gone);
        }
        let Some(packet) = self.link.read(wait)? else { return Ok(None) };
        let mut waiting = self.waiting();
        let taker = waiting.all.iter_mut().position(|(_, take)| take(&packet));
        // the one that took it has what it was waiting for
        taker.map(|at| waiting.all.remove(at));
        Ok(taker.is_none().then_some(packet))
    }
}
