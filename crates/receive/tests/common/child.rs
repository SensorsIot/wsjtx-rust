//! A test that needs a second process runs a test of its own binary, which is ignored in every
//! other run, with the value it needs in an environment variable.

#![allow(dead_code)]

use std::os::windows::process::CommandExt;
use std::process::Command;

use wsjt_rust_receive::DecodedMessage;

pub const VALUE: &str = "WSJT_RUST_RECEIVE_CHILD";
/// The lines of the child's report begin so.
const LINE: &str = "CHILD|";

/// The value the parent gave; none outside a child.
pub fn value() -> Option<String> {
    std::env::var(VALUE).ok()
}

/// Runs the ignored test of this name in a process of its own, on one logical processor or on
/// all, and gives its report.
#[track_caller]
pub fn run(test: &str, value: &str, one_processor: bool) -> Vec<String> {
    let exe = std::env::current_exe().expect("the test binary");
    let args = format!("--exact {test} --ignored --nocapture --test-threads=1");
    let mut command = if one_processor {
        let mut command = Command::new("cmd");
        command.raw_arg(format!(
            "/c start \"\" /affinity 1 /b /wait \"{}\" {args}",
            exe.display()
        ));
        command
    } else {
        let mut command = Command::new(exe);
        command.raw_arg(args);
        command
    };
    let output = command.env(VALUE, value).output().expect("the child runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "the child {test}: {stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lines = stdout.lines().filter_map(|l| l.strip_prefix(LINE));
    lines.map(String::from).collect()
}

/// One line of the child's report. It begins a line of its own: the test runner has written the
/// test's name before it, without an end of line.
pub fn report(line: &str) {
    println!("\n{LINE}{line}");
}

/// What a PowerShell expression gives about this process.
pub fn of_this_process(property: &str) -> String {
    let expression = format!("(Get-Process -Id {}).{property}", std::process::id());
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &expression])
        .output()
        .expect("PowerShell runs");
    String::from_utf8_lossy(&output.stdout).trim().into()
}

/// A decoded message as the report carries it: its text and the values CL-007-08 compares.
pub fn line_of(m: &DecodedMessage) -> String {
    format!("{}|{}|{}|{}", m.content, m.snr_db, m.dt_s, m.frequency_hz)
}

/// The same decoded messages in the same order, as CL-007-08 compares them.
#[track_caller]
pub fn assert_same(a: &[String], b: &[String], dt_s: f64, hz: f64) {
    let fields = |l: &String| -> (String, i32, f64, f64) {
        let f: Vec<&str> = l.split('|').collect();
        let number = |s: &str| s.parse::<f64>().unwrap();
        (
            f[0].into(),
            f[1].parse().unwrap(),
            number(f[2]),
            number(f[3]),
        )
    };
    assert_eq!(a.len(), b.len(), "{a:?}\n{b:?}");
    for (x, y) in a.iter().map(fields).zip(b.iter().map(fields)) {
        assert_eq!((&x.0, x.1), (&y.0, y.1), "{a:?}\n{b:?}");
        assert!((x.2 - y.2).abs() <= dt_s, "{x:?} {y:?}");
        assert!((x.3 - y.3).abs() <= hz, "{x:?} {y:?}");
    }
}
