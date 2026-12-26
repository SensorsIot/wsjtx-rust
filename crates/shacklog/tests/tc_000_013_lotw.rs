//! TC-000-013 'The logged QSOs uploaded to LoTW at the shack's end' (FR-037): the real ShackLog
//! with the real ShackSettings and the real ShackTime (support/real.rs), the PC's processes and
//! the TQSL simulator. Suite shacklog-simulator.
//!
//! Base run: uploadEnd taken, leftFromBefore false: two QSOs of this run; tqslPath names the TQSL
//! simulator, which takes the upload; the records are marked sent on the UTC day of the shack
//! time.
//!
//! Safety: the station location is WSJT-RUST-TEST-<uuid>; tqslPath names a copy of the simulator in
//! the test's own folder; udpTargets are empty.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use support::adif::*;
use support::folder::TestFolder;
use support::*;
use wsjt_rust_settings::{LoTWStationLocation, SettingChange};
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const CONTROL: &str = "tqsl-simulator-control.txt";
const ARGUMENTS: &str = "tqsl-simulator-arguments.txt";

fn station_location() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "WSJT-RUST-TEST-{:08x}-0000-4000-8000-{:012x}",
        std::process::id(),
        nanos as u64 & 0xffff_ffff_ffff
    )
}

/// The TQSL simulator as tqsl.exe in a folder of the test, ending with `control`.
fn simulator(control: &str) -> (TestFolder, PathBuf) {
    let folder = TestFolder::new();
    let program = folder.join("tqsl.exe");
    fs::copy(env!("CARGO_BIN_EXE_tqsl-simulator"), &program)
        .unwrap_or_else(|e| panic!("inconclusive: the TQSL simulator cannot be copied: {e}"));
    fs::write(folder.join(CONTROL), control).expect("the control file");
    (folder, program)
}

/// The station location of this name, for the shack's callsign.
fn of_shack(name: String) -> LoTWStationLocation {
    LoTWStationLocation {
        callsign: SHACK_CALL.into(),
        name,
    }
}

/// The shack log on the real neighbours, with the LoTW values the settings hold.
fn bench(location: Option<String>, program: &Path, uploads: &TestFolder) -> Bench {
    let mut b = Bench::with_real_neighbours(vec![
        SettingChange::Callsign(SHACK_CALL.into()),
        SettingChange::TqslPath(Some(program.to_string_lossy().into_owned())),
        SettingChange::LotwStationLocations(Vec::from_iter(location.map(of_shack))),
    ]);
    b.pc.tqsl_upload_folder = Some(uploads.path().to_path_buf());
    b
}

fn end_shack(b: &mut Bench) {
    b.log().shack_ends();
    let until = Instant::now() + Duration::from_secs(30);
    while !b.log().lotw_upload_done() {
        assert!(Instant::now() < until, "the upload ends within 30 s");
        b.wait_real(RUN_MS);
    }
}

fn keep(b: &mut Bench, qsos: &[CompletedQSO]) {
    for q in qsos {
        b.complete("A", q.clone());
    }
}

// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn qsos_taken_by_tqsl_are_marked_sent_on_the_day_of_the_shack_time() {
    let (tqsl, program) = simulator("0");
    let uploads = TestFolder::new();
    let mut b = bench(Some(station_location()), &program, &uploads);
    b.start();
    keep(&mut b, &[qso(1), qso(2)]);
    end_shack(&mut b);

    let day = adif_date_time(b.clock.0.get()).0;
    for r in b.records() {
        assert_eq!(r.lotw_qsl_sent, "Y");
        assert_eq!(r.lotw_qslsdate.as_deref(), Some(day.as_str()));
    }
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert!(tqsl.join(ARGUMENTS).exists(), "TQSL ran");
    assert!(uploads.files().is_empty());
}

// Factor: uploadEnd=failed
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn failed_upload_keeps_the_records_and_the_next_end_sends_them() {
    let (tqsl, program) = simulator("1");
    let uploads = TestFolder::new();
    let mut b = bench(Some(station_location()), &program, &uploads);
    b.start();
    keep(&mut b, &[qso(1), qso(2)]);
    end_shack(&mut b);
    assert_eq!(
        b.log().lotw_upload_failures(),
        [LoTWUploadFailure {
            callsign: SHACK_CALL.into(),
            cause: LoTWUploadCause::TqslFailed { exit_code: 1 },
            not_sent: 2,
        }]
    );
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "N"));

    fs::write(tqsl.join(CONTROL), "0").expect("the control file");
    b.restart();
    assert!(
        !b.log().lotw_upload_failures().is_empty(),
        "shown from the next start"
    );
    end_shack(&mut b);
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "Y"));
    assert_eq!(b.log().lotw_upload_failures(), []);
}

/// The calls of the records in the file TQSL got last, in their order.
fn calls_given(tqsl: &TestFolder) -> Vec<String> {
    let copy = fs::read_to_string(tqsl.join("tqsl-simulator-file.adi")).expect("the file TQSL got");
    copy.split("<call:")
        .skip(1)
        .map(|rest| {
            let (length, value) = rest.split_once('>').expect("the end of the tag");
            let length = length.parse().expect("the length of the call");
            value.chars().take(length).collect()
        })
        .collect()
}

// Factor: uploadEnd=skipped
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn upload_with_skipped_qsos_marks_none_and_the_next_end_sends_them_with_a_new_one() {
    let (tqsl, program) = simulator("9");
    let uploads = TestFolder::new();
    let mut b = bench(Some(station_location()), &program, &uploads);
    b.start();
    let qsos = [qso(1), qso(2), qso(3), qso(4)];
    let calls: Vec<String> = qsos.iter().map(|q| record_of(q).call).collect();
    keep(&mut b, &qsos[..3]);
    end_shack(&mut b);
    assert_eq!(calls_given(&tqsl), calls[..3]);
    let skipped = [LoTWUploadFailure {
        callsign: SHACK_CALL.into(),
        cause: LoTWUploadCause::TqslSkippedQSOs,
        not_sent: 3,
    }];
    assert_eq!(b.log().lotw_upload_failures(), skipped);
    assert_eq!(b.records().len(), 3);
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "N"));

    fs::write(tqsl.join(CONTROL), "0").expect("the control file");
    b.restart();
    assert_eq!(
        b.log().lotw_upload_failures(),
        skipped,
        "it stands from the next start"
    );
    keep(&mut b, &qsos[3..]);
    end_shack(&mut b);
    assert_eq!(calls_given(&tqsl), calls, "the same three and the new one");
    let day = adif_date_time(b.clock.0.get()).0;
    assert_eq!(b.records().len(), 4);
    for r in b.records() {
        assert_eq!(r.lotw_qsl_sent, "Y");
        assert_eq!(r.lotw_qslsdate.as_deref(), Some(day.as_str()));
    }
    assert_eq!(b.log().lotw_upload_failures(), []);
}

// Factor: uploadEnd=noStationLocation
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn without_a_station_location_nothing_is_uploaded() {
    let (tqsl, program) = simulator("0");
    let uploads = TestFolder::new();
    let mut b = bench(None, &program, &uploads);
    b.start();
    keep(&mut b, &[qso(1)]);
    end_shack(&mut b);
    assert!(!tqsl.join(ARGUMENTS).exists(), "TQSL did not run");
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "N"));
    assert_eq!(b.log().lotw_upload_failures(), []);
}

// Factor: leftFromBefore=true
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn records_left_from_an_earlier_run_go_with_this_end() {
    let (tqsl, program) = simulator("0");
    let uploads = TestFolder::new();
    let mut b = bench(None, &program, &uploads);
    b.start();
    keep(&mut b, &[qso(1)]);
    end_shack(&mut b);
    b.real_settings()
        .save(vec![SettingChange::LotwStationLocations(vec![of_shack(
            station_location(),
        )])]);
    b.restart();
    keep(&mut b, &[qso(2)]);
    end_shack(&mut b);

    let copy = fs::read_to_string(tqsl.join("tqsl-simulator-file.adi")).expect("the file TQSL got");
    for r in b.records() {
        assert_eq!(r.lotw_qsl_sent, "Y");
        assert!(
            copy.contains(&format!("<call:{}>{}", r.call.len(), r.call)),
            "{copy}"
        );
    }
}
