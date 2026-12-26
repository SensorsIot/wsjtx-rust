//! TC-011-008 'The records uploaded to LoTW or kept not yet sent' ('CL-010-33').
//!
//! Base run: uploadEnd exitCode0, logsNotSent oneLog: two records not yet sent in the present
//! callsign log, a station location and a tqslPath set; TQSL takes the upload at the shack's end.

mod support;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use support::adif::*;
use support::*;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const LIMIT_MS: i64 = log_limits::LOTW_UPLOAD_MAX_SECONDS * 1000;
const LOCATION: &str = "Home QTH";
const TQSL_PATH: &str = "C:\\Programs\\TrustedQSL\\tqsl.exe";
/// The members of exitCode8or9: TQSL skipped some or all QSOs.
const SKIPPED: [i32; 2] = [8, 9];

/// A started shack log that has kept these QSOs of station A, with a station location and a
/// tqslPath, TQSL ending as `end`.
fn bench_with(qsos: &[CompletedQSO], end: TqslEnd) -> Bench {
    let b = Bench::keeping(qsos);
    b.station_locations(&[(SHACK_CALL, LOCATION)]);
    b.settings.0.borrow_mut().tqsl_path = Some(TQSL_PATH.into());
    b.tqsl.state.borrow_mut().end = end;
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

/// TQSL's arguments for a file of the QSOs of this callsign (LoTWUploadLink).
fn arguments(location: &str, callsign: &str, file: &Path) -> Vec<OsString> {
    let options = ["-d", "-u", "-a", "compliant", "-x", "-l", location, "-c"];
    let options = options.iter().map(OsString::from);
    options.chain([callsign.into(), file.into()]).collect()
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

/// The one failure, of the present callsign log.
fn failure(cause: LoTWUploadCause, not_sent: usize) -> [LoTWUploadFailure; 1] {
    [LoTWUploadFailure {
        callsign: SHACK_CALL.into(),
        cause,
        not_sent,
    }]
}

/// The shack log's upload failed with `cause`: nothing marked, the file removed, the failure
/// named, and it stands at the next start.
#[track_caller]
fn failed_with(b: &mut Bench, records: &[ShackLogRecord], cause: LoTWUploadCause) {
    assert_eq!(b.records(), records, "a failed upload marks nothing");
    assert_eq!(
        b.log().lotw_upload_failures(),
        failure(cause, records.len())
    );
    assert!(b.upload.standing().is_empty(), "the upload file is removed");
    b.restart();
    assert_eq!(b.records(), records);
    assert_eq!(
        b.log().lotw_upload_failures(),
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
    assert_eq!(commands[0].arguments, arguments(LOCATION, SHACK_CALL, path));
    let later = export_text(&created(at + RUN_MS), &records);
    assert!(
        *text == export_text(&created(at), &records) || *text == later,
        "the records not yet sent as an export writes them: {text}"
    );

    let day = day_of(b.clock.0.get());
    let marked = vec![sent(&records[0], &day), sent(&records[1], &day)];
    assert_eq!(b.records(), marked);
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert!(b.upload.standing().is_empty(), "the upload file is removed");
    b.restart();
    assert_eq!(b.records(), marked, "marked in a change kept");
    assert_eq!(b.log().lotw_upload_failures(), []);
}

// Factor: uploadEnd=exitCode8or9
// Proves: TC-011-008-P
#[test]
fn exit_code_8_or_9_marks_nothing_and_fails_the_upload_as_skipped() {
    for code in SKIPPED {
        println!("exit code {code}");
        let mut b = bench_with(&[qso(1), qso(2)], exit(code));
        let records = b.records();
        end_shack(&mut b);
        assert_eq!(commands(&b).len(), 1);
        failed_with(&mut b, &records, LoTWUploadCause::TqslSkippedQSOs);
    }
}

// Factor: uploadEnd=exitCode8or9
// Proves: TC-011-008-E
#[test]
fn exit_code_8_or_9_after_an_earlier_failure_replaces_it() {
    for code in SKIPPED {
        println!("exit code {code}");
        let mut b = bench_with(&[qso(1)], exit(1));
        end_shack(&mut b);
        b.restart();
        let earlier = failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 1);
        assert_eq!(b.log().lotw_upload_failures(), earlier);

        b.complete("A", qso(2));
        let records = b.records();
        b.tqsl.state.borrow_mut().end = exit(code);
        end_shack(&mut b);
        assert_eq!(commands(&b).len(), 2);
        // Cause and count are the new ones; the cause has no place for an exit code.
        failed_with(&mut b, &records, LoTWUploadCause::TqslSkippedQSOs);
    }
}

// Factor: uploadEnd=exitCode8or9
// Proves: TC-011-008-E
#[test]
fn skipped_failure_reads_back_unchanged_after_a_later_change_of_the_log_file() {
    let mut b = bench_with(&[qso(1)], exit(9));
    end_shack(&mut b);
    b.restart();
    // The shack log writes its file again, with the failure as it read it.
    b.complete("A", qso(2));
    b.restart();
    assert_eq!(b.records().len(), 2, "the later change is kept");
    assert_eq!(
        b.log().lotw_upload_failures(),
        failure(LoTWUploadCause::TqslSkippedQSOs, 1)
    );
}

// Factor: uploadEnd=exitCode8or9
// Proves: TC-011-008-N
#[test]
fn skipped_failure_that_meets_a_write_error_leaves_the_records_and_the_failure_as_kept() {
    for code in SKIPPED {
        println!("exit code {code}");
        let mut b = bench_with(&[qso(1)], exit(1));
        end_shack(&mut b);
        b.restart();
        let records = b.records();
        let kept = failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 1);
        b.tqsl.state.borrow_mut().end = exit(code);
        let writes = b.store.writes();
        b.store.answers(StoreAnswer::Failed);
        end_shack(&mut b);

        assert_eq!(commands(&b).len(), 2, "TQSL ran again");
        assert!(b.store.writes() > writes, "the write error was met");
        assert_eq!(b.records(), records);
        assert_eq!(b.log().lotw_upload_failures(), kept);
        b.store.answers(StoreAnswer::Product);
        b.restart();
        assert_eq!(b.records(), records);
        assert_eq!(b.log().lotw_upload_failures(), kept);
    }
}

// Proves: TC-011-008-E
#[test]
fn exit_code_0_removes_a_failure_kept_from_an_earlier_run() {
    for (code, cause) in [
        (1, LoTWUploadCause::TqslFailed { exit_code: 1 }),
        (9, LoTWUploadCause::TqslSkippedQSOs),
    ] {
        println!("earlier exit code {code}");
        let mut b = bench_with(&[qso(1)], exit(code));
        let records = b.records();
        end_shack(&mut b);
        b.restart();
        assert_eq!(b.log().lotw_upload_failures(), failure(cause, 1));

        b.tqsl.state.borrow_mut().end = exit(0);
        end_shack(&mut b);
        let marked = [sent(&records[0], &day_of(b.clock.0.get()))];
        assert_eq!(b.records(), marked);
        assert_eq!(b.log().lotw_upload_failures(), []);
        b.restart();
        assert_eq!(b.records(), marked);
        assert_eq!(b.log().lotw_upload_failures(), [], "it is gone for good");
    }
}

// Factor: uploadEnd=otherExitCode
// Proves: TC-011-008-E
#[test]
fn exit_codes_beside_8_and_9_fail_the_upload_with_the_code() {
    for exit_code in [SKIPPED[0] - 1, SKIPPED[1] + 1] {
        println!("exit code {exit_code}");
        let mut b = bench_with(&[qso(1)], exit(exit_code));
        let records = b.records();
        end_shack(&mut b);
        failed_with(&mut b, &records, LoTWUploadCause::TqslFailed { exit_code });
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
    let tqsl = b.tqsl.state.clone();
    b.until(|_| tqsl.borrow().running);
    let started = tqsl.borrow().started_at[0];
    b.until(|log| log.lotw_upload_done());
    let ended_at = b.passed.0.get();

    assert_eq!(
        b.tqsl.state.borrow().ended,
        1,
        "the shack log ends TQSL's process"
    );
    assert!(
        ended_at >= started + LIMIT_MS && ended_at <= started + LIMIT_MS + 2 * RUN_MS,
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
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert_eq!(b.records()[0].lotw_qsl_sent, "Y");
}

// Factor: uploadEnd=noStationLocation
// Proves: TC-011-008-P
#[test]
fn without_a_station_location_there_is_no_upload() {
    let mut b = bench_with(&[qso(1)], exit(0));
    b.station_locations(&[]);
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
    assert_eq!(b.log().lotw_upload_failures(), [], "it stays as it is");
}

// Factor: uploadEnd=noStationLocation
// Proves: TC-011-008-E
#[test]
fn without_a_station_location_a_failure_before_stays() {
    let mut b = bench_with(&[qso(1)], exit(1));
    end_shack(&mut b);
    b.restart();
    b.station_locations(&[]);
    end_shack(&mut b);
    assert_eq!(commands(&b).len(), 1, "no second upload");
    assert_eq!(
        b.log().lotw_upload_failures(),
        failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 1)
    );
}

// Proves: TC-011-008-E
#[test]
fn upload_begins_after_everything_handed_over_before_shack_ends_and_holds_it() {
    let (first, completed) = (qso(1), qso(2));
    let mut b = bench_with(std::slice::from_ref(&first), exit(0));
    b.store.answers(StoreAnswer::Locked);
    b.complete("A", completed.clone());
    let imported = record_of(&qso(5));
    let answer = b.import(&file_of_records(std::slice::from_ref(&imported)));
    assert!(answer.is_empty(), "it waits for the file: {answer:?}");
    b.log().shack_ends();
    b.wait(FILE_WAIT_MS - 1);
    assert!(commands(&b).is_empty(), "the upload waits");
    assert!(!b.log().lotw_upload_done());

    b.store.answers(StoreAnswer::Product);
    b.until(|log| log.lotw_upload_done());
    assert!(matches!(b.ui.take().as_slice(), [UiItem::Result(_)]));
    let texts = b.upload.texts();
    assert_eq!(texts.len(), 1);
    let expected = [record_of(&first), record_of(&completed), imported];
    for r in &expected {
        assert!(texts[0].contains(&record_line(r)), "{}", record_line(r));
    }
    let day = day_of(b.clock.0.get());
    assert_eq!(
        b.records(),
        expected.iter().map(|r| sent(r, &day)).collect::<Vec<_>>()
    );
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
    assert_eq!(b.log().lotw_upload_failures(), []);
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
        b.log().lotw_upload_failures(),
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
    let writes = b.store.writes();
    b.store.answers(StoreAnswer::Locked);
    b.log().shack_ends();
    let store = b.store.clone();
    b.until(|_| store.writes() > writes);
    assert!(!b.log().lotw_upload_done(), "not while the marking waits");
    b.store.answers(StoreAnswer::Product);
    b.until(|log| log.lotw_upload_done());
    b.restart();
    assert_eq!(b.records()[0].lotw_qsl_sent, "Y");
}

// Proves: TC-011-008-N
#[test]
fn marking_that_meets_a_write_error_leaves_the_records_and_the_failure_as_kept() {
    // A failure kept from an earlier run, so that "as it is kept" can be seen.
    let mut b = bench_with(&[qso(1)], exit(1));
    end_shack(&mut b);
    b.restart();
    let records = b.records();
    let kept = failure(LoTWUploadCause::TqslFailed { exit_code: 1 }, 1);
    b.tqsl.state.borrow_mut().end = exit(0);
    b.store.answers(StoreAnswer::Failed);
    end_shack(&mut b);

    assert_eq!(commands(&b).len(), 2, "TQSL took the upload of this run");
    assert_eq!(b.records(), records, "the records stay not yet sent");
    assert_eq!(b.log().lotw_upload_failures(), kept);
    b.store.answers(StoreAnswer::Product);
    b.restart();
    assert_eq!(b.records(), records);
    assert_eq!(b.log().lotw_upload_failures(), kept);
}

// Factor: uploadEnd=otherExitCode
// Proves: TC-011-008-N
#[test]
fn upload_failure_that_meets_a_write_error_is_not_set() {
    let mut b = bench_with(&[qso(1)], exit(1));
    b.store.answers(StoreAnswer::Failed);
    end_shack(&mut b);
    assert_eq!(commands(&b).len(), 1, "TQSL ran");
    assert_eq!(b.log().lotw_upload_failures(), [], "it stays as it is kept");
}

/// The callsign of the other callsign log, whose upload comes before that of SHACK_CALL in the
/// order of the callsigns as text.
const OTHER: &str = "DL1XYZ";
const OTHER_LOCATION: &str = "Portable";

/// The records of the other callsign log.
fn others() -> [ShackLogRecord; 2] {
    [8, 9].map(|n| record_of(&qso_as(OTHER, n)))
}

/// A started shack log with one QSO not yet sent in the present callsign log and two in that of
/// OTHER, each with a station location, TQSL ending every run as `end`.
fn two_logs(end: TqslEnd) -> Bench {
    let mut b = Bench::unstarted();
    b.put_log(OTHER, &others());
    b.start();
    b.complete("A", qso(1));
    b.station_locations(&[(SHACK_CALL, LOCATION), (OTHER, OTHER_LOCATION)]);
    b.settings.0.borrow_mut().tqsl_path = Some(TQSL_PATH.into());
    b.tqsl.state.borrow_mut().end = end;
    b
}

/// The callsign each run of TQSL was given, in their order.
fn uploaded(b: &Bench) -> Vec<String> {
    let commands = commands(b);
    let callsign = |c: &TqslCommand| c.arguments[8].to_string_lossy().into_owned();
    commands.iter().map(callsign).collect()
}

/// Whether every record of the log of this callsign is marked sent, or none, after a start with
/// it.
#[track_caller]
fn sent_as(b: &mut Bench, callsign: &str) -> bool {
    b.restart_as(callsign);
    let marks: Vec<String> = b.records().into_iter().map(|r| r.lotw_qsl_sent).collect();
    assert!(!marks.is_empty(), "the log has records");
    let all = marks.iter().all(|m| m == "Y");
    assert!(all || marks.iter().all(|m| m == "N"), "{marks:?}");
    all
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-P
#[test]
fn each_log_is_an_upload_of_its_own_one_after_the_other() {
    let mut b = two_logs(exit(0));
    let own = b.records();
    b.log().shack_ends();
    let tqsl = b.tqsl.state.clone();
    b.until(|_| tqsl.borrow().commands.len() == 2);
    let upload = b.upload.standing();
    assert_eq!(upload.len(), 1, "the first file is removed at its end");
    assert!(!b.log().lotw_upload_done(), "not after the first");
    b.until(|log| log.lotw_upload_done());

    let written = b.upload.0.borrow().written.clone();
    let expected = [
        (OTHER, OTHER_LOCATION, others().to_vec()),
        (SHACK_CALL, LOCATION, own),
    ];
    assert_eq!((commands(&b).len(), written.len()), (2, 2));
    for (((callsign, location, records), command), (path, text)) in
        expected.iter().zip(commands(&b)).zip(&written)
    {
        assert_eq!(command.arguments, arguments(location, callsign, path));
        let (_, kept) = text.split_once("<eoh>\n").expect("a header");
        let lines: String = records.iter().map(record_line).collect();
        assert_eq!(kept, lines, "the records of {callsign} alone");
    }
    assert!(b.upload.standing().is_empty(), "each file is removed");
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert_eq!(b.log().logs_without_station_location(), []);
    assert!(sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}

// Factor: logsNotSent=twoOneWithoutStationLocation
// Proves: TC-011-008-P
#[test]
fn log_without_a_station_location_is_named_before_and_after_and_not_uploaded() {
    let mut b = two_logs(exit(0));
    b.station_locations(&[(SHACK_CALL, LOCATION)]);
    let without = [LogWithoutStationLocation {
        callsign: OTHER.into(),
        not_sent: 2,
    }];
    assert_eq!(b.log().logs_without_station_location(), without);
    end_shack(&mut b);

    assert_eq!(uploaded(&b), [SHACK_CALL]);
    assert_eq!(b.log().logs_without_station_location(), without);
    assert_eq!(b.log().lotw_upload_failures(), []);
    assert!(!sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}

// Factor: logsNotSent=twoFirstFails, uploadEnd=otherExitCode
// Proves: TC-011-008-P
#[test]
fn upload_after_a_failed_one_is_taken_and_marked_all_the_same() {
    let mut b = two_logs(exit(0));
    b.tqsl.state.borrow_mut().next_ends.push_back(exit(1));
    end_shack(&mut b);

    assert_eq!(uploaded(&b), [OTHER, SHACK_CALL]);
    let failure = [LoTWUploadFailure {
        callsign: OTHER.into(),
        cause: LoTWUploadCause::TqslFailed { exit_code: 1 },
        not_sent: 2,
    }];
    assert_eq!(b.log().lotw_upload_failures(), failure);
    assert!(!sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
    let stands = b.log().lotw_upload_failures();
    assert_eq!(stands, failure, "it stands at the next start");
}

/// The present callsign stands between two others, and the settings hold them in another order.
// Factor: uploadEnd=otherExitCode, logsNotSent=twoLogs, each upload fails
// Proves: TC-011-008-E
#[test]
fn logs_without_a_location_and_failures_stand_in_the_order_of_the_callsigns() {
    let last = "W1AW";
    let ordered = [OTHER, SHACK_CALL, last];
    let mut b = Bench::unstarted();
    b.put_log(last, &[record_of(&qso_as(last, 7))]);
    b.put_log(OTHER, &others());
    b.start();
    b.complete("A", qso(1));
    let without = b.log().logs_without_station_location();
    let without: Vec<_> = without.iter().map(|l| l.callsign.clone()).collect();
    assert_eq!(without, ordered);

    b.station_locations(&[(last, LOCATION), (SHACK_CALL, LOCATION), (OTHER, LOCATION)]);
    b.tqsl.state.borrow_mut().end = exit(1);
    end_shack(&mut b);
    assert_eq!(uploaded(&b), ordered);
    let failures = b.log().lotw_upload_failures();
    let failed: Vec<_> = failures.iter().map(|f| f.callsign.clone()).collect();
    assert_eq!(failed, ordered);
}

// Factor: logsNotSent=twoFirstFails, uploadEnd=timeLimit
// Proves: TC-011-008-E
#[test]
fn each_run_of_tqsl_has_the_whole_limit() {
    let mut b = two_logs(TqslEnd::Exit {
        after_ms: LIMIT_MS - 2 * RUN_MS,
        code: 0,
    });
    let first = TqslEnd::NoEnd;
    b.tqsl.state.borrow_mut().next_ends.push_back(first);
    end_shack(&mut b);

    assert_eq!(b.tqsl.state.borrow().ended, 1, "the first alone");
    let failures = b.log().lotw_upload_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].cause, LoTWUploadCause::TimeLimit);
    assert!(!sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-N
#[test]
fn marking_of_one_log_that_meets_a_write_error_holds_back_no_other() {
    let mut b = two_logs(exit(0));
    let other = of_callsign(OTHER);
    b.store.answers_at(&other, StoreAnswer::NotWritten);
    end_shack(&mut b);

    assert_eq!(uploaded(&b), [OTHER, SHACK_CALL]);
    assert_eq!(b.log().lotw_upload_failures(), [], "it stays as kept");
    b.store.answers_at(&other, StoreAnswer::Product);
    assert!(!sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-E
#[test]
fn imported_qso_not_yet_sent_goes_with_the_log_it_was_added_to() {
    let mut b = bench_with(&[qso(1)], exit(0));
    b.readers.0.borrow_mut().clear();
    let imported = record_of(&qso_as(OTHER, 9));
    b.import(&file_of_records(std::slice::from_ref(&imported)));
    assert!(b.told(ShackLogValue::LogsWithoutStationLocation));
    let without = LogWithoutStationLocation {
        callsign: OTHER.into(),
        not_sent: 1,
    };
    assert_eq!(b.log().logs_without_station_location(), [without]);

    b.station_locations(&[(OTHER, OTHER_LOCATION), (SHACK_CALL, LOCATION)]);
    end_shack(&mut b);
    assert_eq!(uploaded(&b), [OTHER, SHACK_CALL]);
    assert!(b.upload.texts()[0].contains(&record_line(&imported)));
    assert!(sent_as(&mut b, OTHER));
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-N
#[test]
fn damaged_log_is_neither_uploaded_nor_named_as_without_a_station_location() {
    let mut b = two_logs(exit(0));
    b.stop();
    std::fs::write(b.file_of(OTHER), "no log file").expect("a file of the test");
    b.start();
    b.station_locations(&[(SHACK_CALL, LOCATION)]);
    assert_eq!(b.log().logs_without_station_location(), []);
    b.station_locations(&[(SHACK_CALL, LOCATION), (OTHER, OTHER_LOCATION)]);
    end_shack(&mut b);

    assert_eq!(uploaded(&b), [SHACK_CALL]);
    let left = std::fs::read(b.file_of(OTHER)).expect("it stays");
    assert_eq!(left, b"no log file");
}

// Factor: logsNotSent=twoLogs
// Proves: TC-011-008-E
#[test]
fn logs_are_uploaded_in_a_run_without_a_present_one() {
    let mut b = two_logs(exit(0));
    b.restart_as("");
    end_shack(&mut b);
    assert_eq!(uploaded(&b), [OTHER, SHACK_CALL]);
    assert!(sent_as(&mut b, OTHER) && sent_as(&mut b, SHACK_CALL));
}
