//! TC-011-008 'The records uploaded to LoTW or kept not yet sent' ('CL-010-33').
//!
//! Base run: uploadEnd exitCode0, importAtEnd noImport: two records not yet sent, a station
//! location and a tqslPath set; TQSL takes the upload at the shack's end.

mod support;

use std::ffi::OsString;
use std::path::PathBuf;

use support::adif::*;
use support::*;
use wstx_ranking::shack_log::ShackLogRecord;
use wstx_shacklog::*;

const RETRY_MS: i64 = log_limits::RETRY_SECONDS * 1000;
const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const LIMIT_MS: i64 = log_limits::LOTW_UPLOAD_MAX_SECONDS * 1000;
const LOCATION: &str = "Home QTH";
const TQSL_PATH: &str = "C:\\Programs\\TrustedQSL\\tqsl.exe";

/// A started shack log that has kept these QSOs of station A, with a station location and a
/// tqslPath, TQSL ending as `end`.
fn bench_with(qsos: &[CompletedQSO], end: TqslEnd) -> Bench {
    let mut b = Bench::unstarted();
    {
        let mut s = b.settings.0.borrow_mut();
        s.lotw_station_location = Some(LOCATION.into());
        s.tqsl_path = Some(TQSL_PATH.into());
    }
    b.tqsl.state.borrow_mut().end = end;
    b.start();
    for q in qsos {
        b.complete("A", q.clone());
    }
    b.until(|log| !log.saving());
    assert_eq!(b.records().len(), qsos.len(), "kept before the test");
    b
}

fn exit(code: i32) -> TqslEnd {
    TqslEnd::Exit {
        after_ms: 2000,
        code,
    }
}

/// ShackEnds, then `run` until lotwUploadDone.
fn end_shack(b: &mut Bench) {
    b.log().shack_ends();
    b.until(|log| log.lotw_upload_done());
}

fn commands(b: &Bench) -> Vec<TqslCommand> {
    b.tqsl.state.borrow().commands.clone()
}

fn arguments(file: &str) -> Vec<OsString> {
    ["-d", "-u", "-a", "compliant", "-x", "-l", LOCATION, file]
        .iter()
        .map(OsString::from)
        .collect()
}

fn sent(r: &ShackLogRecord, day: &str) -> ShackLogRecord {
    ShackLogRecord {
        lotw_qsl_sent: "Y".into(),
        lotw_qslsdate: Some(day.into()),
        ..r.clone()
    }
}

fn day_of(ms: i64) -> String {
    adif_date_time(ms).0
}

fn failure(cause: LoTWUploadCause, not_sent: usize) -> Option<LoTWUploadFailure> {
    Some(LoTWUploadFailure { cause, not_sent })
}

/// The shack log's upload failed with `cause`: nothing marked, the file removed, the failure
/// named, and it stands at the next start.
#[track_caller]
fn failed_with(b: &mut Bench, records: &[ShackLogRecord], cause: LoTWUploadCause) {
    assert_eq!(b.records(), records, "a failed upload marks nothing");
    assert_eq!(b.log().lotw_upload_failure(), failure(cause, records.len()));
    assert!(b.upload.standing().is_empty(), "the upload file is removed");
    b.restart();
    assert_eq!(b.records(), records);
    assert_eq!(
        b.log().lotw_upload_failure(),
        failure(cause, records.len()),
        "it stands from the next start"
    );
}

// Proves: TC-011-008-P
#[test]
fn records_not_yet_sent_are_uploaded_and_marked_sent_when_tqsl_takes_them() {
    let (first, second) = (qso(1), qso(2));
    let mut b = bench_with(&[first.clone(), second.clone()], exit(0));
    let records = b.records();
    assert!(!b.log().lotw_upload_done(), "false from the shack's start");
    let at = b.clock.0.get();
    end_shack(&mut b);

    let commands = commands(&b);
    assert_eq!(commands.len(), 1);
    let written = b.upload.0.borrow().written.clone();
    assert_eq!(written.len(), 1);
    let (path, text) = &written[0];
    assert_eq!(
        commands[0].program,
        TqslProgram::Path(PathBuf::from(TQSL_PATH))
    );
    assert_eq!(commands[0].arguments, arguments(&path.to_string_lossy()));
    let later = export_text(&created(at + RUN_MS), &records);
    assert!(
        *text == export_text(&created(at), &records) || *text == later,
        "the records not yet sent as an export writes them: {text}"
    );

    let day = day_of(b.clock.0.get());
    let marked = vec![sent(&records[0], &day), sent(&records[1], &day)];
    assert_eq!(b.records(), marked);
    assert_eq!(b.log().lotw_upload_failure(), None);
    assert!(b.upload.standing().is_empty(), "the upload file is removed");
    b.restart();
    assert_eq!(b.records(), marked, "marked in a change kept");
    assert_eq!(b.log().lotw_upload_failure(), None);
}

// Factor: uploadEnd=exitCode8or9
// Proves: TC-011-008-P
#[test]
fn exit_code_8_or_9_takes_the_upload() {
    for code in [8, 9] {
        let mut b = bench_with(&[qso(1)], exit(code));
        let records = b.records();
        end_shack(&mut b);
        let day = day_of(b.clock.0.get());
        assert_eq!(b.records(), [sent(&records[0], &day)], "{code}");
        assert_eq!(b.log().lotw_upload_failure(), None, "{code}");
    }
}

// Factor: uploadEnd=otherExitCode
// Proves: TC-011-008-P
#[test]
fn other_exit_code_fails_the_upload_with_the_code() {
    let mut b = bench_with(&[qso(1), qso(2)], exit(1));
    let records = b.records();
    end_shack(&mut b);
    assert_eq!(commands(&b).len(), 1);
    failed_with(
        &mut b,
        &records,
        LoTWUploadCause::TqslFailed { exit_code: 1 },
    );
}

// Factor: uploadEnd=noTQSL
// Proves: TC-011-008-P
#[test]
fn tqsl_not_started_fails_the_upload_as_not_found() {
    let mut b = bench_with(&[qso(1)], TqslEnd::NotFound);
    let records = b.records();
    end_shack(&mut b);
    failed_with(&mut b, &records, LoTWUploadCause::TqslNotFound);
}

// Factor: uploadEnd=timeLimit
// Proves: TC-011-008-P
#[test]
fn tqsl_not_ended_within_the_limit_is_ended_and_fails_the_upload() {
    let mut b = bench_with(&[qso(1)], TqslEnd::NoEnd);
    let records = b.records();
    b.log().shack_ends();
    b.run();
    for _ in 0..RETRY_MS / RUN_MS {
        if !b.tqsl.state.borrow().started_at.is_empty() {
            break;
        }
        b.wait(RUN_MS);
    }
    let started = b.tqsl.state.borrow().started_at[0];
    b.until(|log| log.lotw_upload_done());
    let ended_at = b.passed.0.get();

    assert_eq!(
        b.tqsl.state.borrow().ended,
        1,
        "the shack log ends TQSL's process"
    );
    assert!(
        ended_at >= started + LIMIT_MS && ended_at <= started + LIMIT_MS + RETRY_MS + 2 * RUN_MS,
        "at lotwUploadMaxSeconds from its start: {} ms",
        ended_at - started
    );
    failed_with(&mut b, &records, LoTWUploadCause::TimeLimit);
}

// Factor: uploadEnd=timeLimit
// Proves: TC-011-008-E
#[test]
fn tqsl_ending_just_before_the_limit_takes_the_upload() {
    let just_before = TqslEnd::Exit {
        after_ms: LIMIT_MS - 2 * RUN_MS,
        code: 0,
    };
    let mut b = bench_with(&[qso(1)], just_before);
    end_shack(&mut b);
    assert_eq!(b.tqsl.state.borrow().ended, 0);
    assert_eq!(b.log().lotw_upload_failure(), None);
    assert_eq!(b.records()[0].lotw_qsl_sent, "Y");
}

// Factor: uploadEnd=noStationLocation
// Proves: TC-011-008-P
#[test]
fn without_a_station_location_there_is_no_upload() {
    let mut b = bench_with(&[qso(1)], exit(0));
    b.settings.0.borrow_mut().lotw_station_location = None;
    let records = b.records();
    b.log().shack_ends();
    b.run();

    assert!(
        b.log().lotw_upload_done(),
        "done when the upload would begin"
    );
    assert!(commands(&b).is_empty());
    assert!(b.upload.0.borrow().written.is_empty());
    assert_eq!(b.records(), records);
    assert_eq!(b.log().lotw_upload_failure(), None, "it stays as it is");
}

// Factor: uploadEnd=noStationLocation
// Proves: TC-011-008-E
#[test]
fn without_a_station_location_a_failure_before_stays() {
    let mut b = bench_with(&[qso(1)], exit(1));
    end_shack(&mut b);
    b.restart();
    b.settings.0.borrow_mut().lotw_station_location = None;
    end_shack(&mut b);
    assert_eq!(commands(&b).len(), 1, "no second upload");
    assert_eq!(
        b.log().lotw_upload_failure(),
        failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 1)
    );
}

// Factor: importAtEnd=carriedOut
// Proves: TC-011-008-P
#[test]
fn upload_begins_after_a_waiting_import_and_holds_what_it_added() {
    let first = qso(1);
    let mut b = bench_with(std::slice::from_ref(&first), exit(0));
    b.store.refuse_changes(true);
    let delayed = qso(2);
    b.complete("A", delayed.clone());
    b.wait(RUN_MS);
    let imported = record_of(&qso(5));
    let f = file_of_records(std::slice::from_ref(&imported));
    b.ui.take();
    b.log().log_import(LogImport { file: f });
    b.log().shack_ends();
    b.wait(RUN_MS);
    assert!(commands(&b).is_empty(), "the upload waits");
    assert!(!b.log().lotw_upload_done());

    b.store.refuse_changes(false);
    let ui = b.ui.clone();
    while ui.0.borrow().is_empty() {
        assert!(commands(&b).is_empty(), "not before the import has ended");
        b.wait(RUN_MS);
    }
    assert!(matches!(b.ui.take().as_slice(), [UiItem::Result(_)]));
    b.until(|log| log.lotw_upload_done());

    let texts = b.upload.texts();
    assert_eq!(texts.len(), 1);
    let expected = [record_of(&first), record_of(&delayed), imported];
    for r in &expected {
        assert!(texts[0].contains(&record_line(r)), "{}", record_line(r));
    }
    let day = day_of(b.clock.0.get());
    assert_eq!(
        b.records(),
        expected.iter().map(|r| sent(r, &day)).collect::<Vec<_>>()
    );
}

// Proves: TC-011-008-E
#[test]
fn upload_waits_while_a_record_is_delayed_and_holds_it() {
    let mut b = bench_with(&[], exit(0));
    b.store.refuse_changes(true);
    let q = qso(1);
    b.complete("A", q.clone());
    b.wait(RUN_MS);
    b.log().shack_ends();
    b.wait(RETRY_MS / 3);
    assert!(commands(&b).is_empty(), "not while saving");
    b.store.refuse_changes(false);
    b.until(|log| log.lotw_upload_done());
    assert_eq!(b.records()[0].lotw_qsl_sent, "Y");
    assert!(b.upload.texts()[0].contains(&record_line(&record_of(&q))));
}

// Proves: TC-011-008-N
#[test]
fn upload_file_not_written_fails_without_running_tqsl() {
    let mut b = bench_with(&[qso(1)], exit(0));
    b.upload.0.borrow_mut().write = UploadWrite::NotWritten { part: true };
    let records = b.records();
    end_shack(&mut b);
    assert!(commands(&b).is_empty(), "TQSL is not run");
    failed_with(&mut b, &records, LoTWUploadCause::FileNotWritten);
}

// Proves: TC-011-008-N
#[test]
fn without_a_record_not_yet_sent_there_is_no_upload() {
    let mut b = bench_with(&[qso(1)], exit(0));
    end_shack(&mut b);
    b.restart();
    end_shack(&mut b);
    assert_eq!(commands(&b).len(), 1, "no second upload");
    assert_eq!(b.log().lotw_upload_failure(), None);
}

// Proves: TC-011-008-E
#[test]
fn only_records_not_yet_sent_go_and_y_in_either_case_counts_as_sent() {
    let mut b = bench_with(&[qso(1)], exit(1));
    let mut lower = record_of(&qso(5));
    lower.lotw_qsl_sent = "y".into();
    let mut upper = record_of(&qso(6));
    upper.lotw_qsl_sent = "Y".into();
    let mut requested = record_of(&qso(7));
    requested.lotw_qsl_sent = "R".into();
    let answer = b.import(&file_of_records(&[lower.clone(), upper.clone(), requested]));
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(_)]),
        "{answer:?}"
    );
    let records = b.records();
    end_shack(&mut b);

    let texts = b.upload.texts();
    assert!(texts[0].contains(&record_line(&records[0])));
    assert!(
        texts[0].contains(&record_line(&records[3])),
        "R is not sent"
    );
    assert!(!texts[0].contains(&records[1].call) && !texts[0].contains(&records[2].call));
    assert_eq!(
        b.log().lotw_upload_failure(),
        failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 2),
        "notSent counts the records not yet sent"
    );
}

// Proves: TC-011-008-E
#[test]
fn without_a_tqsl_path_tqsl_is_found_by_the_search_path() {
    let mut b = bench_with(&[qso(1)], exit(0));
    b.settings.0.borrow_mut().tqsl_path = None;
    end_shack(&mut b);
    assert_eq!(commands(&b)[0].program, TqslProgram::SearchPath);
}

// Proves: TC-011-008-E
#[test]
fn upload_is_done_only_once_its_marking_is_kept() {
    let mut b = bench_with(&[qso(1)], exit(0));
    b.store.refuse_next_changes(1);
    b.log().shack_ends();
    while b.store.refusals() == 0 {
        assert!(!b.log().lotw_upload_done());
        b.wait(RUN_MS);
    }
    assert!(
        !b.log().lotw_upload_done(),
        "not while the marking is tried"
    );
    b.until(|log| log.lotw_upload_done());
    b.restart();
    assert_eq!(b.records()[0].lotw_qsl_sent, "Y");
}

// Factor: markingRefused=true
// Proves: TC-011-008-P
#[test]
fn marking_refused_beyond_the_tries_leaves_the_records_and_the_failure_kept() {
    // A failure kept from an earlier run, so that "the one before" can be seen.
    let mut b = bench_with(&[qso(1)], exit(1));
    end_shack(&mut b);
    b.restart();
    let records = b.records();
    b.tqsl.state.borrow_mut().end = exit(0);
    b.store.refuse_changes(true);
    b.store.forget_refusals();
    b.log().shack_ends();
    b.until_tries_spent(|b| b.log().lotw_upload_done());

    assert_eq!(commands(&b).len(), 2, "TQSL took the upload of this run");
    assert_eq!(
        b.log().lotw_upload_failure(),
        None,
        "absent for the rest of the run"
    );
    assert_eq!(b.records(), records, "the records stay not yet sent");
    b.store.refuse_changes(false);
    b.restart();
    assert_eq!(b.records(), records);
    assert_eq!(
        b.log().lotw_upload_failure(),
        failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 1),
        "the failure kept stays the one before"
    );
}

// Proves: TC-011-008-N
#[test]
fn run_ending_during_an_upload_marks_nothing_and_the_next_end_sends_the_records() {
    let mut b = bench_with(&[qso(1)], TqslEnd::NoEnd);
    let records = b.records();
    b.log().shack_ends();
    b.wait(1000);
    assert_eq!(commands(&b).len(), 1, "TQSL runs");
    let crashed = b.ending_during(|_| panic!("{RUN_ENDS}"));
    assert!(crashed);

    b.tqsl.state.borrow_mut().end = exit(0);
    b.start();
    assert_eq!(b.records(), records, "nothing marked");
    end_shack(&mut b);
    assert_eq!(commands(&b).len(), 2);
    assert_eq!(b.records()[0].lotw_qsl_sent, "Y");
}

// Proves: TC-011-008-E
#[test]
fn run_ending_during_the_marking_leaves_the_records_before_or_after_it() {
    for ending in [Ending::RunEnded, Ending::PowerLost] {
        let mut ended = 0;
        for k in 0.. {
            let mut b = bench_with(&[qso(1), qso(2)], exit(0));
            let before = b.records();
            b.store.end_at_change(k, ending);
            let crashed = b.ending_during(end_shack);
            if !crashed {
                break;
            }
            ended += 1;
            b.start();
            assert!(b.log().log_ready(), "{ending:?} in change {k}");
            let records = b.records();
            let all_sent = records.iter().all(|r| r.lotw_qsl_sent == "Y");
            assert!(
                records == before || (all_sent && records.len() == before.len()),
                "{ending:?} in change {k}: {records:?}"
            );
        }
        assert!(ended > 0, "the marking is a change of the store");
    }
}
