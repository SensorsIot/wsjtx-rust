//! What the tests of the VerificationCases of WsjtRustShack share. fakes.rs tests every helper and
//! TestFake of it.
//!
//! - `band_sound`: the sound of the FT-8 Band Simulator at the seams of `program`, over a socket.
//! - `budget`: two BrowserPages on one thin link, and the judgement whether it keeps up.
//! - `gzip`: a reader of gzip of the tests' own.
//! - `web`: the far end of the operator link, an HTTP/1.1 and WebSocket client of the tests' own.
//! - `uis`: the real ShackUI and StationUIs behind UisSeam, with TestFakes for their owners.
//! - `link`: an operator link that listens, over `uis`.
//! - `mcp`: an agent of the tests' own, and an agent link over `uis`.
//! - `relay`: the network between a browser and the link, which a test can cut.
//! - `program`: the assembled program, with TestFakes only at the OutsideThings and the clock.
//! - `values`: a value for every name the ShackUI is given, by the tab it is given with.
//! - `signal`: FT8 and FT4 audio made by the receive tests' own coder, for the band of `program`.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod band_sound;
pub mod budget;
pub mod gzip;
/// The JSON reader of the settings' tests, so that the product's JSON is judged by another, and
/// the record of an unfinished change of the settings, as those tests write it.
#[path = "../../../settings/tests/common/json.rs"]
pub mod json;
pub mod link;
pub mod mcp;
pub mod program;
pub mod relay;
/// The FT8 and FT4 coder of the receive tests, so that the product's audio is judged by another.
#[path = "../../../receive/tests/common/signal.rs"]
pub mod signal;
pub mod uis;
pub mod values;
pub mod web;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use wsjt_rust_shack::{PassedTimeMs, PassedTimeSeam, ShackTimeSeam};
use wsjt_rust_shacktime::{CurrentTimeMs, PcTimeSeam, TimeOfDayMs};

/// The longest a test waits for what must come: a protection against hanging, never a
/// requirement.
pub const HANGS: Duration = Duration::from_secs(60);

/// Noon UTC, the start of an even FT8 and FT4 period, in ms since the Unix epoch.
pub const T0: i64 = 1_797_249_600_000;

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

/// The one clock of a test: the time of day of the PC and the passed time, stepped together. It
/// keeps which threads read the passed time and how often, so that a test can wait until a thread
/// of the shack has seen a step.
#[derive(Clone)]
pub struct TestClock(Arc<ClockState>);

struct ClockState {
    now: AtomicI64,
    /// The time each thread read last, and how often in a row it read that time.
    readers: Mutex<HashMap<ThreadId, (i64, u64)>>,
    /// Those of these threads that have ended.
    ended: Mutex<HashSet<ThreadId>>,
}

/// Stands in the thread's own storage, which the PC drops as the thread ends, however it ends.
struct ReaderEnd {
    clock: Weak<ClockState>,
    thread: ThreadId,
}

impl Drop for ReaderEnd {
    fn drop(&mut self) {
        if let Some(clock) = self.clock.upgrade() {
            if let Ok(mut ended) = clock.ended.lock() {
                ended.insert(self.thread);
            }
        }
    }
}

thread_local! {
    static READER_ENDS: RefCell<Vec<ReaderEnd>> = const { RefCell::new(Vec::new()) };
}

impl TestClock {
    pub fn at(time_of_day_ms: i64) -> Self {
        TestClock(Arc::new(ClockState {
            now: AtomicI64::new(time_of_day_ms),
            readers: Mutex::default(),
            ended: Mutex::default(),
        }))
    }

    pub fn now(&self) -> i64 {
        self.0.now.load(Ordering::SeqCst)
    }

    /// Goes on by this many ms.
    pub fn step(&self, ms: i64) {
        assert!(ms >= 0, "time never goes back");
        self.0.now.fetch_add(ms, Ordering::SeqCst);
    }

    /// The threads that have read the passed time so far.
    pub fn readers(&self) -> HashSet<ThreadId> {
        let readers = self.0.readers.lock().expect("the readers");
        readers.keys().copied().collect()
    }

    /// How often the thread has read the passed time as it is now.
    pub fn reads_now(&self, thread: ThreadId) -> u64 {
        let readers = self.0.readers.lock().expect("the readers");
        match readers.get(&thread) {
            Some((at, reads)) if *at == self.now() => *reads,
            _ => 0,
        }
    }

    /// Whether a thread that has read the passed time has ended: it reads no more.
    pub fn reader_has_ended(&self, thread: ThreadId) -> bool {
        self.0.ended.lock().expect("the ended").contains(&thread)
    }

    /// Goes on to this time of day.
    pub fn step_to(&self, time_of_day_ms: i64) {
        self.step(time_of_day_ms - self.now());
    }
}

impl PassedTimeSeam for TestClock {
    fn read(&self) -> PassedTimeMs {
        let mut readers = self.0.readers.lock().expect("the readers");
        let now = self.now();
        let thread = thread::current().id();
        if !readers.contains_key(&thread) {
            let clock = Arc::downgrade(&self.0);
            let end = ReaderEnd { clock, thread };
            // A thread that is ending already keeps nothing more.
            let _ = READER_ENDS.try_with(|ends| ends.borrow_mut().push(end));
        }
        let (at, reads) = readers.entry(thread).or_insert((now, 0));
        if *at != now {
            (*at, *reads) = (now, 0);
        }
        *reads += 1;
        PassedTimeMs(now - T0)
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

    /// The names of what the folder holds, in order.
    pub fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.0).expect("the test's folder");
        let mut names: Vec<String> = entries
            .map(|entry| entry.expect("an entry").file_name())
            .map(|name| name.into_string().expect("a name"))
            .collect();
        names.sort();
        names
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
