//! TC-043-005 'The time of day of the real PC clock', verifying CL-043-01 at CaseLevel 3.
//!
//! It works with the OperatingSystem of the PC it runs on: the product's own filler
//! OperatingSystemPcTime fills pcTimePort. It reads the PC clock and never sets it.
//!
//! The ExpectedValues come from Windows itself, asked by another process
//! (windows_clock/pc_clock.ps1) just before and just after each read of the product: what the
//! product reads lies between the two. So no tolerance stands for the time the asking takes.
//!
//! Needed on the PC: Windows PowerShell.

use std::io::{BufRead, BufReader, Lines, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use wsjt_rust_shacktime::*;

const ROUNDS: usize = 50;

/// Windows' answers, from a process that ends with its test.
struct Windows {
    child: Child,
    input: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
}

/// Windows' time of day, given in 100 ns since the start of 1601, in whole ms since that of 1970.
fn unix_ms(file_time: i128) -> i64 {
    /// The start of 1970 in 100 ns since that of 1601: 369 years, 89 of them with a leap day.
    const EPOCH: i128 = (369 * 365 + 89) * 86_400 * 10_000_000;
    (file_time - EPOCH).div_euclid(10_000) as i64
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
            .stderr(Stdio::null())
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

    fn now(&mut self) -> i64 {
        writeln!(self.input).expect("the script listens");
        unix_ms(self.line().parse().expect("a number"))
    }

    /// The time of day `read` gives lies between Windows' answers just before and just after it.
    #[track_caller]
    fn assert_reads_the_time_of_day(&mut self, read: impl FnOnce() -> i64) {
        let before = self.now();
        let value = read();
        let after = self.now();
        assert!(
            (before..=after).contains(&value),
            "{value} between {before} and {after}"
        );
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// Proves: TC-043-005-P
#[test]
fn shack_time_runs_on_the_pcs_own_time_of_day() {
    let mut windows = Windows::start();
    let shack_time = ShackTime::new(ShackTimeSeams {
        pc_time: Box::new(OperatingSystemPcTime),
    });
    for _ in 0..ROUNDS {
        windows.assert_reads_the_time_of_day(|| shack_time.read_shack_time().0);
        windows.assert_reads_the_time_of_day(|| shack_time.read_slice_twin_time().time_of_day.0);
    }
}

/// The own test of unix_ms: the year 2000 starts 125911584000000000 times 100 ns after the year
/// 1601 and 946684800 s after the year 1970, in UTC; the time is rounded down.
#[test]
fn unix_ms_counts_whole_ms_from_1970() {
    assert_eq!(unix_ms(125_911_584_000_019_999), 946_684_800_001);
}

/// The script's own test: its time of day is the PC's.
#[test]
fn windows_answers_with_the_pcs_time_of_day() {
    Windows::start().assert_reads_the_time_of_day(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        now.as_millis() as i64
    });
}
