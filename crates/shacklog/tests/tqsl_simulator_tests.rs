//! The tests of the TQSL simulator, by the test cases of its specification
//! (simulators/tqsl_simulator.md). They prove nothing of the product and carry no TestTag.

mod support;

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use support::TqslSimulator;

/// A guard against a run that hangs, well above what a run takes.
const HANG: Duration = Duration::from_secs(60);

/// What the signed file holds before its QSOs.
const HEAD: &str = "<TQSL_IDENT:14>tqsl-simulator\n\
                    <Rec_Type:5>tCERT\n<CERT_UID:1>1\n<CERTIFICATE:11>no\ncert\neof\n<eor>\n\
                    <Rec_Type:8>tSTATION\n<STATION_UID:1>1\n<CERT_UID:1>1\n<CALL:5>Q0SIM\n<eor>\n";

/// A record of an ADIF file with these fields.
fn record(fields: &[(&str, &str)]) -> String {
    let field = |(name, value): &(&str, &str)| format!("<{name}:{}>{value} ", value.len());
    fields.iter().map(field).collect::<String>() + "<eor>\n"
}

/// The fields of a QSO that can be signed.
fn fields(call: &str) -> [(&str, &str); 5] {
    [
        ("call", call),
        ("band", "20m"),
        ("mode", "FT8"),
        ("qso_date", "20261214"),
        ("time_on", "120159"),
    ]
}

fn qso(call: &str) -> String {
    record(&fields(call))
}

/// The record of a QSO of `fields` in the signed file.
fn contact(call: &str, mode: &str, time: &str) -> String {
    format!(
        "<Rec_Type:8>tCONTACT\n<STATION_UID:1>1\n<CALL:{}>{call}\n<BAND:3>20M\n<MODE:{}>{mode}\n\
         <QSO_DATE:10>2026-12-14\n<QSO_TIME:9>{time}\n<SIGN_LOTW_V2.0:9:6>no\nsign\n=\n<eor>\n",
        call.len(),
        mode.len()
    )
}

fn ft8(call: &str) -> String {
    contact(call, "FT8", "12:01:59Z")
}

/// Writes the ADIF file of these records into the simulator's folder.
fn adif(sim: &TqslSimulator, records: &str) -> PathBuf {
    let path = sim.folder.join("log.adi");
    let text = format!("A log\n<adif_ver:5>3.1.4 <call:6>HB9BLA\n<eoh>\n{records}");
    fs::write(&path, text).expect("the ADIF file of the test");
    path
}

fn signed_path(sim: &TqslSimulator) -> PathBuf {
    sim.folder.join("log.tq8")
}

/// The text of the signed file; none where there is none.
fn signed(sim: &TqslSimulator) -> Option<String> {
    let bytes = fs::read(signed_path(sim)).ok()?;
    let mut text = String::new();
    let mut gzip = flate2::read::MultiGzDecoder::new(bytes.as_slice());
    gzip.read_to_string(&mut text).expect("a gzip of UTF-8");
    Some(text)
}

fn start(sim: &TqslSimulator, arguments: &[OsString]) -> Child {
    Command::new(sim.program())
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the simulator starts")
}

/// Runs the simulator with these arguments to its end; its exit code.
#[track_caller]
fn run(sim: &TqslSimulator, arguments: &[OsString]) -> i32 {
    let mut child = start(sim, arguments);
    let until = Instant::now() + HANG;
    loop {
        if let Some(status) = child.try_wait().expect("the state of the run") {
            return status.code().expect("an exit code");
        }
        if Instant::now() > until {
            end(&mut child);
            panic!("the run did not end within {HANG:?}");
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn end(child: &mut Child) {
    child.kill().expect("the run is ended");
    child.wait().expect("the run has ended");
}

/// These options, `-o` with the signed file and the ADIF file.
fn arguments(sim: &TqslSimulator, options: &[&str]) -> Vec<OsString> {
    let mut all: Vec<OsString> = options.iter().map(Into::into).collect();
    all.push("-o".into());
    all.push(signed_path(sim).into());
    all.push(sim.folder.join("log.adi").into());
    all
}

/// Signs these records with `-a all`; the exit code.
#[track_caller]
fn sign(sim: &TqslSimulator, records: &str) -> i32 {
    adif(sim, records);
    run(sim, &arguments(sim, &["-a", "all"]))
}

/// The names of the records in the simulator's folder.
fn recorded(sim: &TqslSimulator) -> Vec<String> {
    let files = sim.folder.files().into_iter().map(|(name, _)| name);
    files.filter(|n| n.contains("-run-")).collect()
}

// Test case: TQSL-SIM-01
#[test]
fn every_qso_is_signed_in_the_form_of_tqsl() {
    let sim = TqslSimulator::new("");
    let other = record(&[
        ("CALL", "dl2abc"),
        ("Band", "20m"),
        ("MODE", "MFSK"),
        ("SubMode", "ft4"),
        ("QSO_DATE", "20261214"),
        ("TIME_ON", "120200"),
    ]);
    assert_eq!(sign(&sim, &(qso("DL1ABC") + &other)), 0);
    let expected = [HEAD, &ft8("DL1ABC"), &contact("DL2ABC", "FT4", "12:02:00Z")].concat();
    assert_eq!(signed(&sim), Some(expected));
}

// Test case: TQSL-SIM-02
#[test]
fn call_left_out_ends_with_9_and_the_other_is_signed() {
    let sim = TqslSimulator::new("\n  leave out:  dl1abc  \n\n");
    assert_eq!(sign(&sim, &(qso("DL1ABC") + &qso("DL2ABC"))), 9);
    assert_eq!(signed(&sim), Some(HEAD.to_owned() + &ft8("DL2ABC")));
}

// Test case: TQSL-SIM-03
#[test]
fn no_qso_signed_ends_with_8_and_no_signed_file() {
    let sim = TqslSimulator::new("leave out: DL1ABC\nleave out: DL2ABC");
    for records in [qso("DL1ABC") + &qso("DL2ABC"), String::new()] {
        assert_eq!(sign(&sim, &records), 8, "{records:?}");
        assert_eq!(signed(&sim), None, "{records:?}");
    }
}

// Test case: TQSL-SIM-04
#[test]
fn qso_signed_before_stands_twice_with_a_all() {
    let sim = TqslSimulator::new("signed before: dl1abc");
    assert_eq!(sign(&sim, &(qso("DL1ABC") + &qso("DL2ABC"))), 0);
    let expected = [HEAD, &ft8("DL1ABC"), &ft8("DL1ABC"), &ft8("DL2ABC")].concat();
    assert_eq!(signed(&sim), Some(expected));
}

// Test case: TQSL-SIM-05
#[test]
fn qso_signed_before_is_left_out_without_a_all() {
    for options in [["-a", "compliant"].as_slice(), &[]] {
        let sim = TqslSimulator::new("signed before: DL1ABC");
        adif(&sim, &(qso("DL1ABC") + &qso("DL2ABC")));
        assert_eq!(run(&sim, &arguments(&sim, options)), 9, "{options:?}");
        let expected = HEAD.to_owned() + &ft8("DL2ABC");
        assert_eq!(signed(&sim), Some(expected), "{options:?}");
    }
}

// Test case: TQSL-SIM-06
#[test]
fn seconds_are_those_of_the_qso_or_00() {
    let mut short = fields("DL2ABC");
    short[4].1 = "1202";
    let records = qso("DL1ABC") + &record(&short);
    let second = contact("DL2ABC", "FT8", "12:02:00Z");
    for (control, first) in [("", "12:01:59Z"), ("seconds: 00", "12:01:00Z")] {
        let sim = TqslSimulator::new(control);
        assert_eq!(sign(&sim, &records), 0, "{control:?}");
        let expected = [HEAD, &contact("DL1ABC", "FT8", first), &second].concat();
        assert_eq!(signed(&sim), Some(expected), "{control:?}");
    }
}

// Test case: TQSL-SIM-07
#[test]
fn each_kind_of_run_takes_its_own_ends_in_order_then_the_last() {
    let sim = TqslSimulator::new("sign: 5\nupload: 11\nsign: -1\nupload: 12\nsign: 7");
    adif(&sim, &qso("DL1ABC"));
    let (signs, uploads) = (arguments(&sim, &[]), arguments(&sim, &["-u"]));
    let runs = [
        (&signs, 5),
        (&uploads, 11),
        (&signs, -1),
        (&signs, 7),
        (&uploads, 12),
        (&uploads, 12),
        (&signs, 7),
    ];
    for (n, (arguments, code)) in runs.into_iter().enumerate() {
        assert_eq!(run(&sim, arguments), code, "run {}", n + 1);
    }
}

// Test case: TQSL-SIM-08
#[test]
fn signed_file_follows_the_end_given() {
    let of_none = Some(HEAD.to_owned());
    let of_one = Some(HEAD.to_owned() + &ft8("DL1ABC"));
    for (control, code, expected) in [
        ("sign: 0\nleave out: DL1ABC", 0, of_none),
        ("sign: 9", 9, of_one),
        ("sign: 1", 1, None),
        ("sign: 8", 8, None),
    ] {
        let sim = TqslSimulator::new(control);
        assert_eq!(sign(&sim, &qso("DL1ABC")), code, "{control:?}");
        assert_eq!(signed(&sim), expected, "{control:?}");
    }
}

// Test case: TQSL-SIM-09
#[test]
fn run_without_an_end_is_recorded_and_goes_on() {
    for (control, options) in [("sign: no end", [].as_slice()), ("upload: no end", &["-u"])] {
        let sim = TqslSimulator::new(control);
        adif(&sim, &qso("DL1ABC"));
        let mut child = start(&sim, &arguments(&sim, options));
        let until = Instant::now() + HANG;
        let arguments_file = sim.folder.join("tqsl-simulator-run-1-arguments.txt");
        while !arguments_file.exists() && Instant::now() < until {
            thread::sleep(Duration::from_millis(5));
        }
        let records = recorded(&sim);
        thread::sleep(Duration::from_millis(500));
        let ended = child.try_wait().expect("the state of the run");
        if ended.is_none() {
            end(&mut child);
        }
        assert_eq!(ended, None, "{control:?}");
        let both = [
            "tqsl-simulator-run-1-arguments.txt",
            "tqsl-simulator-run-1-file.adi",
        ];
        assert_eq!(records, both, "{control:?}");
        assert_eq!(signed(&sim), None, "{control:?}");
    }
}

// Test case: TQSL-SIM-10
#[test]
fn upload_ends_with_0_where_any_is_signed_and_writes_no_signed_file() {
    let one = "leave out: DL1ABC";
    let both = "leave out: DL1ABC\nleave out: DL2ABC";
    for (control, code) in [("", 0), (one, 0), (both, 8)] {
        let sim = TqslSimulator::new(control);
        adif(&sim, &(qso("DL1ABC") + &qso("DL2ABC")));
        let arguments = arguments(&sim, &["-u", "-a", "all"]);
        assert_eq!(run(&sim, &arguments), code, "{control:?}");
        assert_eq!(signed(&sim), None, "{control:?}");
    }
}

// Test case: TQSL-SIM-11
#[test]
fn lengths_count_bytes() {
    let sim = TqslSimulator::new("");
    // Counted in characters, the value would take the "<" of the call with it.
    let text = "<name:3>Zü".to_owned() + &qso("DL1ABC");
    assert_eq!(sign(&sim, &text), 0);
    assert_eq!(signed(&sim), Some(HEAD.to_owned() + &ft8("DL1ABC")));
}

// Test case: TQSL-SIM-12
#[test]
fn qso_without_a_whole_call_band_date_and_time_is_not_signed() {
    let whole = fields("DL1ABC");
    let mut broken: Vec<Vec<(&str, &str)>> = Vec::new();
    for name in ["call", "band", "qso_date", "time_on"] {
        broken.push(whole.into_iter().filter(|(n, _)| *n != name).collect());
    }
    for (name, value) in [
        ("call", ""),
        ("band", ""),
        ("qso_date", "2026121"),
        ("qso_date", "202612140"),
        ("qso_date", "2026-2-4"),
        ("time_on", "120"),
        ("time_on", "12015"),
        ("time_on", "1201590"),
        ("time_on", "12:1"),
    ] {
        let with = |(n, v)| if n == name { (n, value) } else { (n, v) };
        broken.push(whole.into_iter().map(with).collect());
    }
    for fields in broken {
        let sim = TqslSimulator::new("");
        let records = record(&fields) + &qso("DL2ABC");
        assert_eq!(sign(&sim, &records), 9, "{fields:?}");
        let expected = HEAD.to_owned() + &ft8("DL2ABC");
        assert_eq!(signed(&sim), Some(expected), "{fields:?}");
    }
}

/// An argument with a character that is not Unicode, and what is recorded of it.
#[cfg(windows)]
fn not_unicode() -> (OsString, &'static str) {
    use std::os::windows::ffi::OsStringExt;
    let wide = [u16::from(b'a'), 0xD800, u16::from(b'b')];
    (OsString::from_wide(&wide), "a\u{FFFD}b")
}

#[cfg(not(windows))]
fn not_unicode() -> (OsString, &'static str) {
    use std::os::unix::ffi::OsStringExt;
    (OsString::from_vec(b"a\xFFb".to_vec()), "a\u{FFFD}b")
}

// Test case: TQSL-SIM-13
#[test]
fn each_run_records_its_file_and_its_arguments_under_its_number() {
    let sim = TqslSimulator::new("");
    let (argument, read) = not_unicode();
    let given: [(Vec<OsString>, String); 3] = [
        (vec!["-x".into()], "-x\n".into()),
        (
            vec!["-u".into(), "-l".into(), "Zürich 1".into(), "".into()],
            "-u\n-l\nZürich 1\n\n".into(),
        ),
        (vec![argument], format!("{read}\n")),
    ];
    let mut expected = Vec::new();
    for (n, (mut arguments, lines)) in (1..).zip(given) {
        // Bytes that are no UTF-8 are copied as they are.
        let path = sim.folder.join(&format!("given-{n}.adi"));
        let content = [qso(&format!("DL{n}ABC")).as_bytes(), b"\xFF\r\n"].concat();
        fs::write(&path, &content).expect("a file of the test");
        arguments.push(path.clone().into());
        assert_eq!(run(&sim, &arguments), 0, "run {n}");
        let lines = format!("{lines}{}\n", path.display());
        let name = |of: &str| format!("tqsl-simulator-run-{n}-{of}");
        expected.push((name("arguments.txt"), lines.into_bytes()));
        expected.push((name("file.adi"), content));
    }
    let mut records = sim.folder.files();
    records.retain(|(name, _)| name.contains("-run-"));
    assert_eq!(records, expected);
}

// Test case: TQSL-SIM-14
#[test]
fn last_argument_without_a_file_is_recorded_without_a_copy() {
    let sim = TqslSimulator::new("");
    assert_eq!(run(&sim, &arguments(&sim, &[])), 8);
    assert_eq!(recorded(&sim), ["tqsl-simulator-run-1-arguments.txt"]);
    assert_eq!(signed(&sim), None);
}

// Test case: TQSL-SIM-15
#[test]
fn runs_count_from_1_again_once_the_records_are_taken_out() {
    let sim = TqslSimulator::new("sign: 5\nsign: 7");
    assert_eq!(sign(&sim, &qso("DL1ABC")), 5);
    let first = recorded(&sim);
    for name in &first {
        fs::remove_file(sim.folder.join(name)).expect("a record is taken out");
    }
    assert_eq!(sign(&sim, &qso("DL1ABC")), 5);
    assert_eq!(recorded(&sim), first);
    assert_eq!(sign(&sim, &qso("DL1ABC")), 7);
}

// Test case: TQSL-SIM-16
#[test]
fn run_without_a_control_file_ends_with_255_and_is_recorded() {
    let sim = TqslSimulator::new("");
    let control = sim.folder.join("tqsl-simulator-control.txt");
    fs::remove_file(control).expect("the control file is taken out");
    assert_eq!(sign(&sim, &qso("DL1ABC")), 255);
    assert_eq!(recorded(&sim).len(), 2);
    assert_eq!(signed(&sim), None);
}

// Test case: TQSL-SIM-17
#[test]
fn control_file_it_cannot_understand_ends_with_255() {
    for control in [
        b"leave in: DL1ABC".as_slice(),
        b"leave out DL1ABC",
        b"seconds: 30",
        b"sign: soon",
        b"upload: 1.5",
        b"sign:",
        b"leave out: \xFF",
    ] {
        let sim = TqslSimulator::new("");
        let file = sim.folder.join("tqsl-simulator-control.txt");
        fs::write(file, control).expect("the control file");
        let shown = String::from_utf8_lossy(control);
        assert_eq!(sign(&sim, &qso("DL1ABC")), 255, "{shown}");
        assert_eq!(signed(&sim), None, "{shown}");
    }
}

// Test case: TQSL-SIM-18
#[test]
fn file_that_stands_there_is_written_over_and_not_emptied() {
    let sim = TqslSimulator::new("");
    assert_eq!(sign(&sim, &qso("DL1ABC")), 0);
    let new = fs::read(signed_path(&sim)).expect("the signed file");
    let mut expected = vec![b'x'; new.len() + 1000];
    fs::write(signed_path(&sim), &expected).expect("a file that stands there");
    assert_eq!(sign(&sim, &qso("DL1ABC")), 0);
    expected[..new.len()].copy_from_slice(&new);
    let after = fs::read(signed_path(&sim)).expect("the signed file");
    assert!(
        after == expected,
        "{} bytes, the old rest kept",
        after.len()
    );
}

// Test case: TQSL-SIM-19
#[test]
fn signed_file_that_cannot_be_written_leaves_the_exit_code() {
    let sim = TqslSimulator::new("");
    let file = adif(&sim, &qso("DL1ABC"));
    let path = sim.folder.join("not-there").join("log.tq8");
    let arguments = ["-o".into(), path.clone().into(), file.into()];
    assert_eq!(run(&sim, &arguments), 0);
    assert!(!path.exists());
}
