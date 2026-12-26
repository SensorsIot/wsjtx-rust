//! TC-000-013 'The logged QSOs uploaded to LoTW at the shack's end' (FR-037): the real ShackLog
//! with the real ShackSettings and the real ShackTime (support/real.rs), the PC's processes and
//! the TQSL simulator. Suite shacklog-simulator.
//!
//! Base run: uploadEnd taken, qsosToSend newToTQSL, leftFromBefore false: two QSOs of this run;
//! tqslPath names the TQSL simulator, which signs both and takes the upload; the records are marked
//! sent on the UTC day of the shack time.
//!
//! Safety: each station location begins with WSJT-RUST-TEST-<uuid>; tqslPath names a copy of the
//! simulator in the test's own folder; udpTargets are empty.

mod support;

use std::time::{Duration, Instant};

use support::adif::*;
use support::folder::TestFolder;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::{LoTWStationLocation, SettingChange};
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const LIMIT_MS: i64 = log_limits::LOTW_UPLOAD_MAX_SECONDS * 1000;
const FIRST_PART: usize = log_limits::LOTW_FIRST_PART_QSOS_MAX;

/// The station location of this name, for this callsign.
fn location_of(callsign: &str, name: String) -> LoTWStationLocation {
    LoTWStationLocation {
        callsign: callsign.into(),
        name,
    }
}

/// The station location of this name, for the shack's callsign.
fn of_shack(name: String) -> LoTWStationLocation {
    location_of(SHACK_CALL, name)
}

/// The shack log on the real neighbours, with the LoTW values the settings hold.
fn bench(location: Option<String>, sim: &TqslSimulator, uploads: &TestFolder) -> Bench {
    bench_with(Vec::from_iter(location.map(of_shack)), sim, uploads)
}

/// The same with these station locations.
fn bench_with(
    locations: Vec<LoTWStationLocation>,
    sim: &TqslSimulator,
    uploads: &TestFolder,
) -> Bench {
    let mut b = Bench::with_real_neighbours(vec![
        SettingChange::Callsign(SHACK_CALL.into()),
        SettingChange::TqslPath(Some(sim.program().to_string_lossy().into_owned())),
        SettingChange::LotwStationLocations(locations),
    ]);
    b.pc.tqsl_upload_folder = Some(uploads.path().to_path_buf());
    b
}

/// Runs the shack log at the pace of the PC until `done`.
#[track_caller]
fn run_until(b: &mut Bench, what: &str, done: impl Fn(&mut Bench) -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !done(b) {
        assert!(Instant::now() < until, "{what} within 30 s");
        b.wait_real(RUN_MS);
    }
}

#[track_caller]
fn end_shack(b: &mut Bench) {
    b.log().shack_ends();
    run_until(b, "the upload ends", |b| b.log().lotw_upload_done());
}

fn keep(b: &mut Bench, qsos: &[CompletedQSO]) {
    for q in qsos {
        b.complete("A", q.clone());
    }
}

/// Every record is marked sent on the UTC day of the shack time, and no failure is kept.
#[track_caller]
fn assert_all_sent(b: &mut Bench) {
    let day = adif_date_time(b.clock.0.get()).0;
    for r in b.records() {
        assert_eq!(r.lotw_qsl_sent, "Y");
        assert_eq!(r.lotw_qslsdate.as_deref(), Some(day.as_str()));
    }
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert_eq!(b.log().lotw_not_signed(), []);
}

fn failure(cause: LoTWUploadCause, not_sent: usize) -> [LoTWUploadFailure; 1] {
    [LoTWUploadFailure {
        callsign: SHACK_CALL.into(),
        cause,
        not_sent,
    }]
}

/// The calls of these QSOs.
fn calls<const N: usize>(numbers: [u32; N]) -> Vec<String> {
    numbers.map(|n| qso(n).call).to_vec()
}

/// The calls each run of TQSL was given, with whether it uploads.
fn given(sim: &TqslSimulator) -> Vec<(bool, Vec<String>)> {
    let runs = sim.runs();
    runs.iter().map(|r| (r.uploads(), r.calls())).collect()
}

// Factor: base
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn qsos_taken_by_tqsl_are_marked_sent_on_the_day_of_the_shack_time() {
    let sim = TqslSimulator::new("");
    let uploads = TestFolder::new();
    let mut b = bench(Some(station_location()), &sim, &uploads);
    b.start();
    keep(&mut b, &[qso(1), qso(2)]);
    end_shack(&mut b);

    assert_all_sent(&mut b);
    assert_eq!(given(&sim), [(false, calls([2, 1])), (true, calls([2, 1]))]);
    assert_eq!(uploads.files(), []);
}

// Factor: uploadEnd=failed
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn failed_upload_keeps_the_records_and_the_next_end_sends_them() {
    let sim = TqslSimulator::new("upload: 1");
    let uploads = TestFolder::new();
    let mut b = bench(Some(station_location()), &sim, &uploads);
    b.start();
    keep(&mut b, &[qso(1), qso(2)]);
    end_shack(&mut b);
    let failed = failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 2);
    assert_eq!(b.log().lotw_upload_failures(), failed);
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "N"));

    sim.control("");
    b.restart();
    assert_eq!(
        b.log().lotw_upload_failures(),
        failed,
        "shown from the next start"
    );
    end_shack(&mut b);
    assert_all_sent(&mut b);
}

// Factor: uploadEnd=noStationLocation
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn without_a_station_location_nothing_is_uploaded() {
    let sim = TqslSimulator::new("");
    let uploads = TestFolder::new();
    let mut b = bench(None, &sim, &uploads);
    b.start();
    keep(&mut b, &[qso(1)]);
    end_shack(&mut b);
    assert_eq!(sim.runs(), [], "TQSL did not run");
    assert!(b.records().iter().all(|r| r.lotw_qsl_sent == "N"));
    assert_eq!(b.log().lotw_upload_failures(), []);
}

/// The settings hold the two station locations in the other order than that of the callsigns, and the
/// shack's callsign is the second of these.
// Factor: uploadEnd=twoLogs
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn the_qsos_of_two_callsigns_go_in_two_uploads_each_signed_for_its_callsign() {
    const OTHER: &str = "DL1XYZ";
    let sim = TqslSimulator::new("");
    let uploads = TestFolder::new();
    let [of_other, own] = ["other", "own"].map(|which| format!("{}-{which}", station_location()));
    let locations = vec![
        location_of(SHACK_CALL, own.clone()),
        location_of(OTHER, of_other.clone()),
    ];
    let mut b = bench_with(locations, &sim, &uploads);
    let logs = [
        (OTHER, of_other, record_of(&qso_as(OTHER, 1))),
        (SHACK_CALL, own, record_of(&qso(2))),
    ];
    for (callsign, _, record) in &logs {
        b.put_log(callsign, std::slice::from_ref(record));
    }
    b.start();
    end_shack(&mut b);

    let runs = sim.runs();
    assert_eq!(runs.len(), 4, "two uploads of two runs each: {runs:?}");
    let day = adif_date_time(b.clock.0.get()).0;
    for (runs, (callsign, location, record)) in runs.chunks(2).zip(logs) {
        let uploading = [runs[0].uploads(), runs[1].uploads()];
        assert_eq!(uploading, [false, true], "signed, then uploaded: {runs:?}");
        for run in runs {
            assert_eq!(run.argument_of("-c"), Some(callsign));
            assert_eq!(run.argument_of("-l"), Some(location.as_str()));
            let given = records_for_tqsl(&run.text);
            let given: Vec<_> = given
                .iter()
                .map(|r| (r.call.as_str(), r.station_callsign.as_deref()))
                .collect();
            assert_eq!(given, [(record.call.as_str(), Some(callsign))]);
        }
        let text = std::fs::read_to_string(b.file_of(callsign)).expect("its log file");
        let sent = ShackLogRecord {
            lotw_qsl_sent: "Y".into(),
            lotw_qslsdate: Some(day.clone()),
            ..record
        };
        assert_eq!(records_for_tqsl(&text), [sent], "the log of {callsign}");
    }
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert_eq!(b.log().lotw_not_signed(), []);
    assert_eq!(uploads.files(), []);
}

/// The simulator leaves a QSO it signed before out where it is not asked for all, as TQSL does.
// Factor: qsosToSend=signedBefore
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn qso_tqsl_signed_before_is_sent_with_the_others() {
    let sim = TqslSimulator::new(&format!("signed before: {}", qso(1).call));
    let uploads = TestFolder::new();
    let mut b = bench(Some(station_location()), &sim, &uploads);
    b.start();
    keep(&mut b, &[qso(1), qso(2)]);
    end_shack(&mut b);
    assert_eq!(given(&sim), [(false, calls([2, 1])), (true, calls([2, 1]))]);
    assert_all_sent(&mut b);
}

// Factor: qsosToSend=notSigned
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn qso_tqsl_cannot_sign_is_named_from_the_next_start_until_it_is_sent() {
    let sim = TqslSimulator::new(&format!("leave out: {}\nseconds: 00", qso(2).call));
    let uploads = TestFolder::new();
    let mut b = bench(Some(station_location()), &sim, &uploads);
    b.start();
    keep(&mut b, &[qso(1), qso(2), qso(3)]);
    end_shack(&mut b);
    assert_eq!(
        given(&sim),
        [(false, calls([3, 2, 1])), (true, calls([3, 1]))]
    );

    b.restart();
    let sent: Vec<String> = b.records().into_iter().map(|r| r.lotw_qsl_sent).collect();
    assert_eq!(sent, ["Y", "N", "Y"]);
    assert_eq!(b.log().lotw_upload_failures(), []);
    let count = LoTWNotSigned {
        callsign: SHACK_CALL.into(),
        count: 1,
    };
    assert_eq!(b.log().lotw_not_signed(), [count]);
    let r = record_of(&qso(2));
    let named = LoTWNotSignedQSO {
        callsign: SHACK_CALL.into(),
        call: r.call,
        qso_date: r.qso_date,
        time_on: r.time_on,
        band: r.band,
        mode: r.mode,
    };
    assert_eq!(b.log().lotw_not_signed_qsos(), [named]);

    sim.control("");
    end_shack(&mut b);
    assert_all_sent(&mut b);
    b.restart();
    assert_eq!(b.log().lotw_not_signed(), [], "named no more");
}

/// Each of the first two ends sends one part, and the run of TQSL that signs the next does not
/// end; the third end sends the rest.
// Factor: qsosToSend=largeLog
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn log_too_large_for_one_end_is_sent_over_several_the_newest_qso_first() {
    let sim = TqslSimulator::new("sign: 0\nsign: no end\nsign: 0\nsign: no end\nsign: 0");
    let uploads = TestFolder::new();
    let mut b = bench(Some(station_location()), &sim, &uploads);
    let count = 2 * FIRST_PART + 50;
    let records: Vec<_> = (0..count as u32).map(|n| record_of(&qso(n))).collect();
    b.put_log(SHACK_CALL, &records);
    b.start();
    let mut left = count;
    for (end, runs) in [(1, 3), (2, 6)] {
        b.log().shack_ends();
        run_until(&mut b, "the second part begins", |_| {
            sim.runs().len() == runs
        });
        b.wait(LIMIT_MS);
        run_until(&mut b, "the upload ends", |b| b.log().lotw_upload_done());
        left -= FIRST_PART;
        let stopped = failure(LoTWUploadCause::TimeLimit, left);
        assert_eq!(b.log().lotw_upload_failures(), stopped, "end {end}");
        b.restart();
        assert_eq!(b.log().lotw_upload_failures(), stopped, "end {end}");
        if end == 1 {
            let new = CompletedQSO {
                call: "Q0NEW".into(),
                ..qso(count as u32)
            };
            keep(&mut b, &[new]);
            left += 1;
        }
    }
    assert_eq!(sim.runs()[3].calls()[0], "Q0NEW", "first at the second end");
    end_shack(&mut b);
    assert_eq!(b.records().len(), count + 1);
    assert_all_sent(&mut b);
    b.restart();
    assert_eq!(b.log().lotw_upload_failures(), []);
}

// Factor: leftFromBefore=true
// Proves: TC-000-013-P
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn records_left_from_an_earlier_run_go_with_this_end() {
    let sim = TqslSimulator::new("");
    let uploads = TestFolder::new();
    let mut b = bench(None, &sim, &uploads);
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

    assert_eq!(given(&sim), [(false, calls([2, 1])), (true, calls([2, 1]))]);
    assert_all_sent(&mut b);
}
