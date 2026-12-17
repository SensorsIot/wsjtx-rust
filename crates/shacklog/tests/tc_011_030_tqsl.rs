//! TC-011-030 'TQSL found, run and ended at the shack's end' ('CL-010-33'), on the TQSL
//! simulator with the PC's processes (OperatingSystemTqsl, UploadFolder). Suite
//! shacklog-simulator.
//!
//! Base run: tqslFound byPath, tqslEnd exitZero: tqslPath names the simulator, copied as
//! tqsl.exe into the test's own folder; it ends with exit code 0.
//!
//! Safety: the station location is WSTX-TEST-<uuid>; tqslPath names only the test's folder; the
//! search path is the test's folder alone while a test needs it, and a tqsl.exe where Windows
//! looks first stops the test as inconclusive.

mod support;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use support::adif::*;
use support::folder::TestFolder;
use support::*;
use wstx_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const LIMIT_MS: i64 = log_limits::LOTW_UPLOAD_MAX_SECONDS * 1000;
const CONTROL: &str = "tqsl-simulator-control.txt";
const ARGUMENTS: &str = "tqsl-simulator-arguments.txt";
const FILE_COPY: &str = "tqsl-simulator-file.adi";

/// A station location no operator has: WSTX-TEST- and a UUID of this run.
fn station_location() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "WSTX-TEST-{:08x}-0000-4000-8000-{:012x}",
        std::process::id(),
        nanos as u64 & 0xffff_ffff_ffff
    )
}

/// The simulator as tqsl.exe in a folder of the test, with its control line.
struct Simulator {
    folder: TestFolder,
}

impl Simulator {
    fn new(control: &str) -> Simulator {
        let folder = TestFolder::new();
        fs::copy(
            env!("CARGO_BIN_EXE_tqsl-simulator"),
            folder.join("tqsl.exe"),
        )
        .unwrap_or_else(|e| panic!("inconclusive: the TQSL simulator cannot be copied: {e}"));
        fs::write(folder.join(CONTROL), control).expect("the control file");
        Simulator { folder }
    }

    fn program(&self) -> PathBuf {
        self.folder.join("tqsl.exe")
    }

    fn arguments(&self) -> Option<Vec<String>> {
        let text = fs::read_to_string(self.folder.join(ARGUMENTS)).ok()?;
        Some(text.lines().map(String::from).collect())
    }

    fn file_copy(&self) -> Option<String> {
        fs::read_to_string(self.folder.join(FILE_COPY)).ok()
    }
}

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

/// A shack log with these QSOs, the PC's TQSL running and an upload folder of the test.
fn bench(tqsl_path: Option<PathBuf>, uploads: &TestFolder) -> Bench {
    let mut b = Bench::unstarted();
    b.pc.tqsl_upload_folder = Some(uploads.path().to_path_buf());
    {
        let mut s = b.settings.0.borrow_mut();
        s.lotw_station_location = Some(station_location());
        s.tqsl_path = tqsl_path.map(|p| p.to_string_lossy().into_owned());
    }
    b.start();
    for n in [1, 2] {
        b.complete("A", qso(n));
    }
    b.until(|log| !log.saving());
    b
}

/// ShackEnds, then the shack log runs at the pace of the PC until lotwUploadDone.
fn end_shack(b: &mut Bench) {
    b.log().shack_ends();
    let until = Instant::now() + Duration::from_secs(30);
    while !b.log().lotw_upload_done() {
        assert!(Instant::now() < until, "the upload ends within 30 s");
        b.wait_real(RUN_MS);
    }
}

#[track_caller]
fn assert_taken(
    b: &mut Bench,
    sim: &Simulator,
    uploads: &TestFolder,
    records: &[wstx_ranking::shack_log::ShackLogRecord],
) {
    let location = b
        .settings
        .0
        .borrow()
        .lotw_station_location
        .clone()
        .expect("set");
    let arguments = sim.arguments().expect("TQSL ran");
    assert_eq!(arguments.len(), 8, "{arguments:?}");
    assert_eq!(
        &arguments[..7],
        ["-d", "-u", "-a", "compliant", "-x", "-l", location.as_str()]
    );
    let copy = sim.file_copy().expect("the file TQSL was given");
    assert!(copy.starts_with("ADIF Export\n"), "{copy}");
    for r in records {
        assert!(copy.contains(&record_line(r)), "{copy}");
    }
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "Y"));
    assert_eq!(b.log().lotw_upload_failure(), None);
    assert!(uploads.files().is_empty(), "the upload file is removed");
}

// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_named_by_its_path_takes_the_upload() {
    let sim = Simulator::new("0");
    let uploads = TestFolder::new();
    let mut b = bench(Some(sim.program()), &uploads);
    let records = b.records();
    end_shack(&mut b);
    assert_taken(&mut b, &sim, &uploads, &records);
}

// Factor: tqslFound=bySearchPath
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_found_by_the_search_path_takes_the_upload() {
    no_tqsl_where_windows_looks_first();
    let sim = Simulator::new("0");
    let uploads = TestFolder::new();
    let _path = SearchPathGuard::only(sim.folder.path());
    let mut b = bench(None, &uploads);
    let records = b.records();
    end_shack(&mut b);
    assert_taken(&mut b, &sim, &uploads, &records);
}

// Factor: tqslFound=notFound
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_that_cannot_be_started_fails_as_not_found() {
    let sim = Simulator::new("0");
    let uploads = TestFolder::new();
    let missing = sim.folder.join("missing").join("tqsl.exe");
    let mut b = bench(Some(missing), &uploads);
    end_shack(&mut b);
    assert_eq!(
        b.log().lotw_upload_failure(),
        Some(LoTWUploadFailure {
            cause: LoTWUploadCause::TqslNotFound,
            not_sent: 2,
        })
    );
    assert!(sim.arguments().is_none(), "the simulator did not run");
    assert!(uploads.files().is_empty());
}

// Factor: tqslEnd=otherExitCode
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_exit_code_other_than_0_8_9_fails_with_it() {
    let sim = Simulator::new("1");
    let uploads = TestFolder::new();
    let mut b = bench(Some(sim.program()), &uploads);
    end_shack(&mut b);
    assert_eq!(
        b.log().lotw_upload_failure(),
        Some(LoTWUploadFailure {
            cause: LoTWUploadCause::TqslFailed { exit_code: 1 },
            not_sent: 2,
        })
    );
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "N"));
    assert!(uploads.files().is_empty());
}

// Factor: tqslEnd=noEnd
// Proves: TC-011-030-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn tqsl_not_ended_within_the_limit_is_ended() {
    let sim = Simulator::new("no end");
    let uploads = TestFolder::new();
    let mut b = bench(Some(sim.program()), &uploads);
    b.log().shack_ends();
    let started = Instant::now() + Duration::from_secs(10);
    while sim.arguments().is_none() {
        assert!(Instant::now() < started, "TQSL starts within 10 s");
        b.wait_real(RUN_MS);
    }
    b.wait(LIMIT_MS + RUN_MS);
    end_shack(&mut b);

    assert_eq!(
        b.log().lotw_upload_failure(),
        Some(LoTWUploadFailure {
            cause: LoTWUploadCause::TimeLimit,
            not_sent: 2,
        })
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
    assert!(uploads.files().is_empty());
}
