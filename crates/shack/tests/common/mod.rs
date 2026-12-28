//! What the tests of the VerificationCases of WsjtRustShack share.
//!
//! - `adif`: a reader of ADIF texts of the tests' own.
//! - `band_sound`: the sound of the FT-8 Band Simulator at the seams of `program`, over a socket.
//! - `course`: a course on `program`, checked at each step from its start to its end.
//! - `external_log`: a reader of what an external log is given of a logged QSO.
//! - `gzip`: a reader of gzip of the tests' own.
//! - `ipfix`: a reader of the reports to PSK Reporter of the tests' own.
//! - `web`: the far end of the operator link, a WebSocket client of the tests' own.
//! - `program`: the assembled program, with TestFakes only at the OutsideThings and the clock.
//! - `signal`: FT8 and FT4 audio made by the receive tests' own coder, for the band of `program`.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod adif;
pub mod band_sound;
pub mod course;
pub mod external_log;
pub mod gzip;
pub mod ipfix;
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
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_shack::{PassedTimeMs, PassedTimeSeam, ShackTimeSeam};
use wsjt_rust_shacktime::{CurrentTimeMs, PcTimeSeam, TimeOfDayMs};

/// The longest a test waits for what must come: a protection against hanging, never a
/// requirement.
pub const HANGS: Duration = Duration::from_secs(60);

/// Noon UTC, the start of an even FT8 and FT4 period, in ms since the Unix epoch.
pub const T0: i64 = 1_797_249_600_000;

/// Waits until `look` gives something.
#[track_caller]
pub fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(start.elapsed() < HANGS, "{what} did not come");
        thread::sleep(Duration::from_millis(5));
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
