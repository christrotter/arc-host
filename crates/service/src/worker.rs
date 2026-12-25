//! A thread that does what it's told, one thing after another.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

pub struct Worker<T> {
    /// `None` once it's to stop
    tells: Mutex<Option<Sender<T>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// A lock that still opens after a thread failed with it. The service ends then anyway, and that has to work.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<T> Worker<T> {
    /// It can be told things already, which wait until [`Worker::run`].
    pub fn new() -> (Worker<T>, Receiver<T>) {
        let (tells, told) = channel();
        (Worker { tells: Mutex::new(Some(tells)), thread: Mutex::default() }, told)
    }

    /// `work` ends when there's nothing more to come.
    pub fn run(&self, name: &str, work: impl FnOnce() + Send + 'static) {
        let thread = thread::Builder::new().name(name.into()).spawn(work).expect("the OS has room for a thread");
        *lock(&self.thread) = Some(thread);
    }

    /// Nobody hears it once it was told to stop.
    pub fn tell(&self, what: T) {
        if let Some(tells) = &*lock(&self.tells) {
            _ = tells.send(what);
        }
    }

    /// Nothing more comes after what it was told so far.
    pub fn finish(&self) {
        *lock(&self.tells) = None;
    }

    /// Lets it finish what it was told, and waits.
    pub fn stop(&self) {
        self.finish();
        let thread = lock(&self.thread).take();
        if let Some(thread) = thread {
            _ = thread.join();
        }
    }
}
