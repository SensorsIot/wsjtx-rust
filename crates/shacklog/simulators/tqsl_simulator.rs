//! The TQSL simulator: a program the tests of the shack log run in place of ARRL's TQSL
//! (WsjtRustShackLog::LoTWUploadLink, 'CL-010-33'). It signs with no certificate, uploads nothing and
//! opens no network connection; it records and never judges. The product never runs it, and no
//! installation carries it.
//!
//! A test copies it as `tqsl.exe` into a folder of its own and writes the control file
//! `tqsl-simulator-control.txt` next to it. Each line of it, none needed, is one of
//!
//! - `leave out: <call>`: a QSO with this call cannot be signed;
//! - `signed before: <call>`: a QSO with this call was signed in an earlier run. With `-a all` it is
//!   signed again and stands in the signed file twice, as TQSL 2.8.2 and later write it; with any
//!   other `-a` it is left out;
//! - `seconds: 00`: the signed file has 00 for the seconds of every QSO;
//! - `sign: <end>` and `upload: <end>`: the end of a run without `-u` and of one with it. Several
//!   lines of a kind are for the runs of that kind in their order, and the last for every later one.
//!   An end is an exit code, a whole number, or `no end`.
//!
//! A run reads the ADIF file its last argument names, each length counted in bytes. A QSO without a
//! call, band, date or time cannot be signed. Without an end in the control file a run without `-u`
//! ends with 0 where every QSO is signed, 9 where some are and 8 where none is, and one with `-u`
//! with 0 where any is signed, else 8. A run without `-u` that ends with 0 or 9 has written the
//! signed file to the path `-o` names (WsjtRustCarriers::TQSL, signedFile); like TQSL it does not
//! empty a file that stands there.
//!
//! Before it ends or waits, run n of the folder, counted from 1, writes into the folder, each file
//! whole and in this order:
//!
//! - `tqsl-simulator-run-<n>-file.adi`: a copy of the file its last argument names, where that file
//!   can be read;
//! - `tqsl-simulator-run-<n>-arguments.txt`: its arguments without the program's own path, one per
//!   line, each line ending with a line feed, in UTF-8 (a character that is not Unicode becomes
//!   U+FFFD).
//!
//! A test that takes these files out has the runs counted from 1 again. Without a control file it can
//! read and understand, a run ends with exit code 255.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use flate2::write::GzEncoder;
use flate2::Compression;

/// The control file, next to the program.
const CONTROL_FILE: &str = "tqsl-simulator-control.txt";
/// The control file's word for a run that does not end.
const NO_END: &str = "no end";
/// The exit code without a control file it can use.
const NO_CONTROL_EXIT: u8 = 255;

/// How a run ends.
#[derive(Clone, Copy)]
enum End {
    Exit(i32),
    NoEnd,
}

/// What the control file asks for.
#[derive(Default)]
struct Control {
    leave_out: Vec<String>,
    signed_before: Vec<String>,
    no_seconds: bool,
    sign: Vec<End>,
    upload: Vec<End>,
}

/// A QSO of the ADIF file.
struct Qso {
    call: String,
    band: String,
    /// YYYYMMDD.
    date: String,
    /// HHMM or HHMMSS.
    time: String,
    mode: String,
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
    let uploads = has(&arguments, "-u");
    let earlier_of_kind = earlier_runs(&folder, uploads);
    let content = arguments.last().and_then(|given| fs::read(given).ok());
    if let Err(error) = record(&folder, &arguments, content.as_deref()) {
        eprintln!("tqsl-simulator: the run could not be recorded: {error}");
    }
    let Some(control) = control(&folder) else {
        return ExitCode::from(NO_CONTROL_EXIT);
    };
    let qsos = qsos(&content.unwrap_or_default());
    let signs_all = value_of(&arguments, "-a").is_some_and(|a| a == "all");
    let signed: Vec<&Qso> = qsos
        .iter()
        .flat_map(|qso| std::iter::repeat_n(qso, times_signed(qso, &control, signs_all)))
        .collect();
    let all = qsos
        .iter()
        .all(|qso| times_signed(qso, &control, signs_all) > 0);
    let ends = if uploads {
        &control.upload
    } else {
        &control.sign
    };
    let end = ends.get(earlier_of_kind).or(ends.last()).copied();
    let end = end.unwrap_or(End::Exit(match (signed.is_empty(), all || uploads) {
        (true, _) => 8,
        (false, true) => 0,
        (false, false) => 9,
    }));
    if let (End::Exit(0 | 9), false, Some(path)) = (end, uploads, value_of(&arguments, "-o")) {
        if let Err(error) = write_signed(Path::new(path), &signed, control.no_seconds) {
            eprintln!("tqsl-simulator: the signed file could not be written: {error}");
        }
    }
    match end {
        End::Exit(code) => std::process::exit(code),
        End::NoEnd => loop {
            thread::sleep(Duration::from_secs(3600));
        },
    }
}

fn folder_of_program() -> io::Result<PathBuf> {
    let program = std::env::current_exe()?;
    program
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the program has no folder"))
}

fn has(arguments: &[OsString], option: &str) -> bool {
    arguments.iter().any(|argument| argument == option)
}

/// The argument after `option`.
fn value_of<'a>(arguments: &'a [OsString], option: &str) -> Option<&'a OsString> {
    let at = arguments.iter().position(|argument| argument == option)?;
    arguments.get(at + 1)
}

fn arguments_file(folder: &Path, run: usize) -> PathBuf {
    folder.join(format!("tqsl-simulator-run-{run}-arguments.txt"))
}

/// The runs recorded in the folder, each as its arguments.
fn runs(folder: &Path) -> Vec<String> {
    (1..)
        .map_while(|run| fs::read_to_string(arguments_file(folder, run)).ok())
        .collect()
}

/// The number of runs recorded with `-u`, or of those without it.
fn earlier_runs(folder: &Path, uploads: bool) -> usize {
    let of_kind = |run: &&String| run.lines().any(|argument| argument == "-u") == uploads;
    runs(folder).iter().filter(of_kind).count()
}

/// Writes the records of this run.
fn record(folder: &Path, arguments: &[OsString], content: Option<&[u8]>) -> io::Result<()> {
    let run = runs(folder).len() + 1;
    if let Some(content) = content {
        write_whole(
            &folder.join(format!("tqsl-simulator-run-{run}-file.adi")),
            content,
        )?;
    }
    let mut lines = String::new();
    for argument in arguments {
        lines.push_str(&argument.to_string_lossy());
        lines.push('\n');
    }
    write_whole(&arguments_file(folder, run), lines.as_bytes())
}

/// Writes a file under another name first and renames it, so that a reader finds it whole.
fn write_whole(path: &Path, content: &[u8]) -> io::Result<()> {
    let partial = path.with_extension("partial");
    fs::write(&partial, content)?;
    fs::rename(&partial, path)
}

fn control(folder: &Path) -> Option<Control> {
    let text = fs::read_to_string(folder.join(CONTROL_FILE)).ok()?;
    let mut control = Control::default();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (name, value) = line.split_once(':')?;
        let value = value.trim();
        match name {
            "leave out" => control.leave_out.push(value.to_uppercase()),
            "signed before" => control.signed_before.push(value.to_uppercase()),
            "seconds" if value == "00" => control.no_seconds = true,
            "sign" => control.sign.push(end(value)?),
            "upload" => control.upload.push(end(value)?),
            _ => return None,
        }
    }
    Some(control)
}

fn end(text: &str) -> Option<End> {
    if text == NO_END {
        return Some(End::NoEnd);
    }
    text.parse().ok().map(End::Exit)
}

/// How often a QSO stands in the signed file.
fn times_signed(qso: &Qso, control: &Control, signs_all: bool) -> usize {
    let is_whole = ![&qso.call, &qso.band].iter().any(|v| v.is_empty())
        && qso.date.len() == 8
        && matches!(qso.time.len(), 4 | 6)
        && [&qso.date, &qso.time]
            .iter()
            .all(|v| v.bytes().all(|b| b.is_ascii_digit()));
    if !is_whole || control.leave_out.contains(&qso.call) {
        return 0;
    }
    match (control.signed_before.contains(&qso.call), signs_all) {
        (false, _) => 1,
        (true, true) => 2,
        (true, false) => 0,
    }
}

/// The QSOs of an ADIF file.
fn qsos(content: &[u8]) -> Vec<Qso> {
    let mut qsos = Vec::new();
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut rest = content;
    while let Some(start) = rest.iter().position(|b| *b == b'<') {
        rest = &rest[start + 1..];
        let Some(end) = rest.iter().position(|b| *b == b'>') else {
            break;
        };
        let tag = String::from_utf8_lossy(&rest[..end]).to_lowercase();
        rest = &rest[end + 1..];
        if tag == "eoh" {
            fields.clear();
        } else if tag == "eor" {
            let value = |name: &str| {
                let field = fields.iter().find(|(n, _)| n == name);
                field.map(|(_, v)| v.trim().to_uppercase())
            };
            qsos.push(Qso {
                call: value("call").unwrap_or_default(),
                band: value("band").unwrap_or_default(),
                date: value("qso_date").unwrap_or_default(),
                time: value("time_on").unwrap_or_default(),
                mode: value("submode").or(value("mode")).unwrap_or_default(),
            });
            fields.clear();
        } else {
            let mut parts = tag.split(':');
            let name = parts.next().unwrap_or_default().to_owned();
            let length = parts.next().and_then(|length| length.parse().ok());
            let (value, after) = rest.split_at(length.unwrap_or(0).min(rest.len()));
            fields.push((name, String::from_utf8_lossy(value).into_owned()));
            rest = after;
        }
    }
    qsos
}

/// Writes the signed file of these QSOs, over the start of a file that stands there.
fn write_signed(path: &Path, signed: &[&Qso], no_seconds: bool) -> io::Result<()> {
    let mut content = String::from(
        "<TQSL_IDENT:14>tqsl-simulator\n\
         <Rec_Type:5>tCERT\n<CERT_UID:1>1\n<CERTIFICATE:11>no\ncert\neof\n<eor>\n\
         <Rec_Type:8>tSTATION\n<STATION_UID:1>1\n<CERT_UID:1>1\n<CALL:5>Q0SIM\n<eor>\n",
    );
    let field = |name: &str, value: &str| format!("<{name}:{}>{value}\n", value.len());
    for qso in signed {
        let seconds = match qso.time.get(4..6) {
            Some(seconds) if !no_seconds => seconds,
            _ => "00",
        };
        let (date, time) = (&qso.date, &qso.time);
        content.push_str(&field("Rec_Type", "tCONTACT"));
        content.push_str(&field("STATION_UID", "1"));
        content.push_str(&field("CALL", &qso.call));
        content.push_str(&field("BAND", &qso.band));
        content.push_str(&field("MODE", &qso.mode));
        let date = format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..]);
        content.push_str(&field("QSO_DATE", &date));
        let time = format!("{}:{}:{seconds}Z", &time[..2], &time[2..4]);
        content.push_str(&field("QSO_TIME", &time));
        content.push_str("<SIGN_LOTW_V2.0:9:6>no\nsign\n=\n<eor>\n");
    }
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    let mut encoder = GzEncoder::new(file, Compression::best());
    encoder.write_all(content.as_bytes())?;
    encoder.finish()?.sync_all()
}
