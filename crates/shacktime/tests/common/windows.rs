//! The time of day of the PC as Windows itself gives it to another process
//! (windows_clock/pc_clock.ps1), another way than the product's.

use std::io::{BufRead, BufReader, Lines, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// Windows' answers, from a process that ends with its test.
pub struct Windows {
    child: Child,
    input: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
}

/// Windows' time of day, given in 100 ns since the start of 1601, in whole ms since that of 1970.
pub fn unix_ms(file_time: i128) -> i64 {
    /// The start of 1970 in 100 ns since that of 1601: 369 years, 89 of them with a leap day.
    const EPOCH: i128 = (369 * 365 + 89) * 86_400 * 10_000_000;
    (file_time - EPOCH).div_euclid(10_000) as i64
}

impl Windows {
    pub fn start() -> Windows {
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
    pub fn assert_reads_the_time_of_day(&mut self, read: impl FnOnce() -> i64) {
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
