//! TC-000-013 'The logged QSOs uploaded to LoTW at the shack's end' (FR-037): the real ShackLog
//! with the real ShackSettings and the real ShackTime (support/real.rs), the PC's processes and
//! the TQSL simulator. Suite shacklog-simulator.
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

/// The shack log on the real neighbours and the simulator, not started, with these callsigns and
/// their station locations in the settings, the first one the shack's. Its shack time is a day
/// after the QSOs of the tests.
fn bench(locations: &[(&str, &str)], sim: &TqslSimulator, uploads: &TestFolder) -> Bench {
    let of = |(callsign, name): &(&str, &str)| LoTWStationLocation {
        callsign: callsign.to_string(),
        name: name.to_string(),
    };
    let mut b = Bench::with_real_neighbours(vec![
        SettingChange::Callsign(locations[0].0.into()),
        SettingChange::TqslPath(Some(sim.program().to_string_lossy().into_owned())),
        SettingChange::LotwStationLocations(locations.iter().map(of).collect()),
    ]);
    b.clock.0.set(T0 + DAY_MS);
    b.pc.tqsl_upload_folder = Some(uploads.path().to_path_buf());
    b
}

/// The same with a station location for the shack's callsign alone, started, and with these QSOs
/// logged.
fn logging(qsos: &[CompletedQSO], sim: &TqslSimulator, uploads: &TestFolder) -> Bench {
    let mut b = bench(&[(SHACK_CALL, &station_location())], sim, uploads);
    b.start();
    for q in qsos {
        b.complete("A", q.clone());
    }
    assert_eq!(b.records().len(), qsos.len(), "each QSO is logged");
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

/// The record once LoTW has taken it, on the UTC day of the shack time.
fn sent(b: &Bench, record: ShackLogRecord) -> ShackLogRecord {
    ShackLogRecord {
        lotw_qsl_sent: "Y".into(),
        lotw_qslsdate: Some(adif_date_time(b.clock.0.get()).0),
        ..record
    }
}

fn failure(cause: LoTWUploadCause, not_sent: usize) -> [LoTWUploadFailure; 1] {
    [LoTWUploadFailure {
        callsign: SHACK_CALL.into(),
        cause,
        not_sent,
    }]
}

/// The QSOs each run of TQSL was given, with whether it uploads.
fn given(sim: &TqslSimulator) -> Vec<(bool, Vec<Fields>)> {
    let runs = sim.runs();
    runs.iter().map(|r| (r.uploads(), r.qsos())).collect()
}

/// What TQSL gets of these records.
fn of_records(records: &[&ShackLogRecord]) -> Vec<Fields> {
    records.iter().map(|r| fields_for_tqsl(r)).collect()
}

/// LoTW gets every QSO signed for the callsign it was worked under, since it confirms no QSO signed
/// for another one.
// Proves: TC-000-013
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn the_qsos_of_two_callsigns_go_each_signed_for_its_callsign_and_are_marked_sent() {
    // The present callsign is the second of the two as text; one QSO has every field a record can
    // have.
    const OTHER: &str = "DL1XYZ";
    let sim = TqslSimulator::new("");
    let uploads = TestFolder::new();
    let [own, of_other] = ["own", "other"].map(|which| format!("{}-{which}", station_location()));
    let locations = [(SHACK_CALL, own.as_str()), (OTHER, &of_other)];
    let mut b = bench(&locations, &sim, &uploads);
    let mut whole = record_of(&qso_as(OTHER, 1));
    for (name, value) in OTHER_FIELDS {
        set_field(&mut whole, name, value);
    }
    whole.station_callsign = Some(OTHER.into());
    whole.lotw_qsl_sent = "N".into();
    whole.lotw_qslsdate = None;
    whole.lotw_qsl_rcvd = None;
    let others = [whole, record_of(&qso_as(OTHER, 2))];
    b.put_log(OTHER, &others);
    b.start();
    let ft4 = CompletedQSO {
        mode: "MFSK".into(),
        submode: Some("FT4".into()),
        ..qso(4)
    };
    for q in [qso(3), ft4.clone()] {
        b.complete("A", q);
    }
    let owns = [record_of(&qso(3)), record_of(&ft4)];
    assert_eq!(b.records(), owns);
    end_shack(&mut b);

    let runs = sim.runs();
    assert_eq!(runs.len(), 4, "two uploads of two runs each: {runs:?}");
    let logs = [(OTHER, &of_other, &others), (SHACK_CALL, &own, &owns)];
    for (runs, (callsign, location, [first, second])) in runs.chunks(2).zip(logs) {
        let uploading = [runs[0].uploads(), runs[1].uploads()];
        assert_eq!(uploading, [false, true], "signed, then uploaded: {runs:?}");
        for run in runs {
            assert_eq!(run.argument_of("-c"), Some(callsign));
            assert_eq!(run.argument_of("-l"), Some(location.as_str()));
            assert_eq!(run.qsos(), of_records(&[second, first]), "the latest first");
        }
    }
    assert_eq!(b.log().lotw_upload_failures(), []);
    for (callsign, _, records) in logs {
        let settings = b.real_settings();
        settings.save(vec![SettingChange::Callsign(callsign.into())]);
        b.restart();
        let expected = records.clone().map(|r| sent(&b, r));
        assert_eq!(b.records(), expected, "the log of {callsign}");
    }
}

/// QSOs that did not reach LoTW go again when the operator next closes the program, and he sees until
/// then that the upload failed, so that no confirmation is lost unnoticed.
// Proves: TC-000-013
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn failed_upload_marks_no_qso_sent_and_the_next_end_sends_them() {
    let sim = TqslSimulator::new("upload: 1");
    let uploads = TestFolder::new();
    let mut b = logging(&[qso(1), qso(2)], &sim, &uploads);
    let [first, second] = [1, 2].map(|n| record_of(&qso(n)));
    end_shack(&mut b);
    let both = of_records(&[&second, &first]);
    let end = [(false, both.clone()), (true, both)];
    assert_eq!(given(&sim), end, "signed, then not taken");
    let failed = failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 2);
    b.restart();
    assert_eq!(b.records(), [first.clone(), second.clone()]);
    assert_eq!(b.log().lotw_upload_failures(), failed);

    // TQSL has signed the QSOs before, and leaves such ones out where it is not asked for all.
    let before = [&first, &second].map(|r| format!("signed before: {}", r.call));
    sim.control(&before.join("\n"));
    end_shack(&mut b);
    assert_eq!(given(&sim), [end.clone(), end].concat());
    for run in ["this run", "the next"] {
        let expected = [&first, &second].map(|r| sent(&b, r.clone()));
        assert_eq!(b.records(), expected, "{run}");
        assert_eq!(b.log().lotw_upload_failures(), [], "{run}");
        b.restart();
    }
}

/// One QSO that TQSL cannot sign keeps no other from LoTW, and the operator is told which one it is
/// until it is sent.
// Proves: TC-000-013
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn qso_tqsl_cannot_sign_is_named_from_the_next_start_until_it_is_sent() {
    let sim = TqslSimulator::new(&format!("leave out: {}", qso(2).call));
    let uploads = TestFolder::new();
    let mut b = logging(&[qso(1), qso(2), qso(3)], &sim, &uploads);
    let [first, left, third] = [1, 2, 3].map(|n| record_of(&qso(n)));
    end_shack(&mut b);
    let runs = [
        (false, of_records(&[&third, &left, &first])),
        (true, of_records(&[&third, &first])),
    ];
    assert_eq!(given(&sim), runs);

    b.restart();
    let [first, third] = [first, third].map(|r| sent(&b, r));
    assert_eq!(b.records(), [first.clone(), left.clone(), third.clone()]);
    assert_eq!(b.log().lotw_upload_failures(), []);
    let count = LoTWNotSigned {
        callsign: SHACK_CALL.into(),
        count: 1,
    };
    assert_eq!(b.log().lotw_not_signed(), [count]);
    let named = LoTWNotSignedQSO {
        callsign: SHACK_CALL.into(),
        call: left.call.clone(),
        qso_date: left.qso_date.clone(),
        time_on: left.time_on.clone(),
        band: left.band.clone(),
        mode: left.mode.clone(),
    };
    assert_eq!(b.log().lotw_not_signed_qsos(), [named]);

    sim.control("");
    end_shack(&mut b);
    let alone = of_records(&[&left]);
    assert_eq!(given(&sim)[2..], [(false, alone.clone()), (true, alone)]);
    b.restart();
    assert_eq!(b.records(), [first, sent(&b, left), third]);
    assert_eq!(b.log().lotw_not_signed(), []);
    assert_eq!(b.log().lotw_not_signed_qsos(), []);
}

/// A log too large for one upload still reaches LoTW whole, a part each time the operator closes the
/// program, and his newest QSOs do not wait behind the old ones.
// Proves: TC-000-013
#[test]
#[ignore = "the TQSL simulator: suite shacklog-simulator"]
fn log_too_large_for_one_end_is_sent_over_several_the_newest_qso_first() {
    // At each of the first two ends TQSL takes one part, and its run that signs the next one does
    // not end; the third end sends the rest.
    let sim = TqslSimulator::new("sign: 0\nsign: no end\nsign: 0\nsign: no end\nsign: 0");
    let uploads = TestFolder::new();
    let mut b = bench(&[(SHACK_CALL, &station_location())], &sim, &uploads);
    let count = 2 * FIRST_PART + 50;
    let mut expected: Vec<_> = (0..count as u32).map(|n| record_of(&qso(n))).collect();
    b.put_log(SHACK_CALL, &expected);
    b.start();
    // The places of the QSOs not yet sent, the latest first.
    let mut waiting: Vec<usize> = (0..count).rev().collect();
    for end in [1, 2] {
        b.log().shack_ends();
        run_until(&mut b, "the second part begins", |_| {
            sim.runs().len() == 3 * end
        });
        b.wait(LIMIT_MS);
        run_until(&mut b, "the upload ends", |b| b.log().lotw_upload_done());
        let part: Vec<usize> = waiting.drain(..FIRST_PART).collect();
        let taken: Vec<_> = part.iter().map(|n| &expected[*n]).collect();
        let uploaded = &given(&sim)[3 * end - 2];
        assert_eq!(*uploaded, (true, of_records(&taken)), "end {end}");
        for n in part {
            expected[n] = sent(&b, expected[n].clone());
        }

        b.restart();
        assert_eq!(b.records(), expected, "end {end}");
        let stopped = failure(LoTWUploadCause::TimeLimit, waiting.len());
        assert_eq!(b.log().lotw_upload_failures(), stopped, "end {end}");
        if end == 1 {
            let new = qso(count as u32);
            b.complete("A", new.clone());
            expected.push(record_of(&new));
            waiting.insert(0, count);
        }
    }
    end_shack(&mut b);
    for n in waiting {
        expected[n] = sent(&b, expected[n].clone());
    }
    for run in ["this run", "the next"] {
        assert_eq!(b.records(), expected, "{run}");
        assert_eq!(b.log().lotw_upload_failures(), [], "{run}");
        b.restart();
    }
}
