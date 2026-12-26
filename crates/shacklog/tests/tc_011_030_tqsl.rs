//! TC-011-030 'TQSL found, run and ended at the shack's end' ('CL-010-33'), on the TQSL
//! simulator with the PC's processes (OperatingSystemTqsl, UploadFolder). Suite
//! shacklog-simulator.
//!
//! Base run: tqslFound byPath, tqslEnd exitZero, signed all: tqslPath names the simulator, copied
//! as tqsl.exe into the test's own folder; it signs both QSOs, and both runs end with exit code 0.
//!
//! Safety: the station location is WSJT-RUST-TEST-<uuid>; tqslPath names only the test's folder;
//! the search path is the test's folder alone while a test needs it, and a tqsl.exe where Windows
//! looks first stops the test as inconclusive.

mod support;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use support::adif::*;
use support::folder::TestFolder;
use support::real::{station_location, TqslSimulator};
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const LIMIT_MS: i64 = log_limits::LOTW_UPLOAD_MAX_SECONDS * 1000;

/// The search path is the test's folder alone until it is dropped.
struct SearchPathGuard {
    before: Option<OsString>,
}

impl SearchPathGuard {
    fn only(folder: &Path) -> SearchPathGuard {
        let before = std::env::var_os("PATH");
        std::env::set_var("PATH", folder);
        SearchPathGuard { before }
    }
}

impl Drop for SearchPathGuard {
    fn drop(&mut self) {
        match self.before.take() {
            Some(path) => std::env::set_var("PATH", path),
            None => std::env::remove_var("PATH"),
        }
    }
}

/// Stops as inconclusive where a tqsl.exe stands where Windows looks before the search path.
fn no_tqsl_where_windows_looks_first() {
    let mut first: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        first.push(dir);
    }
    if let Ok(dir) = std::env::current_dir() {
        first.push(dir);
    }
    if let Some(root) = std::env::var_os("SystemRoot") {
        let root = PathBuf::from(root);
        first.push(root.join("System32"));
        first.push(root.join("System"));
        first.push(root);
    }
    for dir in first {
        if dir.join("tqsl.exe").exists() {
            panic!("inconclusive: a tqsl.exe stands in {}", dir.display());
        }
    }
}

/// A shack log with the QSOs 1 and 2, the PC's TQSL running and an upload folder of the test.
fn bench(tqsl_path: Option<PathBuf>, uploads: &TestFolder) -> Bench {
    let mut b = Bench::unstarted();
    b.pc.tqsl_upload_folder = Some(uploads.path().to_path_buf());
    b.station_locations(&[(SHACK_CALL, &station_location())]);
    b.settings.0.borrow_mut().tqsl_path = tqsl_path.map(|p| p.to_string_lossy().into_owned());
    b.start();
    for n in [1, 2] {
        b.complete("A", qso(n));
    }
    b
}

/// The failure of the upload of the two QSOs of `bench`.
fn failure(cause: LoTWUploadCause) -> [LoTWUploadFailure; 1] {
    [LoTWUploadFailure {
        callsign: SHACK_CALL.into(),
        cause,
        not_sent: 2,
    }]
}

/// ShackEnds, then the shack log runs at the pace of the PC until lotwUploadDone; no file of the
/// upload stands then.
fn end_shack(b: &mut Bench, uploads: &TestFolder) {
    b.log().shack_ends();
    let until = Instant::now() + Duration::from_secs(30);
    while !b.log().lotw_upload_done() {
        assert!(Instant::now() < until, "the upload ends within 30 s");
        b.wait_real(RUN_MS);
    }
    assert_eq!(uploads.files(), [], "each file is removed");
}

/// TQSL ran twice, by the commands of LoTWUploadLink: it got the two records, the latest first,
/// to sign and those `signed` to upload.
#[track_caller]
fn assert_runs(b: &Bench, sim: &TqslSimulator, signed: &[ShackLogRecord]) {
    let location = b.settings.0.borrow().lotw_station_locations[0].name.clone();
    let runs = sim.runs();
    assert_eq!(runs.len(), 2, "{runs:?}");
    let own = ["-a", "all", "-x", "-l", &location, "-c", SHACK_CALL];
    let file = runs[0].arguments.last().expect("the file");
    let signed_file = Path::new(file).with_extension("tq8");
    let signed_file = signed_file.to_str().expect("a path of the test");
    let sign = [&["-d"], own.as_slice(), &["-o", signed_file, file]].concat();
    assert_eq!(runs[0].arguments, sign);
    let file = runs[1].arguments.last().expect("the file");
    let upload = [&["-d", "-u"], own.as_slice(), &[file.as_str()]].concat();
    assert_eq!(runs[1].arguments, upload);

    let part = [2, 1].map(|n| record_of(&qso(n)));
    for (run, records) in runs.iter().zip([part.as_slice(), signed]) {
        let (_, lines) = run.text.split_once("<eoh>\n").expect("a header");
        let expected: String = records.iter().map(upload_line).collect();
        assert_eq!(lines, expected);
    }
}

/// Both records were signed and uploaded and are marked sent.
#[track_caller]
fn assert_taken(b: &mut Bench, sim: &TqslSimulator) {
    assert_runs(b, sim, &[2, 1].map(|n| record_of(&qso(n))));
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "Y"));
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert_eq!(b.log().lotw_not_signed(), []);
}

// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_named_by_its_path_signs_and_takes_the_upload() {
    let sim = TqslSimulator::new("");
    let uploads = TestFolder::new();
    let mut b = bench(Some(sim.program()), &uploads);
    end_shack(&mut b, &uploads);
    assert_taken(&mut b, &sim);
}

// Factor: tqslFound=bySearchPath
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_found_by_the_search_path_takes_the_upload() {
    no_tqsl_where_windows_looks_first();
    let sim = TqslSimulator::new("");
    let uploads = TestFolder::new();
    let _path = SearchPathGuard::only(sim.folder.path());
    let mut b = bench(None, &uploads);
    end_shack(&mut b, &uploads);
    assert_taken(&mut b, &sim);
}

// Factor: tqslFound=notFound
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_that_cannot_be_started_fails_as_not_found() {
    let sim = TqslSimulator::new("");
    let uploads = TestFolder::new();
    let missing = sim.folder.join("missing").join("tqsl.exe");
    let mut b = bench(Some(missing), &uploads);
    end_shack(&mut b, &uploads);
    assert_eq!(
        b.log().lotw_upload_failures(),
        failure(LoTWUploadCause::TqslNotFound)
    );
    assert_eq!(sim.runs(), [], "the simulator did not run");
}

// Factor: tqslEnd=otherExitCode
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn exit_code_other_than_0_8_9_of_the_signing_run_fails_with_it() {
    let sim = TqslSimulator::new("sign: 1");
    let uploads = TestFolder::new();
    let mut b = bench(Some(sim.program()), &uploads);
    end_shack(&mut b, &uploads);
    assert_eq!(
        b.log().lotw_upload_failures(),
        failure(LoTWUploadCause::TqslFailed { exit_code: 1 })
    );
    assert_eq!(sim.runs().len(), 1, "no second run");
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "N"));
}

// Factor: tqslEnd=noEnd
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_not_ended_within_the_limit_is_ended() {
    let sim = TqslSimulator::new("sign: no end");
    let uploads = TestFolder::new();
    let mut b = bench(Some(sim.program()), &uploads);
    b.log().shack_ends();
    let started = Instant::now() + Duration::from_secs(10);
    while sim.runs().is_empty() {
        assert!(Instant::now() < started, "TQSL starts within 10 s");
        b.wait_real(RUN_MS);
    }
    b.wait(LIMIT_MS + RUN_MS);
    end_shack(&mut b, &uploads);

    assert_eq!(
        b.log().lotw_upload_failures(),
        failure(LoTWUploadCause::TimeLimit)
    );
    let program = sim.program();
    let until = Instant::now() + Duration::from_secs(5);
    while fs::remove_file(&program).is_err() {
        assert!(
            Instant::now() < until,
            "TQSL's process has ended: its program can be removed"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The one TQSL leaves out of its signed file is not uploaded and gets the mark not signed.
// Factor: signed=some
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn only_the_qso_in_the_signed_file_is_uploaded_and_the_other_is_named() {
    let left_out = record_of(&qso(2));
    let sim = TqslSimulator::new(&format!("leave out: {}", left_out.call));
    let uploads = TestFolder::new();
    let mut b = bench(Some(sim.program()), &uploads);
    end_shack(&mut b, &uploads);

    assert_runs(&b, &sim, &[record_of(&qso(1))]);
    let sent: Vec<String> = b.records().into_iter().map(|r| r.lotw_qsl_sent).collect();
    assert_eq!(sent, ["Y", "N"]);
    assert_eq!(b.log().lotw_upload_failures(), []);
    let count = LoTWNotSigned {
        callsign: SHACK_CALL.into(),
        count: 1,
    };
    assert_eq!(b.log().lotw_not_signed(), [count]);
    assert_eq!(b.log().lotw_not_signed_qsos()[0].call, left_out.call);
}

/// The first end stands for one that left its signed file, which holds the QSO TQSL leaves out at
/// the next: nothing of it counts there.
// Factor: signed=some
// Proves: TC-011-030-E
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn signed_file_an_earlier_end_left_does_not_count_at_the_next() {
    let sim = TqslSimulator::new("sign: 1");
    let uploads = TestFolder::new();
    let mut b = bench(Some(sim.program()), &uploads);
    end_shack(&mut b, &uploads);
    let runs = sim.runs();
    let left = PathBuf::from(runs[0].argument_of("-o").expect("the signed file"));
    let records = [1, 2].map(|n| record_of(&qso(n)));
    let contacts = records.iter().map(|r| signed_contact(r, "20m", false));
    let content = signed_head(SHACK_CALL) + &contacts.collect::<String>();
    fs::write(&left, gzip(&[content.as_bytes()])).expect("the file of the earlier end");

    sim.control(&format!("leave out: {}", records[1].call));
    b.restart();
    b.log().shack_ends();
    let until = Instant::now() + Duration::from_secs(30);
    while !b.log().lotw_upload_done() {
        assert!(Instant::now() < until, "the upload ends within 30 s");
        b.wait_real(RUN_MS);
    }
    let sent: Vec<String> = b.records().into_iter().map(|r| r.lotw_qsl_sent).collect();
    assert_eq!(sent, ["Y", "N"]);
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert_eq!(sim.runs()[2].calls(), [records[0].call.clone()]);
    let others = uploads.files().into_iter().map(|(name, _)| name);
    let others: Vec<_> = others
        .filter(|name| !left.ends_with(name.as_str()))
        .collect();
    assert_eq!(others, [] as [String; 0], "none of its own files stands");
}
