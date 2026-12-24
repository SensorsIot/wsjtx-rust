//! A TestClock that runs on with real time, so that the shack sends its heartbeat by itself.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::common::TestClock;

/// A TestClock that runs on with real time; a step of a test comes on top. Dropped, it stands.
#[must_use]
pub struct RunningClock(Option<(Sender<()>, JoinHandle<()>)>);

/// Has the clock run on with real time until what it returns is dropped.
pub fn run_on(clock: &TestClock) -> RunningClock {
    let clock = clock.clone();
    let (end, ended) = mpsc::channel();
    let thread = thread::spawn(move || {
        let (start, mut gone) = (Instant::now(), 0);
        while ended.recv_timeout(Duration::from_millis(20)) == Err(RecvTimeoutError::Timeout) {
            let now = start.elapsed().as_millis() as i64;
            clock.step(now - gone);
            gone = now;
        }
    });
    RunningClock(Some((end, thread)))
}

impl Drop for RunningClock {
    fn drop(&mut self) {
        if let Some((end, thread)) = self.0.take() {
            drop(end);
            let _ = thread.join();
        }
    }
}
