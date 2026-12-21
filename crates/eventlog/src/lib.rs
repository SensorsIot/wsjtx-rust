//! DebugAid: a line for each event the parts already compute, in `events.log` in the
//! program's directory, beside its settings. It writes only once the program has opened it, so no
//! test writes one. It goes once the live run it was made for has answered its question.
//!
//! A line: the UTC time in ms, the station's letter (`-` where none), the event. At each period
//! end a line gives the CPU time of each thread of the program during that period, the process's,
//! and the largest gap between two rounds of the radio controller's loop. A step that can take
//! long is written with its wall and CPU time where it took over [`LONG_MS`].

use std::cell::Cell;
use std::fmt::Arguments;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread::ThreadId;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
mod cpu;

/// The wall time over which a step that can take long is written.
pub const LONG_MS: u64 = 50;

static FILE: Mutex<Option<File>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
/// The latest period start reported, so that each period end is written once.
static LAST_PERIOD_MS: AtomicI64 = AtomicI64::new(i64::MIN);
/// The begin of the radio controller's latest round, and the largest gap between two rounds since
/// the period line before, in µs.
static LAST_ROUND: Mutex<Option<Instant>> = Mutex::new(None);
static ROUND_GAP_MAX_US: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static LETTER: Cell<char> = const { Cell::new('-') };
}

/// Opens the log, appending, in `directory`, and starts the thread of the period lines. A failure
/// leaves it closed. The calling thread is named `main`.
pub fn open(directory: &Path) {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(directory.join("events.log"));
    if let (Ok(file), Ok(mut kept)) = (file, FILE.lock()) {
        *kept = Some(file);
        OPEN.store(true, Ordering::SeqCst);
        #[cfg(windows)]
        {
            cpu::name_this_thread("main");
            cpu::start();
        }
    }
}

/// The station whose part this thread runs from now on.
pub fn set_letter(letter: char) {
    LETTER.with(|l| l.set(letter));
}

/// The station whose part this thread runs, for a thread it starts.
pub fn letter() -> char {
    LETTER.with(Cell::get)
}

/// Runs `call` with the events it logs counted for `letter`.
pub fn as_station<T>(letter: char, call: impl FnOnce() -> T) -> T {
    let before = LETTER.with(|l| l.replace(letter));
    let out = call();
    LETTER.with(|l| l.set(before));
    out
}

/// Whether the log is open; a caller that must work to make a line asks first.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

/// The PC's UTC time in ms.
pub fn utc_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Writes one line, where the log is open.
pub fn event(what: Arguments) {
    if !is_open() {
        return;
    }
    let Ok(mut kept) = FILE.lock() else { return };
    let Some(file) = kept.as_mut() else { return };
    let ms = utc_ms();
    let letter = LETTER.with(Cell::get);
    let _ = writeln!(file, "{ms} {letter} {what}");
}

/// `event!("…", …)`: one line, formatted.
#[macro_export]
macro_rules! event {
    ($($arg:tt)*) => {
        $crate::event(format_args!($($arg)*))
    };
}

/// A step being timed: its begin on the wall clock and the CPU time of its thread then.
pub struct Timed {
    begun: Instant,
    begun_utc_ms: i64,
    thread: ThreadId,
    /// In 100 ns; none where the PC gives none.
    cpu_before: Option<u64>,
}

impl Timed {
    /// Begins to time a step; none while the log is closed, so that a test pays nothing.
    pub fn start() -> Option<Timed> {
        if !is_open() {
            return None;
        }
        Some(Timed {
            begun: Instant::now(),
            begun_utc_ms: utc_ms(),
            thread: std::thread::current().id(),
            cpu_before: this_thread_cpu(),
        })
    }

    /// The UTC time of the begin, in ms.
    pub fn begun_utc_ms(&self) -> i64 {
        self.begun_utc_ms
    }

    /// The wall time since the begin, in ms.
    pub fn wall_ms(&self) -> u64 {
        u64::try_from(self.begun.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// The CPU time the thread that began it has used since, in ms: `-` where it is asked on
    /// another thread or the PC gives none.
    pub fn cpu_ms(&self) -> String {
        if std::thread::current().id() != self.thread {
            return "- (another thread)".to_owned();
        }
        match (self.cpu_before, this_thread_cpu()) {
            (Some(before), Some(now)) => (now.saturating_sub(before) / 10_000).to_string(),
            _ => "-".to_owned(),
        }
    }
}

/// Writes `"{what}: wall … ms, CPU … ms"` where the step `timed` took over `over_ms` on the wall.
pub fn long_step(timed: Option<Timed>, over_ms: u64, what: impl FnOnce() -> String) {
    let Some(timed) = timed else { return };
    let wall_ms = timed.wall_ms();
    if wall_ms > over_ms {
        let cpu_ms = timed.cpu_ms();
        event(format_args!(
            "long step {}: wall {wall_ms} ms, CPU {cpu_ms} ms",
            what()
        ));
    }
}

/// The CPU time of the calling thread in 100 ns.
fn this_thread_cpu() -> Option<u64> {
    #[cfg(windows)]
    {
        cpu::this_thread_time()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// A round of the radio controller's loop begins.
pub fn radio_round() {
    if !is_open() {
        return;
    }
    let now = Instant::now();
    let Ok(mut last) = LAST_ROUND.lock() else {
        return;
    };
    if let Some(before) = last.replace(now) {
        let gap_us = u64::try_from(now.duration_since(before).as_micros()).unwrap_or(u64::MAX);
        ROUND_GAP_MAX_US.fetch_max(gap_us, Ordering::Relaxed);
    }
}

/// The largest gap between two rounds of the radio controller's loop since the call before, in
/// ms; none without two rounds.
fn take_round_gap_ms() -> Option<u64> {
    let gap_us = ROUND_GAP_MAX_US.swap(0, Ordering::Relaxed);
    (gap_us > 0).then_some(gap_us / 1000)
}

/// A station's period that starts at `period_start_ms` on the shack time has begun: the period
/// before has ended. Each period end is written once, by whichever station sees it first.
pub fn period_began(period_start_ms: i64) {
    if !is_open() {
        return;
    }
    let before = LAST_PERIOD_MS.fetch_max(period_start_ms, Ordering::Relaxed);
    if period_start_ms > before {
        #[cfg(windows)]
        cpu::period_ended(period_start_ms);
    }
}
