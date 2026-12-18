//! TC-011-005 'The shack log kept whole, read and exported' ('CL-010-23').
//!
//! Base run: logUse readByRanking, keptAtStart present, interruption noInterruption,
//! storeRefuses never, gridKnown true: two records kept in one run are, after a restart, read
//! whole and in their order, and the shack log is ready.

mod support;

use std::fs;

use support::adif::*;
use support::folder::{files_in, TestFolder};
use support::*;
use wstx_ranking::shack_log::ShackLogRecord;
use wstx_settings::RunDirectory;
use wstx_shacklog::*;

const RETRY_MS: i64 = log_limits::RETRY_SECONDS * 1000;
const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;

fn told(b: &Bench, value: ShackLogValue) -> bool {
    b.readers.0.borrow().contains(&value)
}

/// A bench whose shack log has kept these QSOs of station A and has then been dropped.
fn kept_and_stopped(qsos: &[CompletedQSO]) -> Bench {
    let mut b = Bench::started();
    for q in qsos {
        b.complete("A", q.clone());
    }
    b.until(|log| !log.saving());
    assert_eq!(b.records().len(), qsos.len(), "kept before the test");
    b.stop();
    b
}

/// How a start ends: Some(records) when ready, None when the file is not usable.
fn start_outcome(b: &mut Bench) -> Option<Vec<ShackLogRecord>> {
    b.start();
    let log = b.log();
    assert!(
        log.log_ready() != !log.file_usable(),
        "the read ends with logReady or with fileUsable false, not both"
    );
    let outcome = log.log_ready().then(|| log.records().to_vec());
    b.stop();
    outcome
}

fn missing_directory(b: &Bench) -> String {
    let missing = b.folder.join("gone").to_string_lossy().into_owned();
    b.settings.0.borrow_mut().run_directory = RunDirectory {
        path: Some(missing.clone()),
        missing: true,
    };
    missing
}

fn log_failed(request: LogFileRequest) -> UiItem {
    UiItem::Failed(LogFailed { request })
}

// Proves: TC-011-005-P
#[test]
fn records_kept_in_one_run_are_read_whole_and_in_order_in_the_next() {
    let (first, second) = (qso(1), qso(2));
    let mut b = kept_and_stopped(&[first.clone(), second.clone()]);
    b.readers.0.borrow_mut().clear();
    b.start();

    assert!(b.log().log_ready());
    assert!(b.log().file_usable());
    assert!(told(&b, ShackLogValue::LogReady));
    assert_eq!(b.records(), [record_of(&first), record_of(&second)]);
}

// Factor: logUse=exported
// Proves: TC-011-005-P
#[test]
fn export_gives_the_records_as_the_text_of_an_adif_file() {
    let (first, second) = (qso(1), qso(2));
    let mut b = kept_and_stopped(&[first.clone(), second.clone()]);
    b.start();
    let at = b.clock.0.get();

    let text = b.export_text();
    assert_eq!(
        text,
        export_text(&created(at), &[record_of(&first), record_of(&second)])
    );
}

// Factor: logUse=recordAdded
// Proves: TC-011-005-P
#[test]
fn record_added_stands_at_the_end_and_the_kept_ones_keep_their_place() {
    let (first, second, third) = (qso(1), qso(2), qso(3));
    let mut b = kept_and_stopped(&[first.clone(), second.clone()]);
    b.start();
    b.complete("B", third.clone());
    b.until(|log| !log.saving());
    b.restart();

    assert_eq!(
        b.records(),
        [record_of(&first), record_of(&second), record_of(&third)]
    );
}

// Factor: logUse=logImport
// Proves: TC-011-005-P
#[test]
fn log_import_adds_its_records_and_confirmations_and_both_are_kept() {
    let kept = qso(1);
    let mut b = kept_and_stopped(std::slice::from_ref(&kept));
    b.start();
    let mut confirmed = record_of(&kept);
    confirmed.lotw_qsl_rcvd = Some("Y".into());
    confirmed.lotw_qslrdate = Some("20261215".into());
    let new = record_of(&qso(7));
    let answer = b.import(&file_of_records(&[confirmed.clone(), new.clone()]));
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(_)]),
        "{answer:?}"
    );
    b.restart();

    assert_eq!(b.records(), [confirmed, new]);
}

// Factor: logUse=selectionChanged
// Proves: TC-011-005-P
#[test]
fn selection_changed_is_kept_with_the_records() {
    let mut b = holding_no_record();
    no_selection_at_the_next_start(&b);
    b.restart();
    assert_eq!(
        cabrillo(&mut b, TEST_CONTEST),
        Ok(cabrillo_text(&full_header(), &[])),
        "the selection is kept"
    );
}

// Factor: keptAtStart=neverKept
// Proves: TC-011-005-P
#[test]
fn shack_log_never_kept_in_its_directory_is_ready_and_empty() {
    let mut b = Bench::unstarted();
    b.readers.0.borrow_mut().clear();
    b.start();
    assert!(b.log().log_ready());
    assert!(b.log().file_usable());
    assert!(b.records().is_empty());
}

// Factor: keptAtStart=keptThenMissing
// Proves: TC-011-005-P
#[test]
fn shack_log_kept_and_not_found_cannot_be_used_and_what_stands_is_left() {
    let mut b = kept_and_stopped(&[qso(1), qso(2)]);
    let kept = b.folder.files();
    let as_kept = vec![record_of(&qso(1)), record_of(&qso(2))];
    assert!(
        !kept.is_empty(),
        "the shack log keeps its records in its directory"
    );
    assert!(
        kept.len() <= 10,
        "inconclusive: {} files to take away",
        kept.len()
    );

    let mut unusable = 0;
    // Each non-empty proper part of what is kept goes missing; what tells kept and never kept
    // apart stays in at least one of them.
    for mask in 1..(1u32 << kept.len()) - 1 {
        for (i, (name, content)) in kept.iter().enumerate() {
            let path = b.folder.join(name);
            if mask & (1 << i) != 0 {
                let _ = fs::remove_file(&path);
            } else {
                fs::write(&path, content).expect("a file of the test");
            }
        }
        let before = b.folder.files();
        match start_outcome(&mut b) {
            None => {
                unusable += 1;
                assert_eq!(b.folder.files(), before, "what is kept is left as it is");
            }
            Some(records) => assert_eq!(records, as_kept, "taking away {mask:b}"),
        }
    }
    assert!(
        kept.len() == 1 || unusable > 0,
        "a shack log kept and not found cannot be used"
    );
    if kept.len() == 1 {
        // The only file goes: the directory holds nothing of the shack log, as never kept.
        fs::remove_file(b.folder.join(&kept[0].0)).expect("a file of the test");
        assert_eq!(start_outcome(&mut b), Some(Vec::new()));
    }
}

// Factor: keptAtStart=notAsKept
// Proves: TC-011-005-P
#[test]
fn shack_log_not_as_kept_cannot_be_used_and_what_stands_is_left() {
    let mut b = kept_and_stopped(&[qso(1), qso(2)]);
    let kept = b.folder.files();
    let as_kept = vec![record_of(&qso(1)), record_of(&qso(2))];
    assert!(
        !kept.is_empty(),
        "the shack log keeps its records in its directory"
    );

    let mut unusable = 0;
    // Each file's content twice: the file of the records then holds every
    // 'app_wstxrust_contact_id' twice.
    for (name, content) in &kept {
        for (other, other_content) in &kept {
            fs::write(b.folder.join(other), other_content).expect("a file of the test");
        }
        fs::write(b.folder.join(name), [content.as_slice(), content].concat())
            .expect("a file of the test");
        let before = b.folder.files();
        match start_outcome(&mut b) {
            None => {
                unusable += 1;
                assert_eq!(b.folder.files(), before, "what is kept is left as it is");
            }
            Some(records) => assert_eq!(records, as_kept, "{name} twice"),
        }
    }
    assert!(
        unusable > 0,
        "an 'app_wstxrust_contact_id' twice is not as it is kept"
    );
}

/// A run whose read at the start made fileUsable false, with a LoTW station location, so that
/// only that run keeps an upload from beginning at the shack's end ('CL-010-33').
fn not_usable_run() -> Bench {
    let b = Bench::started_not_as_kept(&[qso(1)]);
    b.settings.0.borrow_mut().lotw_station_location = Some("WSTX-TEST-STATION".into());
    b
}

/// The shack ends: nothing is uploaded, and the store has not been called since the read.
#[track_caller]
fn ends_touching_no_store(b: &mut Bench) {
    b.log().shack_ends();
    b.until(|log| log.lotw_upload_done());
    assert!(
        b.tqsl.state.borrow().commands.is_empty(),
        "TQSL is not started"
    );
    assert!(b.upload.texts().is_empty(), "no upload file is written");
    assert_eq!(
        b.store.calls(),
        [],
        "it reads, writes, creates, renames and removes nothing after the read"
    );
}

// Factor: keptAtStart=notAsKept, logUse=exported
// Proves: TC-011-005-E
#[test]
fn export_in_a_run_whose_file_is_not_usable_fails_at_once() {
    let mut b = not_usable_run();
    b.ui.take();
    b.log().export_log(ExportLog);
    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::ExportLog(ExportLog))],
        "in the call"
    );
    ends_touching_no_store(&mut b);
}

// Factor: keptAtStart=notAsKept, logUse=logImport
// Proves: TC-011-005-E
#[test]
fn log_import_in_a_run_whose_file_is_not_usable_fails_after_its_checks() {
    let mut b = not_usable_run();
    let faulty = b"<call:6>DL1ABC <qso_date:8>20261214 <eor>".to_vec();
    assert!(
        matches!(
            b.import(&faulty).as_slice(),
            [UiItem::Refused(ImportRefused {
                reason: ImportRefusalReason::FileFault(_),
                ..
            })]
        ),
        "a faulty file is refused for its fault"
    );
    let good = file_of_records(&[record_of(&qso(5))]);
    b.shack.0.borrow_mut().auto_on = vec![true];
    assert_eq!(
        b.import(&good),
        [UiItem::Refused(ImportRefused {
            log_import: LogImport { file: good.clone() },
            reason: ImportRefusalReason::AutoOn,
        })]
    );
    b.shack.0.borrow_mut().auto_on = vec![false];
    assert_eq!(
        b.import(&good),
        [log_failed(LogFileRequest::LogImport(LogImport {
            file: good
        }))]
    );
    ends_touching_no_store(&mut b);
}

// Factor: keptAtStart=notAsKept, logUse=recordAdded
// Proves: TC-011-005-E
#[test]
fn record_taken_in_a_run_whose_file_is_not_usable_keeps_nothing_and_leaves_what_is_kept() {
    let mut b = not_usable_run();
    let what_is_kept = b.folder.files();
    b.complete("A", qso(2));
    b.wait(RETRY_MS + 2 * RUN_MS);
    assert!(
        !b.records().contains(&record_of(&qso(2))),
        "a record given up is not in the shack log"
    );
    ends_touching_no_store(&mut b);
    assert_eq!(
        b.folder.files(),
        what_is_kept,
        "what is kept is left as it is"
    );
}

// Factor: keptAtStart=directoryMissing
// Proves: TC-011-005-P
#[test]
fn run_whose_directory_is_missing_counts_as_never_kept_and_touches_no_store() {
    let mut b = kept_and_stopped(&[qso(1)]);
    let missing = missing_directory(&b);
    b.store.forget_calls();
    b.start_only();
    assert!(b.log().log_ready(), "ready when new returns");
    assert!(b.log().file_usable());
    assert!(b.records().is_empty(), "counts as never kept");

    b.ui.take();
    b.log().export_log(ExportLog);
    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::ExportLog(ExportLog))],
        "fails at once"
    );
    let good = file_of_records(&[record_of(&qso(5))]);
    b.log().log_import(LogImport { file: good.clone() });
    b.until_answer();
    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::LogImport(LogImport {
            file: good
        }))]
    );

    // The directory is there again: the run still keeps nothing there.
    fs::create_dir_all(&missing).expect("a folder of the test");
    b.complete("A", qso(2));
    b.wait(RUN_MS);
    b.log().export_log(ExportLog);
    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::ExportLog(ExportLog))]
    );
    assert_eq!(
        b.store.calls(),
        [],
        "reads, writes, creates, renames and removes nothing"
    );
    assert!(files_in(std::path::Path::new(&missing)).is_empty());
}

// Factor: keptAtStart=directoryMissing
// Proves: TC-011-005-E
#[test]
fn log_import_in_a_run_without_directory_is_judged_before_it_reaches_its_store() {
    let mut b = Bench::unstarted();
    missing_directory(&b);
    b.start_only();

    let faulty = b"<call:6>DL1ABC <qso_date:8>20261214 <eor>".to_vec();
    let answer = b.import(&faulty);
    assert!(
        matches!(
            answer.as_slice(),
            [UiItem::Refused(ImportRefused {
                reason: ImportRefusalReason::FileFault(_),
                ..
            })]
        ),
        "a faulty file is refused for its fault: {answer:?}"
    );

    b.shack.0.borrow_mut().auto_on = vec![true];
    let good = file_of_records(&[record_of(&qso(5))]);
    let answer = b.import(&good);
    assert_eq!(
        answer,
        [UiItem::Refused(ImportRefused {
            log_import: LogImport { file: good },
            reason: ImportRefusalReason::AutoOn,
        })]
    );
    assert_eq!(b.store.calls(), []);
}

/// The run ends during each change of the store in turn while a record is added after
/// `before`; after the restart the shack log is ready with the records the change found or the
/// records the change leaves, and a QSOKept of the record added promises it.
fn ended_during_each_change(before: &[CompletedQSO], ending: Ending) {
    let added = qso(9);
    let as_before: Vec<ShackLogRecord> = before.iter().map(record_of).collect();
    let mut as_after = as_before.clone();
    as_after.push(record_of(&added));
    let mut ended = 0;
    for k in 0.. {
        let mut b = if before.is_empty() {
            Bench::started()
        } else {
            let mut b = kept_and_stopped(before);
            b.start();
            b
        };
        b.store.end_at_change(k, ending);
        let crashed = b.ending_during(|b| {
            b.complete("A", added.clone());
            b.until(|log| !log.saving());
        });
        if !crashed {
            break;
        }
        ended += 1;
        // The controls last across the restarts of the bench: only the QSOKept of the record
        // added counts it done.
        let counted_done = b.kept().contains(&log_qso("A", &added));
        b.start();
        assert!(
            b.log().log_ready(),
            "{ending:?} in change {k}: the log can be used"
        );
        let records = b.records();
        assert!(
            records == as_before || records == as_after,
            "{ending:?} in change {k}: {records:?}"
        );
        if counted_done {
            assert_eq!(records, as_after, "durable before it is counted done");
        }
        // What is kept goes on whole.
        b.complete("A", qso(10));
        b.until(|log| !log.saving());
        b.restart();
        let mut expected = records.clone();
        expected.push(record_of(&qso(10)));
        assert_eq!(b.records(), expected, "{ending:?} in change {k}, kept on");
    }
    assert!(ended > 0, "the record is added by a change of the store");
}

// Factor: interruption=runEnded
// Proves: TC-011-005-P
#[test]
fn run_ending_during_a_record_added_leaves_the_records_before_or_after_it() {
    ended_during_each_change(&[qso(1), qso(2)], Ending::RunEnded);
}

// Factor: interruption=powerLost
// Proves: TC-011-005-P
#[test]
fn power_lost_during_a_record_added_leaves_the_records_before_or_after_it() {
    ended_during_each_change(&[qso(1), qso(2)], Ending::PowerLost);
}

// Factor: interruption=powerLost
// Proves: TC-011-005-E
#[test]
fn interruption_during_the_first_record_ever_kept_leaves_none_or_it() {
    ended_during_each_change(&[], Ending::PowerLost);
    ended_during_each_change(&[], Ending::RunEnded);
}

// Factor: storeRefuses=withinTries
// Proves: TC-011-005-P
#[test]
fn read_refused_for_less_than_the_tries_ends_ready_with_the_records() {
    let q = qso(1);
    let mut b = kept_and_stopped(std::slice::from_ref(&q));
    b.store.refuse_reads(true);
    b.start_only();
    let from = b.passed.0.get();
    while b.passed.0.get() - from < RETRY_MS / 2 {
        let log = b.log();
        assert!(
            !log.log_ready() && log.file_usable(),
            "neither while it is tried"
        );
        b.wait(RUN_MS);
    }
    assert!(b.store.refusals() > 0);
    b.store.refuse_reads(false);
    b.until(|log| log.log_ready() || !log.file_usable());

    assert!(b.log().log_ready());
    assert_eq!(b.records(), [record_of(&q)]);
}

// Factor: storeRefuses=outlastsTries
// Proves: TC-011-005-P
#[test]
fn read_refused_beyond_the_tries_makes_the_file_not_usable() {
    let mut b = kept_and_stopped(&[qso(1)]);
    let kept = b.folder.files();
    b.store.refuse_reads(true);
    b.readers.0.borrow_mut().clear();
    b.start_only();
    b.until_tries_spent(|b| {
        let log = b.log();
        assert!(!log.log_ready(), "not ready while the read is refused");
        !log.file_usable()
    });

    assert!(!b.log().file_usable());
    assert!(!b.log().log_ready());
    assert!(told(&b, ShackLogValue::FileUsable));
    assert_eq!(b.folder.files(), kept, "what is kept is left as it is");
}

// Factor: storeRefuses=outlastsTries
// Proves: TC-011-005-E
#[test]
fn later_read_refused_beyond_the_tries_fails_only_its_export() {
    let q = qso(1);
    let mut b = kept_and_stopped(std::slice::from_ref(&q));
    b.start();
    b.store.refuse_reads(true);
    b.store.forget_refusals();
    b.ui.take();
    b.log().export_log(ExportLog);
    b.until_tries_spent(|b| !b.ui.0.borrow().is_empty());

    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::ExportLog(ExportLog))]
    );
    assert!(
        b.log().log_ready() && b.log().file_usable(),
        "the log stays usable"
    );
    b.store.refuse_reads(false);
    let at = b.clock.0.get();
    assert_eq!(b.export_text(), export_text(&created(at), &[record_of(&q)]));
}

// Factor: storeRefuses=withinTries
// Proves: TC-011-005-E
#[test]
fn export_whose_read_is_refused_within_the_tries_gives_the_records() {
    let q = qso(1);
    let mut b = kept_and_stopped(std::slice::from_ref(&q));
    b.start();
    b.store.refuse_reads(true);
    b.ui.take();
    b.log().export_log(ExportLog);
    b.wait(RETRY_MS / 2);
    assert!(b.ui.take().is_empty(), "no answer while it is tried");
    b.store.refuse_reads(false);
    let at = b.clock.0.get();
    b.until_answer();
    let answer = b.ui.take();
    let expected = export_text(&created(at), &[record_of(&q)]);
    match answer.as_slice() {
        [UiItem::Adif(file)] => {
            // The answer may come in a later run, with the shack time a run later.
            let later = export_text(&created(b.clock.0.get()), &[record_of(&q)]);
            assert!(file.text == expected || file.text == later, "{}", file.text);
        }
        other => panic!("one ADIFFile: {other:?}"),
    }
}

// Factor: storeRefuses=untilShackEnded, logUse=exported
// Proves: TC-011-005-P
#[test]
fn export_not_answered_when_the_shack_goes_out_of_service_fails_then() {
    let mut b = kept_and_stopped(&[qso(1)]);
    b.start();
    b.log().shack_in_service_turns_true();
    b.store.refuse_reads(true);
    b.ui.take();
    b.log().export_log(ExportLog);
    b.wait(RETRY_MS / 3);
    assert!(b.ui.take().is_empty(), "no answer while it is tried");

    b.log().shack_in_service_turns_false();
    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::ExportLog(ExportLog))],
        "in that call, without waiting for its store"
    );
    b.store.refuse_reads(false);
    b.wait(RETRY_MS + 2 * RUN_MS);
    assert!(b.ui.take().is_empty(), "no ADIFFile after");
}

// Factor: storeRefuses=withinTries, logUse=exported
// Proves: TC-011-005-E
#[test]
fn export_during_the_read_at_the_start_waits_until_the_read_ends_ready() {
    let q = qso(1);
    let mut b = kept_and_stopped(std::slice::from_ref(&q));
    b.store.refuse_reads(true);
    b.start_only();
    b.ui.take();
    b.log().export_log(ExportLog);
    b.wait(RETRY_MS / 2);
    assert!(
        !b.log().log_ready() && b.log().file_usable(),
        "the read at the start is still tried"
    );
    assert!(b.ui.take().is_empty(), "no answer while the read is tried");

    b.store.refuse_reads(false);
    let at = b.clock.0.get();
    b.until_answer();
    assert!(b.log().log_ready(), "answered once the read has ended");
    match b.ui.take().as_slice() {
        [UiItem::Adif(file)] => {
            let expected = export_text(&created(at), &[record_of(&q)]);
            let later = export_text(&created(b.clock.0.get()), &[record_of(&q)]);
            assert!(file.text == expected || file.text == later, "{}", file.text);
        }
        other => panic!("one ADIFFile: {other:?}"),
    }
}

// Factor: storeRefuses=outlastsTries, logUse=exported
// Proves: TC-011-005-E
#[test]
fn export_during_a_read_at_the_start_that_fails_fails_when_the_read_ends() {
    let mut b = kept_and_stopped(&[qso(1)]);
    b.store.refuse_reads(true);
    b.start_only();
    b.ui.take();
    b.log().export_log(ExportLog);
    b.until_tries_spent(|b| {
        let ended = !b.log().file_usable();
        if !ended {
            assert!(
                b.ui.0.borrow().is_empty(),
                "no answer while the read is tried"
            );
        }
        ended
    });
    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::ExportLog(ExportLog))],
        "it fails at once once the read has made fileUsable false"
    );
}

/// What is kept: each file the runDirectory holds, with its content.
type Kept = Vec<(String, Vec<u8>)>;

/// Every file of what is kept is removed from the runDirectory after the start; gives them and
/// the number of the store's next call.
#[track_caller]
fn remove_what_is_kept(b: &Bench) -> (Kept, usize) {
    let kept = b.folder.files();
    assert!(!kept.is_empty(), "inconclusive: nothing is kept to remove");
    for (name, _) in &kept {
        fs::remove_file(b.folder.join(name)).expect("a file of the test");
    }
    (kept, b.store.calls().len())
}

fn put_back(b: &Bench, kept: &Kept) {
    for (name, content) in kept {
        fs::write(b.folder.join(name), content).expect("a file of the test");
    }
}

/// The files of what is kept that hold this 'app_wstxrust_contact_id': the records, which the
/// shack log keeps in the form of an export ('CL-010-23').
fn holding_id(kept: &Kept, id: &str) -> Kept {
    kept.iter()
        .filter(|(_, content)| String::from_utf8_lossy(content).contains(id))
        .cloned()
        .collect()
}

/// The file of the records is lost: every file of the runDirectory that holds this record.
#[track_caller]
fn remove_files_holding(b: &Bench, id: &str) {
    let records = holding_id(&b.folder.files(), id);
    assert!(!records.is_empty(), "the record stands in what is kept");
    for (name, _) in &records {
        fs::remove_file(b.folder.join(name)).expect("a file of the test");
    }
}

/// The contest of `holding_no_record`, its QSOs logged with its id ('CL-085-02').
const TEST_CONTEST: &str = "WSTX-TEST";

/// At the next start no station has a contest selected, so that only what the shack log kept
/// tells the contests' selections ('CL-010-21').
fn no_selection_at_the_next_start(b: &Bench) {
    let mut binds = b.shack.0.borrow_mut();
    binds.selected_contests.clear();
    binds.contest_selected_at.clear();
}

/// The answer to an ExportCabrillo of a contest: the text of its file, or the refusal.
#[track_caller]
fn cabrillo(b: &mut Bench, contest_id: &str) -> Result<String, CabrilloRefusalReason> {
    b.ui.take();
    b.log().export_cabrillo(ExportCabrillo {
        contest_id: contest_id.into(),
    });
    b.until_answer();
    match b.ui.take().as_slice() {
        [UiItem::Cabrillo(file)] => Ok(file.text.clone()),
        [UiItem::CabrilloRefused(refused)] => Err(refused.refusal_reason),
        other => panic!("one answer to ExportCabrillo: {other:?}"),
    }
}

/// The QSO line of a contest QSO of `contest_qso` on 20m ('CL-010-21': freq 14.075500 MHz in
/// whole kHz, cut off).
fn contest_line(q: &CompletedQSO) -> String {
    assert_eq!(
        q.freq.as_deref(),
        Some("14.075500"),
        "a QSO of the tests on 20m"
    );
    cabrillo_line(
        "14075",
        &q.qso_date,
        &q.time_on,
        SHACK_CALL,
        q.stx_string.as_deref().unwrap_or(""),
        &q.call,
        q.srx_string.as_deref().unwrap_or(""),
    )
}

/// The store's changes since its call `from`.
fn changes_since(b: &Bench, from: usize) -> Vec<StoreCall> {
    b.store
        .calls_from(from)
        .into_iter()
        .filter(StoreCall::is_change)
        .collect()
}

/// While the shack log holds a record and what is kept is gone, nothing is written in the
/// runDirectory from the store's call `from` on: no write, nothing replaced, nothing created.
#[track_caller]
fn nothing_written_since(b: &Bench, from: usize) {
    let written: Vec<StoreCall> = b
        .store
        .calls_from(from)
        .into_iter()
        .filter(|c| matches!(c, StoreCall::Write(_) | StoreCall::Replace(..)))
        .collect();
    assert_eq!(written, [], "nothing is written there");
    assert_eq!(b.folder.files(), [], "nothing is created there");
}

/// A shack log that holds the record of qso(1), started on it.
fn holding_a_record() -> Bench {
    let mut b = kept_and_stopped(&[qso(1)]);
    b.start();
    b
}

/// A started shack log that holds no record and has kept a contest's selection.
fn holding_no_record() -> Bench {
    let mut b = Bench::started();
    b.select(vec![(contest(TEST_CONTEST, None), T0)]);
    b.wait(2 * RUN_MS);
    assert!(b.records().is_empty());
    b
}

// Factor: storeRefuses=fileGone, logUse=exported
// Proves: TC-011-005-P
#[test]
fn export_while_the_records_kept_are_gone_fails_after_the_tries_and_is_given_when_they_are_back() {
    let mut b = holding_a_record();
    let (kept, from) = remove_what_is_kept(&b);
    b.ui.take();
    b.log().export_log(ExportLog);
    b.run();
    b.until_tries_spent_from(
        |b| b.store.first_call_from(from),
        |b| !b.ui.0.borrow().is_empty(),
    );
    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::ExportLog(ExportLog))]
    );
    assert!(b.log().file_usable(), "fileUsable stays");
    assert_eq!(b.records(), [record_of(&qso(1))]);
    nothing_written_since(&b, from);

    // Back within the tries: the export is given.
    b.log().export_log(ExportLog);
    b.wait(RETRY_MS / 2);
    assert!(b.ui.take().is_empty(), "no answer while it is tried");
    put_back(&b, &kept);
    let at = b.clock.0.get();
    b.until_answer();
    match b.ui.take().as_slice() {
        [UiItem::Adif(file)] => {
            let expected = export_text(&created(at), &[record_of(&qso(1))]);
            let later = export_text(&created(b.clock.0.get()), &[record_of(&qso(1))]);
            assert!(file.text == expected || file.text == later, "{}", file.text);
        }
        other => panic!("one ADIFFile: {other:?}"),
    }
}

// Factor: storeRefuses=fileGone, logUse=recordAdded
// Proves: TC-011-005-P
#[test]
fn record_added_while_the_records_kept_are_gone_waits_then_is_given_up_and_nothing_is_written() {
    let mut b = holding_a_record();
    let (_, from) = remove_what_is_kept(&b);
    let added = qso(2);
    b.complete("A", added.clone());
    b.run();
    assert_eq!(
        b.log().blocked_qso(),
        Some(&log_qso("A", &added)),
        "blockedQSO names it"
    );
    b.until_tries_spent_from(
        |b| b.store.first_call_from(from),
        |b| !b.log().given_up_qsos().is_empty(),
    );
    assert_eq!(b.log().given_up_qsos(), [log_qso("A", &added)]);
    assert_eq!(b.log().blocked_qso(), None);
    assert!(!b.kept().contains(&log_qso("A", &added)), "no QSOKept");
    assert_eq!(
        b.records(),
        [record_of(&qso(1))],
        "a record given up is not in it"
    );
    assert!(b.log().file_usable(), "fileUsable stays");
    nothing_written_since(&b, from);
}

// Factor: storeRefuses=fileGone, logUse=logImport
// Proves: TC-011-005-P
#[test]
fn log_import_while_the_records_kept_are_gone_fails_after_the_tries_and_is_taken_when_they_are_back(
) {
    let mut b = holding_a_record();
    let (kept, from) = remove_what_is_kept(&b);
    let good = file_of_records(&[record_of(&qso(5))]);
    b.ui.take();
    b.log().log_import(LogImport { file: good.clone() });
    b.run();
    b.until_tries_spent_from(
        |b| b.store.first_call_from(from),
        |b| !b.ui.0.borrow().is_empty(),
    );
    assert_eq!(
        b.ui.take(),
        [log_failed(LogFileRequest::LogImport(LogImport {
            file: good.clone()
        }))]
    );
    assert!(b.log().file_usable(), "fileUsable stays");
    assert_eq!(b.records(), [record_of(&qso(1))]);
    nothing_written_since(&b, from);

    // Back within the tries: the import is taken.
    b.log().log_import(LogImport { file: good });
    b.wait(RETRY_MS / 2);
    assert!(b.ui.take().is_empty(), "no answer while it is tried");
    put_back(&b, &kept);
    b.until_answer();
    let answer = b.ui.take();
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(_)]),
        "{answer:?}"
    );
    b.restart();
    assert_eq!(b.records(), [record_of(&qso(1)), record_of(&qso(5))]);
}

// Factor: storeRefuses=fileGoneEmpty, logUse=exported
// Proves: TC-011-005-P
#[test]
fn export_while_what_is_kept_is_gone_and_no_record_is_held_gives_the_file_without_a_record() {
    let mut b = holding_no_record();
    remove_what_is_kept(&b);
    let at = b.clock.0.get();
    assert_eq!(b.export_text(), export_text(&created(at), &[]));
}

// Factor: storeRefuses=fileGoneEmpty, logUse=recordAdded
// Proves: TC-011-005-P
#[test]
fn record_added_while_what_is_kept_is_gone_and_no_record_is_held_is_kept_alone_with_the_selections()
{
    let mut b = holding_no_record();
    remove_what_is_kept(&b);
    let added = contest_qso(2, TEST_CONTEST, "1", "2");
    b.complete("A", added.clone());
    b.until(|log| !log.saving());
    assert_eq!(b.kept(), [log_qso("A", &added)], "one QSOKept");
    assert!(b.log().given_up_qsos().is_empty());
    no_selection_at_the_next_start(&b);
    b.restart();
    assert_eq!(
        b.records(),
        [record_of(&added)],
        "what is kept holds exactly it"
    );
    assert_eq!(
        cabrillo(&mut b, TEST_CONTEST),
        Ok(cabrillo_text(&full_header(), &[contest_line(&added)])),
        "its change wrote contestSelections there again"
    );
}

// Factor: storeRefuses=fileGoneEmpty, logUse=recordAdded
// Proves: TC-011-005-E
#[test]
fn records_written_again_after_what_is_kept_was_gone_then_lost_before_the_next_start_cannot_be_used(
) {
    let mut b = holding_no_record();
    remove_what_is_kept(&b);
    let added = qso(2);
    b.complete("A", added.clone());
    b.until(|log| !log.saving());
    assert_eq!(b.kept(), [log_qso("A", &added)], "kept");
    b.stop();

    remove_files_holding(&b, &added.app_wstxrust_contact_id);
    let before = b.folder.files();
    assert_eq!(
        start_outcome(&mut b),
        None,
        "kept there and not found there: fileUsable false"
    );
    assert_eq!(b.folder.files(), before, "what is kept is left as it is");
}

// Factor: storeRefuses=fileGone, logUse=recordAdded
// Proves: TC-011-005-E
#[test]
fn records_put_back_alone_while_a_record_is_held_then_lost_before_the_next_start_cannot_be_used() {
    let mut b = holding_a_record();
    let (kept, _) = remove_what_is_kept(&b);
    let added = qso(2);
    b.complete("A", added.clone());
    b.run();
    assert_eq!(
        b.log().blocked_qso(),
        Some(&log_qso("A", &added)),
        "the loss is met: blockedQSO names it"
    );

    // Within the tries, only the file of the records comes back, as from a backup.
    let records_file = holding_id(&kept, &qso(1).app_wstxrust_contact_id);
    assert!(
        !records_file.is_empty(),
        "the records stand in what is kept"
    );
    put_back(&b, &records_file);
    b.until(|log| !log.saving());
    assert!(
        b.kept().contains(&log_qso("A", &added)),
        "kept once the file is back"
    );
    assert!(b.log().given_up_qsos().is_empty());
    b.stop();

    remove_files_holding(&b, &added.app_wstxrust_contact_id);
    let before = b.folder.files();
    assert_eq!(
        start_outcome(&mut b),
        None,
        "kept there and not found there: fileUsable false"
    );
    assert_eq!(b.folder.files(), before, "what is kept is left as it is");
}

// Factor: storeRefuses=fileGone, logUse=exported
// Proves: TC-011-005-E
#[test]
fn records_put_back_alone_after_an_export_met_the_loss_then_lost_before_the_next_start_cannot_be_used(
) {
    let mut b = holding_a_record();
    let (kept, from) = remove_what_is_kept(&b);
    b.ui.take();
    b.log().export_log(ExportLog);
    b.run();
    assert!(
        b.store.first_call_from(from).is_some(),
        "inconclusive: the export did not meet the loss"
    );

    // Within the tries, only the file of the records comes back, as from a backup.
    let records_file = holding_id(&kept, &qso(1).app_wstxrust_contact_id);
    assert!(
        !records_file.is_empty(),
        "the records stand in what is kept"
    );
    put_back(&b, &records_file);
    b.until_answer();
    match b.ui.take().as_slice() {
        [UiItem::Adif(_)] => {}
        other => panic!("the export is given once the file is back: {other:?}"),
    }
    let added = qso(2);
    b.complete("A", added.clone());
    b.until(|log| !log.saving());
    assert!(b.kept().contains(&log_qso("A", &added)), "kept");
    b.stop();

    remove_files_holding(&b, &added.app_wstxrust_contact_id);
    let before = b.folder.files();
    assert_eq!(
        start_outcome(&mut b),
        None,
        "kept there and not found there: fileUsable false"
    );
    assert_eq!(b.folder.files(), before, "what is kept is left as it is");
}

/// While the shack log holds the record of qso(1), the operator removes what is kept, its mark
/// with it, and puts back only the file of the records before the shack log calls its store: the
/// shack log does not meet the loss.
#[track_caller]
fn mark_removed_and_records_put_back_unmet() -> Bench {
    let b = holding_a_record();
    let (kept, from) = remove_what_is_kept(&b);
    let records_file = holding_id(&kept, &qso(1).app_wstxrust_contact_id);
    assert!(
        !records_file.is_empty(),
        "the records stand in what is kept"
    );
    assert!(
        records_file.len() < kept.len(),
        "inconclusive: the mark stands in the file of the records"
    );
    put_back(&b, &records_file);
    assert_eq!(
        b.store.calls().len(),
        from,
        "inconclusive: the shack log met the loss"
    );
    b
}

// Factor: keptAtStart=recordsWithoutMark
// Proves: TC-011-005-P
#[test]
fn records_kept_without_the_mark_are_read_at_the_start() {
    let (first, second) = (qso(1), qso(2));
    let mut b = kept_and_stopped(&[first.clone(), second.clone()]);
    let (kept, _) = remove_what_is_kept(&b);
    let records_file = holding_id(&kept, &first.app_wstxrust_contact_id);
    assert!(
        !records_file.is_empty(),
        "the records stand in what is kept"
    );
    assert!(
        records_file.len() < kept.len(),
        "inconclusive: the mark stands in the file of the records"
    );
    put_back(&b, &records_file);
    b.readers.0.borrow_mut().clear();
    b.start();

    assert!(b.log().log_ready(), "its records without its mark are read");
    assert!(b.log().file_usable());
    assert!(told(&b, ShackLogValue::LogReady));
    assert_eq!(b.records(), [record_of(&first), record_of(&second)]);
}

// Factor: keptAtStart=neverKept
// Proves: TC-011-005-E
#[test]
fn mark_removed_and_only_the_records_put_back_unmet_then_lost_counts_as_never_kept() {
    let mut b = mark_removed_and_records_put_back_unmet();
    let added = qso(2);
    b.complete("A", added.clone());
    b.until(|log| !log.saving());
    assert!(b.kept().contains(&log_qso("A", &added)), "kept");
    assert!(b.log().given_up_qsos().is_empty());
    b.stop();

    remove_files_holding(&b, &added.app_wstxrust_contact_id);
    assert_eq!(
        start_outcome(&mut b),
        Some(Vec::new()),
        "without its mark and its records: never kept there, and empty"
    );
}

// Factor: keptAtStart=recordsWithoutMark, logUse=recordAdded
// Proves: TC-011-005-E
#[test]
fn mark_removed_and_only_the_records_put_back_unmet_is_written_again_by_the_next_runs_first_change()
{
    let mut b = mark_removed_and_records_put_back_unmet();
    let added = qso(2);
    b.complete("A", added.clone());
    b.until(|log| !log.saving());
    assert!(b.kept().contains(&log_qso("A", &added)), "kept");
    b.stop();

    b.start();
    assert!(b.log().log_ready(), "its records without its mark are read");
    assert_eq!(b.records(), [record_of(&qso(1)), record_of(&added)]);
    let next = qso(3);
    b.complete("A", next.clone());
    b.until(|log| !log.saving());
    assert!(b.kept().contains(&log_qso("A", &next)), "kept");
    b.stop();

    remove_files_holding(&b, &next.app_wstxrust_contact_id);
    let before = b.folder.files();
    assert_eq!(
        start_outcome(&mut b),
        None,
        "the first change of the next run wrote the mark: fileUsable false"
    );
    assert_eq!(b.folder.files(), before, "what is kept is left as it is");
}

// Factor: storeRefuses=fileGoneEmpty, logUse=logImport
// Proves: TC-011-005-P
#[test]
fn log_import_while_what_is_kept_is_gone_and_no_record_is_held_is_taken_and_kept_alone() {
    let mut b = holding_no_record();
    remove_what_is_kept(&b);
    let imported = [record_of(&qso(5)), record_of(&qso(6))];
    let answer = b.import(&file_of_records(&imported));
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(_)]),
        "{answer:?}"
    );
    b.restart();
    assert_eq!(
        b.records(),
        imported,
        "what is kept holds exactly its records"
    );
}

// Factor: logUse=selectionChanged, storeRefuses=fileGoneEmpty
// Proves: TC-011-005-P
#[test]
fn selection_changed_while_what_is_kept_is_gone_and_no_record_is_held_is_kept_with_the_selections_held(
) {
    let mut b = holding_no_record();
    remove_what_is_kept(&b);
    let other = "WSTX-OTHER";
    b.select(vec![(contest(other, None), T0 + MINUTE_MS)]);
    b.wait(RETRY_MS);
    no_selection_at_the_next_start(&b);
    b.restart();

    assert!(b.records().is_empty(), "kept without a record");
    let no_qso = cabrillo_text(&full_header(), &[]);
    assert_eq!(
        cabrillo(&mut b, other),
        Ok(no_qso.clone()),
        "the change kept"
    );
    assert_eq!(
        cabrillo(&mut b, TEST_CONTEST),
        Ok(no_qso),
        "contestSelections as it holds them"
    );
}

// Factor: logUse=selectionChanged, storeRefuses=withinTries
// Proves: TC-011-005-P
#[test]
fn selection_changed_while_a_record_waits_and_the_store_refuses_within_the_tries_is_kept() {
    let mut b = Bench::started();
    b.store.refuse_changes_for(&b.passed, RETRY_MS / 2);
    let q = contest_qso(2, TEST_CONTEST, "1", "2");
    b.complete("A", q.clone());
    b.run();
    assert_eq!(
        b.log().blocked_qso(),
        Some(&log_qso("A", &q)),
        "the record waits"
    );
    b.select(vec![(contest(TEST_CONTEST, None), T0)]);
    b.until(|log| !log.saving());
    assert_eq!(b.kept(), [log_qso("A", &q)]);
    b.wait(RETRY_MS);
    no_selection_at_the_next_start(&b);
    b.restart();

    assert_eq!(b.records(), [record_of(&q)]);
    assert_eq!(
        cabrillo(&mut b, TEST_CONTEST),
        Ok(cabrillo_text(&full_header(), &[contest_line(&q)])),
        "the selection is kept"
    );
}

// Factor: logUse=selectionChanged, storeRefuses=outlastsTries
// Proves: TC-011-005-E
#[test]
fn selection_whose_change_is_refused_beyond_the_tries_is_given_up_and_kept_by_the_next_change() {
    let mut b = Bench::started();
    b.store.refuse_changes(true);
    b.store.forget_refusals();
    b.select(vec![(contest(TEST_CONTEST, None), T0)]);
    b.wait(RETRY_MS + 3 * RUN_MS);
    let (first, last) = {
        let s = b.store.0.borrow();
        let at = &s.refused_at;
        (at.first().copied(), at.last().copied())
    };
    let first = first.expect("inconclusive: the selection's change was not tried");
    let last = last.expect("a refusal");
    assert!(
        last - first <= RETRY_MS + RUN_MS,
        "tried until retrySeconds, not after: the last try {} ms after the first",
        last - first
    );

    // Given up: the store takes changes again, and nothing is tried until the next change.
    b.store.refuse_changes(false);
    let from = b.store.calls().len();
    b.wait(RETRY_MS);
    assert_eq!(
        changes_since(&b, from),
        [],
        "a change given up is not tried"
    );

    let q = contest_qso(2, TEST_CONTEST, "1", "2");
    b.complete("A", q.clone());
    b.until(|log| !log.saving());
    assert_eq!(b.kept(), [log_qso("A", &q)]);
    no_selection_at_the_next_start(&b);
    b.restart();
    assert_eq!(
        cabrillo(&mut b, TEST_CONTEST),
        Ok(cabrillo_text(&full_header(), &[contest_line(&q)])),
        "the next change that succeeds keeps it"
    );
}

// Factor: logUse=selectionChanged, storeRefuses=fileGone
// Proves: TC-011-005-E
#[test]
fn selection_changed_while_the_records_kept_are_gone_and_a_record_is_held_is_kept_by_the_next_change(
) {
    let mut b = holding_a_record();
    let (kept, from) = remove_what_is_kept(&b);
    b.select(vec![(contest(TEST_CONTEST, None), T0)]);
    b.wait(RETRY_MS + 3 * RUN_MS);
    assert!(
        b.store.first_call_from(from).is_some(),
        "inconclusive: the selection's change did not meet the loss"
    );
    nothing_written_since(&b, from);

    // Back after the tries: the change is given up, and nothing is tried until the next change.
    put_back(&b, &kept);
    let back = b.store.calls().len();
    b.wait(RETRY_MS);
    assert_eq!(
        changes_since(&b, back),
        [],
        "a change given up is not tried"
    );

    let q = contest_qso(2, TEST_CONTEST, "1", "2");
    b.complete("A", q.clone());
    b.until(|log| !log.saving());
    assert!(b.kept().contains(&log_qso("A", &q)));
    no_selection_at_the_next_start(&b);
    b.restart();
    assert_eq!(b.records(), [record_of(&qso(1)), record_of(&q)]);
    assert_eq!(
        cabrillo(&mut b, TEST_CONTEST),
        Ok(cabrillo_text(&full_header(), &[contest_line(&q)])),
        "the next change that succeeds keeps it"
    );
}

// Factor: gridKnown=false
// Proves: TC-011-005-P
#[test]
fn record_without_grid_is_kept_and_exported_with_an_empty_gridsquare() {
    let q = CompletedQSO {
        gridsquare: None,
        ..qso(1)
    };
    let mut b = kept_and_stopped(std::slice::from_ref(&q));
    b.start();
    assert_eq!(b.records(), [record_of(&q)]);
    let at = b.clock.0.get();
    let text = b.export_text();
    assert!(text.contains("<gridsquare:0>"), "{text}");
    assert_eq!(text, export_text(&created(at), &[record_of(&q)]));
}

// Proves: TC-011-005-E
#[test]
fn export_of_an_empty_shack_log_is_the_header_alone() {
    let mut b = Bench::started();
    let at = b.clock.0.get();
    assert_eq!(b.export_text(), export_text(&created(at), &[]));
}

// Proves: TC-011-005-E
#[test]
fn export_writes_every_field_of_a_full_record_in_the_order_of_the_record() {
    let q = CompletedQSO {
        submode: Some("FT4".into()),
        mode: "MFSK".into(),
        prop_mode: Some("ES".into()),
        class: Some("2A".into()),
        arrl_sect: Some("EMA".into()),
        state: Some("MA".into()),
        ..contest_qso(1, "ARRL-DIGI", "12", "34")
    };
    let mut b = kept_and_stopped(std::slice::from_ref(&q));
    b.start();
    let at = b.clock.0.get();
    assert_eq!(b.export_text(), export_text(&created(at), &[record_of(&q)]));
}

// Proves: TC-011-005-N
#[test]
fn log_folder_creates_no_folder_and_a_call_on_a_missing_folder_is_refused() {
    let base = TestFolder::new();
    let missing = base.join("not-there");
    let mut store = LogFolder::new(missing.clone());

    assert!(
        store.read("records").is_err(),
        "a read is refused, not empty"
    );
    assert!(store.write("records", b"x").is_err());
    assert!(store.append("records", b"x").is_err());
    assert!(!missing.exists(), "it creates no folder");
}

// Proves: TC-011-005-E
#[test]
fn log_folder_keeps_what_it_is_given_file_by_file() {
    let base = TestFolder::new();
    let mut store = LogFolder::new(base.path().to_path_buf());

    assert_eq!(store.read("a").expect("readable"), None, "no such file");
    store.write("a", b"one").expect("written");
    store.append("a", b" two").expect("appended");
    let not_there = store
        .append("b", b"new")
        .expect_err("an append to a file that is not there");
    assert_eq!(not_there.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(
        store.read("b").expect("readable"),
        None,
        "an append creates nothing"
    );
    assert_eq!(
        store.read("a").expect("readable"),
        Some(b"one two".to_vec())
    );
    store.write("b", b"new").expect("created by a write");
    store.replace("b", "a").expect("replaced");
    assert_eq!(store.read("a").expect("readable"), Some(b"new".to_vec()));
    assert_eq!(store.read("b").expect("readable"), None, "from is gone");
    store.remove("a").expect("removed");
    store
        .remove("a")
        .expect("a file that is not there is no error");
    assert!(base.files().is_empty());
}
