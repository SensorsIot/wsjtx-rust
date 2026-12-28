//! What the tests of the VerificationCases of WsjtRustShack share.
//!
//! - `band_sound`: the sound of the FT-8 Band Simulator at the seams of `program`, over a socket.
//! - `gzip`: a reader of gzip of the tests' own.
//! - `web`: the far end of the operator link, a WebSocket client of the tests' own.
//! - `program`: the assembled program, with TestFakes only at the OutsideThings and the clock.
//! - `signal`: FT8 and FT4 audio made by the receive tests' own coder, for the band of `program`.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod band_sound;
pub mod gzip;
/// The JSON reader of the settings' tests, so that the product's JSON is judged by another, and
/// the record of an unfinished change of the settings, as those tests write it.
#[path = "../../../settings/tests/common/json.rs"]
pub mod json;
pub mod program;
/// The FT8 and FT4 coder of the receive tests, so that the product's audio is judged by another.
#[path = "../../../receive/tests/common/signal.rs"]
pub mod signal;
pub mod web;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
<<<<<<< HEAD
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, ThreadId};
=======
use std::sync::Arc;
use std::thread;
>>>>>>> 06ea8d6cc4bba5e218da0835f15162631ad67a3c
use std::time::{Duration, Instant};

use wsjt_rust_shack::{PassedTimeMs, PassedTimeSeam, ShackTimeSeam};
use wsjt_rust_shacktime::{CurrentTimeMs, PcTimeSeam, TimeOfDayMs};

/// The longest a test waits for what must come: a protection against hanging, never a
/// requirement.
pub const HANGS: Duration = Duration::from_secs(60);

/// Noon UTC, the start of an even FT8 and FT4 period, in ms since the Unix epoch.
pub const T0: i64 = 1_797_249_600_000;

<<<<<<< HEAD
/// The base64 text of the bytes (RFC 4648 section 4), with its padding.
pub fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let at = |i: usize| u32::from(*three.get(i).unwrap_or(&0));
        let word = at(0) << 16 | at(1) << 8 | at(2);
        for place in 0..4 {
            if place <= three.len() {
                let digit = (word >> (18 - 6 * place)) & 63;
                text.push(char::from(DIGITS[digit as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// The hang guard of a wait that looks again and again. Where the PC gives this process no time, the
/// thread that is waited for stands still as the one that waits does: of the time between two looks
/// no more than LOOK_COUNTS_MAX counts, so that such a stop is not taken for a hang.
pub struct HangGuard {
    max: Duration,
    counted: Duration,
    began: Instant,
    looked: Instant,
}

impl HangGuard {
    /// Longer than a wait between two looks takes on a PC that has time for it.
    pub const LOOK_COUNTS_MAX: Duration = Duration::from_millis(100);

    pub fn new(max: Duration) -> Self {
        let now = Instant::now();
        HangGuard {
            max,
            counted: Duration::ZERO,
            began: now,
            looked: now,
        }
    }

    /// Whether the time that counts is over. Called once for each look that found nothing.
    pub fn is_over(&mut self) -> bool {
        let now = Instant::now();
        self.counted += (now - self.looked).min(Self::LOOK_COUNTS_MAX);
        self.looked = now;
        self.counted >= self.max
    }

    /// The time counted and the time that passed, for the message of a test that fails: far more
    /// passed than counted says that the process stood still.
    pub fn times(&self) -> String {
        let passed = self.began.elapsed();
        format!("{:.1?} counted of {passed:.1?}", self.counted)
    }
}

=======
>>>>>>> 06ea8d6cc4bba5e218da0835f15162631ad67a3c
/// Waits until `look` gives something.
#[track_caller]
pub fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let mut guard = HangGuard::new(HANGS);
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(!guard.is_over(), "{what} did not come: {}", guard.times());
        thread::sleep(Duration::from_millis(5));
    }
}

/// What comes over the channel; none where its sender is gone, or nothing came within `max` of a
/// HangGuard.
pub fn receive<T>(from: &Receiver<T>, max: Duration) -> Option<T> {
    let mut guard = HangGuard::new(max);
    loop {
        match from.recv_timeout(Duration::from_millis(20)) {
            Ok(came) => return Some(came),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) if guard.is_over() => return None,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Waits until `holds` holds.
#[track_caller]
pub fn wait_until(what: &str, mut holds: impl FnMut() -> bool) {
    wait_for(what, || holds().then_some(()));
}

/// The one clock of a test: the time of day of the PC and the passed time, stepped together.
#[derive(Clone)]
pub struct TestClock(Arc<AtomicI64>);

impl TestClock {
    pub fn at(time_of_day_ms: i64) -> Self {
        TestClock(Arc::new(AtomicI64::new(time_of_day_ms)))
    }

    pub fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    /// Goes on by this many ms.
    pub fn step(&self, ms: i64) {
        assert!(ms >= 0, "time never goes back");
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl PassedTimeSeam for TestClock {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.now() - T0)
    }
}

impl PcTimeSeam for TestClock {
    fn time_of_day(&self) -> TimeOfDayMs {
        TimeOfDayMs(self.now())
    }
}

/// The shack time of a shack without a correction: the PC's time of day.
impl ShackTimeSeam for TestClock {
    fn current_time(&self) -> CurrentTimeMs {
        CurrentTimeMs(self.now())
    }
}

/// A folder of one test's own below the system's temporary directory, removed with all it holds
/// when the test ends, also when it fails.
pub struct TestFolder(PathBuf);

impl TestFolder {
    pub fn new() -> Self {
        Self::below(&std::env::temp_dir())
    }

    /// The same below another folder, which must exist.
    pub fn below(parent: &Path) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("wsjt-rust-shack-test-{}-{n}", std::process::id());
            let path = parent.join(name);
            match fs::create_dir(&path) {
                Ok(()) => return TestFolder(path),
                // Left by a run that was stopped: another test's, so another name.
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("{}: {e}", path.display()),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// A path in the folder.
    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Default for TestFolder {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        // A thread of the shack may still close a file; the folder is then left for a moment.
        for _ in 0..100 {
            if fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}
