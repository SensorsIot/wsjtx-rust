//! The TQSL simulator: a program the tests of the shack log run in place of ARRL's TQSL
//! (WsjtRustShackLog::LoTWUploadLink, 'CL-010-33'). It records and never judges; it uploads nothing
//! and opens no network connection. The product never runs it, and no installation carries it.
//!
//! A test copies it as `tqsl.exe` into a folder of its own and writes the control file
//! `tqsl-simulator-control.txt` next to it. Its one line is an exit code, a whole number, or
//! `no end`; white space around it counts nothing.
//!
//! At each run the simulator first takes out the records of an earlier run, then writes into its
//! folder, each file whole before it ends or waits:
//! - `tqsl-simulator-arguments.txt`: its arguments without the program's own path, one per line,
//!   each line ending with a line feed, in UTF-8 (a character that is not Unicode becomes U+FFFD);
//! - `tqsl-simulator-file.adi`: a copy of the file its last argument names, where that file can
//!   be read; else no such file.
//!
//! Then it ends with the exit code of the control file, or does not end until it is ended. Without
//! a control file it can read and understand, it ends with exit code 255.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

/// The control file, next to the program.
const CONTROL_FILE: &str = "tqsl-simulator-control.txt";
/// The record of the arguments.
const ARGUMENTS_FILE: &str = "tqsl-simulator-arguments.txt";
/// The copy of the file TQSL was given.
const FILE_COPY: &str = "tqsl-simulator-file.adi";
/// The control file's word for a run that does not end.
const NO_END: &str = "no end";
/// The exit code without a control file it can use.
const NO_CONTROL_EXIT: u8 = 255;

/// What the control file asks for.
enum Control {
    Exit(i32),
    NoEnd,
}

fn main() -> ExitCode {
    let folder = match folder_of_program() {
        Ok(folder) => folder,
        Err(error) => {
            eprintln!("tqsl-simulator: its own folder cannot be found: {error}");
            return ExitCode::from(NO_CONTROL_EXIT);
        }
    };
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    if let Err(error) = record(&folder, &arguments) {
        eprintln!("tqsl-simulator: the run could not be recorded: {error}");
    }
    match control(&folder) {
        Some(Control::Exit(code)) => std::process::exit(code),
        Some(Control::NoEnd) => loop {
            thread::sleep(Duration::from_secs(3600));
        },
        None => ExitCode::from(NO_CONTROL_EXIT),
    }
}

fn folder_of_program() -> io::Result<PathBuf> {
    let program = std::env::current_exe()?;
    program
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the program has no folder"))
}

/// Writes the records of this run in place of those of an earlier one.
fn record(folder: &Path, arguments: &[OsString]) -> io::Result<()> {
    for name in [ARGUMENTS_FILE, FILE_COPY] {
        match fs::remove_file(folder.join(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    let mut lines = String::new();
    for argument in arguments {
        lines.push_str(&argument.to_string_lossy());
        lines.push('\n');
    }
    write_whole(folder, ARGUMENTS_FILE, lines.as_bytes())?;
    if let Some(given) = arguments.last() {
        if let Ok(content) = fs::read(given) {
            write_whole(folder, FILE_COPY, &content)?;
        }
    }
    Ok(())
}

/// Writes a file under another name first and renames it, so that a reader finds it whole.
fn write_whole(folder: &Path, name: &str, content: &[u8]) -> io::Result<()> {
    let partial = folder.join(format!("{name}.partial"));
    fs::write(&partial, content)?;
    fs::rename(&partial, folder.join(name))
}

fn control(folder: &Path) -> Option<Control> {
    let text = fs::read_to_string(folder.join(CONTROL_FILE)).ok()?;
    let line = text.trim();
    if line == NO_END {
        return Some(Control::NoEnd);
    }
    line.parse().ok().map(Control::Exit)
}
