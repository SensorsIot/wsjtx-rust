//! TC-043-005 'The time of day and the monotonic time of the real PC clock', verifying CL-043-01
//! at CaseLevel 3.
//!
//! It works with the OperatingSystem of the PC it runs on: the product's own filler
//! OperatingSystemPcTime fills pcTimePort. It reads the PC clock and never sets it.
//!
//! The ExpectedValues come from Windows itself, asked by another process
//! (windows_clock/pc_clock.ps1) just before and just after each read of the product: what the
//! product reads lies between the two. So no tolerance stands for the time the asking takes.
//!
//! Needed on the PC: Windows PowerShell.

mod common;

use std::cell::Cell;
use std::io::{BufRead, BufReader, Lines, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use common::FakeReceive;
use wstx_shacktime::clock_correction_limits::START_CORRECTION_MS;
use wstx_shacktime::pc_reading_limits::BRACKET_MAX_MS;
use wstx_shacktime::*;

/// A time of day carried on from an earlier reading adds three times rounded to whole ms.
const ROUNDING_MS: i64 = 1;

const ROUNDS: usize = 50;

/// Windows' answers, from a process that ends with its test.
struct Windows {
    child: Child,
    input: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
}

/// The PC clock as Windows gives it, each time rounded down to whole ms.
#[derive(Debug, Clone, Copy)]
struct Known {
    monotonic_ms: i64,
    time_of_day_ms: i64,
}

impl Known {
    /// From the performance counter, its counts per second, and the 100 ns since the start of 1601.
    fn of(count: i128, frequency: i128, file_time: i128) -> Known {
        /// The start of 1970 in 100 ns since that of 1601: 369 years, 89 of them with a leap day.
        const EPOCH: i128 = (369 * 365 + 89) * 86_400 * 10_000_000;
        Known {
            monotonic_ms: (count * 1000).div_euclid(frequency) as i64,
            time_of_day_ms: (file_time - EPOCH).div_euclid(10_000) as i64,
        }
    }
}

impl Windows {
    fn start() -> Windows {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/windows_clock/pc_clock.ps1"
        );
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy"])
            .args(["Bypass", "-File", file])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("Windows PowerShell runs");
        let input = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut windows = Windows {
            child,
            input,
            lines,
        };
        assert_eq!(windows.line(), "READY");
        windows
    }

    fn line(&mut self) -> String {
        self.lines
            .next()
            .expect("the script goes on")
            .expect("a line of text")
    }

    fn now(&mut self) -> Known {
        writeln!(self.input).expect("the script listens");
        let line = self.line();
        let n: Vec<i128> = line
            .split(' ')
            .map(|n| n.parse().expect("a number"))
            .collect();
        Known::of(n[0], n[1], n[2])
    }

    /// What `read` gives, with Windows' answers just before and just after it.
    fn around<T>(&mut self, read: impl FnOnce() -> T) -> (Known, T, Known) {
        let before = self.now();
        let value = read();
        (before, value, self.now())
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[track_caller]
fn assert_monotonic(before: Known, monotonic: MonotonicMs, after: Known) {
    assert!(
        (before.monotonic_ms..=after.monotonic_ms).contains(&monotonic.0),
        "{monotonic:?} between {before:?} and {after:?}"
    );
}

#[track_caller]
fn assert_time_of_day(before: Known, time_of_day_ms: i64, after: Known) {
    let from = before.time_of_day_ms - ROUNDING_MS;
    let to = after.time_of_day_ms + ROUNDING_MS;
    assert!(
        (from..=to).contains(&time_of_day_ms),
        "{time_of_day_ms} between {before:?} and {after:?}"
    );
}

// Proves: TC-043-005-P
#[test]
fn shack_time_runs_on_the_pcs_own_time_of_day_and_monotonic_time() {
    let mut windows = Windows::start();
    let told = Rc::new(Cell::new(0));
    let mut shack_time = ShackTime::new(ShackTimeSeams {
        pc_time: Box::new(OperatingSystemPcTime),
        receives: vec![Box::new(FakeReceive(told.clone()))],
    });
    for _ in 0..ROUNDS {
        let (before, pair, after) = windows.around(|| shack_time.read_slice_twin_time());
        assert_monotonic(before, pair.monotonic, after);
        assert_time_of_day(before, pair.time_of_day.0, after);
        let (before, time, after) = windows.around(|| shack_time.read_shack_time());
        assert_time_of_day(before, time.0 - START_CORRECTION_MS, after);
    }
    assert_eq!(told.get(), 0, "the PC clock did not step");
}

// Factor: the single reading at pcTimePort, its bracket
// Proves: TC-043-005-P
#[test]
fn readings_of_the_pc_clock_hold_their_time_of_day_in_a_bracket_that_can_be_kept() {
    let mut windows = Windows::start();
    let mut shortest = i64::MAX;
    for _ in 0..ROUNDS {
        let (before, reading, after) = windows.around(|| OperatingSystemPcTime.read());
        assert_monotonic(before, reading.monotonic, after);
        assert_time_of_day(before, reading.time_of_day.0, after);
        // It is rounded up, Windows' answer down.
        let monotonic_after = reading.monotonic_after.0;
        assert!(
            (reading.monotonic.0..=after.monotonic_ms + 1).contains(&monotonic_after),
            "{reading:?} before {after:?}"
        );
        shortest = shortest.min(monotonic_after - reading.monotonic.0);
    }
    // One that is interrupted fails; that every one fails is the filler's fault.
    assert!(shortest <= BRACKET_MAX_MS, "{shortest} ms at best");
}

/// The own test of Known::of: the year 2000 starts 125911584000000000 times 100 ns after the year
/// 1601 and 946684800 s after the year 1970, in UTC; both times are rounded down.
#[test]
fn known_counts_whole_ms_from_the_counters_origin_and_from_1970() {
    let known = Known::of(25_009_999, 10_000_000, 125_911_584_000_019_999);
    assert_eq!(known.monotonic_ms, 2500);
    assert_eq!(known.time_of_day_ms, 946_684_800_001);
}

/// The script's own test: its time of day is the PC's, and its counter runs forward.
#[test]
fn windows_answers_with_the_pcs_time_of_day() {
    let mut windows = Windows::start();
    let (before, now, after) = windows.around(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        now.as_millis() as i64
    });
    assert_time_of_day(before, now, after);
    assert!(before.monotonic_ms <= after.monotonic_ms);
}
