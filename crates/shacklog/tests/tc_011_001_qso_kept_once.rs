//! TC-011-001 'A completed QSO kept once' ('CL-010-04').
//!
//! Base run: identity newToLog, writing written: station A's QSO hands over a CompletedQSO the
//! shack log does not hold, and it is written at once.

mod support;

use std::fs;

use support::adif::*;
use support::*;
use wsjt_rust_shacklog::*;

/// How often the log file, in the export's form ('CL-010-23'), holds the QSO's id.
fn ids_in_the_file(b: &Bench, q: &CompletedQSO) -> usize {
    let id = &q.app_wsjtrust_contact_id;
    let text = fs::read_to_string(b.log_file()).expect("the log file");
    text.matches(&format!(
        "<app_wsjtrust_contact_id:{}>{id}",
        id.chars().count()
    ))
    .count()
}

/// A start without a log file that met a write error when it created it, so that none stands.
fn started_without_creating_the_file() -> Bench {
    let mut b = Bench::unstarted();
    b.store.answers(StoreAnswer::NotWritten);
    b.start();
    b.store.answers(StoreAnswer::Product);
    assert!(!b.log_file().exists(), "no file was created");
    b
}

// Proves: TC-011-001-P
#[test]
fn completed_qso_is_kept_once_and_reported_once_as_kept() {
    let mut b = Bench::started();
    let q = qso(1);
    b.complete("A", q.clone());

    assert_eq!(
        b.records(),
        [record_of(&q)],
        "the CompletedQSO and 'lotw_qsl_sent' N"
    );
    assert_eq!(b.kept(), [log_qso("A", &q)]);
    assert!(b.told(ShackLogValue::Records));
    assert!(b.log().not_logged_qsos().is_empty());
    assert_eq!(ids_in_the_file(&b, &q), 1);

    b.restart();
    assert_eq!(
        b.records(),
        [record_of(&q)],
        "kept from one run to the next"
    );
}

// Factor: identity=inShackLog
// Proves: TC-011-001-P
#[test]
fn completed_qso_whose_id_the_shack_log_holds_adds_nothing_and_is_reported_nowhere() {
    let q = qso(1);
    let mut b = Bench::keeping(std::slice::from_ref(&q));
    b.restart();

    let mut again = qso(2);
    again.app_wsjtrust_contact_id = q.app_wsjtrust_contact_id.clone();
    b.complete("B", again);

    assert_eq!(b.records(), [record_of(&q)]);
    assert!(b.kept().is_empty(), "no QSOKept");
    assert!(b.log().not_logged_qsos().is_empty(), "no entry");
    assert_eq!(ids_in_the_file(&b, &q), 1);
}

// Factor: writing=lockedBriefly
// Proves: TC-011-001-P
#[test]
fn completed_qso_waits_for_a_locked_file_and_is_kept_once_when_it_is_free() {
    let (before, q) = (qso(1), qso(2));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    b.store.answers(StoreAnswer::Locked);
    b.complete("A", q.clone());
    b.wait(FILE_WAIT_MS - 1);
    assert!(b.kept().is_empty() && b.log().not_logged_qsos().is_empty());
    assert_eq!(b.records(), [record_of(&before)], "not kept while it waits");
    b.store.answers(StoreAnswer::Product);
    b.run();

    assert_eq!(b.kept(), [log_qso("A", &q)], "one QSOKept");
    assert!(b.log().not_logged_qsos().is_empty());
    assert_eq!(b.records(), [record_of(&before), record_of(&q)]);
}

// Factor: writing=writeError
// Proves: TC-011-001-P
#[test]
fn completed_qso_whose_write_fails_is_not_logged_at_once_and_the_next_is_kept() {
    let mut b = Bench::started();
    let (lost, next) = (qso(1), qso(2));
    b.store.answers(StoreAnswer::Failed);
    b.complete("A", lost.clone());

    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    assert!(b.told(ShackLogValue::NotLoggedQSOs));
    assert!(b.kept().is_empty(), "no QSOKept");
    assert!(b.records().is_empty());

    b.store.answers(StoreAnswer::Product);
    let writes = b.store.writes();
    b.wait(2 * FILE_WAIT_MS);
    assert_eq!(b.store.writes(), writes, "nothing is tried again");
    b.complete("B", next.clone());
    assert_eq!(b.kept(), [log_qso("B", &next)]);
    assert_eq!(
        b.log().not_logged_qsos(),
        [log_qso("A", &lost)],
        "it stays listed"
    );
    b.restart();
    assert_eq!(b.records(), [record_of(&next)]);
    assert!(
        b.log().not_logged_qsos().is_empty(),
        "the list ends with the run"
    );
}

// Factor: writing=writeError
// Proves: TC-011-001-E
#[test]
fn lock_that_outlasts_the_wait_is_a_write_error_at_its_end() {
    let (before, lost, next) = (qso(1), qso(2), qso(3));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    b.store.answers(StoreAnswer::Locked);
    b.complete("A", lost.clone());
    b.wait(FILE_WAIT_MS - 1);
    assert!(b.log().not_logged_qsos().is_empty(), "it waits");
    b.wait(1);
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);

    b.store.answers(StoreAnswer::Product);
    let writes = b.store.writes();
    b.wait(2 * FILE_WAIT_MS);
    assert_eq!(b.store.writes(), writes, "nothing is tried again");
    b.complete("A", next.clone());
    assert_eq!(b.kept(), [log_qso("A", &next)]);
    assert_eq!(b.records(), [record_of(&before), record_of(&next)]);
}

// Factor: writing=writeError
// Proves: TC-011-001-E
#[test]
fn qsos_not_logged_are_listed_in_the_order_taken_each_with_its_station() {
    let mut b = Bench::keeping(&[qso(1)]);
    let (first, second) = (qso(3), qso(2));
    b.store.answers(StoreAnswer::Locked);
    b.complete("C", first.clone());
    b.complete("A", second.clone());
    b.wait(3 * FILE_WAIT_MS);

    assert_eq!(
        b.log().not_logged_qsos(),
        [log_qso("C", &first), log_qso("A", &second)]
    );
    assert!(b.kept().is_empty());
}

// Factor: writing=lockedBriefly
// Proves: TC-011-001-E
#[test]
fn qsos_that_wait_for_a_locked_file_are_kept_in_the_order_taken_each_with_its_station() {
    let mut b = Bench::keeping(&[qso(9)]);
    let (first, second, third) = (qso(3), qso(1), qso(2));
    b.store.answers(StoreAnswer::Locked);
    b.complete("A", first.clone());
    b.complete("C", second.clone());
    b.complete("B", third.clone());
    b.store.answers(StoreAnswer::Product);
    b.run();

    assert_eq!(
        b.kept(),
        [
            log_qso("A", &first),
            log_qso("C", &second),
            log_qso("B", &third)
        ]
    );
    let expected = [qso(9), first, second, third].map(|q| record_of(&q));
    assert_eq!(b.records(), expected);
}

// Factor: writing=writeError
// Proves: TC-011-001-E
#[test]
fn qso_handed_again_after_its_write_error_is_kept_once_and_its_entry_stays() {
    let mut b = Bench::started();
    let q = contest_qso(1, "ARRL-DIGI", "1", "5");
    b.store.answers(StoreAnswer::Failed);
    b.complete("A", q.clone());
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &q)]);
    assert!(b.kept().is_empty() && b.records().is_empty());

    b.store.answers(StoreAnswer::Product);
    b.complete("A", q.clone());
    assert_eq!(b.kept(), [log_qso("A", &q)], "one QSOKept");
    assert_eq!(b.records(), [record_of(&q)], "one record");
    assert_eq!(
        b.log().not_logged_qsos(),
        [log_qso("A", &q)],
        "its entry stands for the rest of the run"
    );
    b.restart();
    assert_eq!(b.records(), [record_of(&q)]);
}

// Factor: writing=writeError
// Proves: TC-011-001-E
#[test]
fn qso_handed_again_whose_second_write_also_fails_has_two_entries() {
    let mut b = Bench::started();
    let q = qso(1);
    b.store.answers(StoreAnswer::Failed);
    b.complete("A", q.clone());
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &q)], "the first");
    b.readers.0.borrow_mut().clear();
    b.complete("A", q.clone());

    assert_eq!(
        b.log().not_logged_qsos(),
        [log_qso("A", &q), log_qso("A", &q)],
        "one entry for each CompletedQSO handed over"
    );
    assert!(b.told(ShackLogValue::NotLoggedQSOs));
    assert!(b.kept().is_empty(), "no QSOKept");
    assert!(b.records().is_empty());
}

// Factor: writing=lockedBriefly
// Proves: TC-011-001-E
#[test]
fn qso_handed_again_while_its_first_waits_adds_nothing_once_the_first_is_kept() {
    let (before, q) = (qso(1), qso(2));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    b.store.answers(StoreAnswer::Locked);
    b.complete("A", q.clone());
    b.complete("A", q.clone());
    b.store.answers(StoreAnswer::Product);
    b.run();

    assert_eq!(b.kept(), [log_qso("A", &q)], "one QSOKept");
    assert_eq!(b.records(), [record_of(&before), record_of(&q)]);
    assert!(b.log().not_logged_qsos().is_empty(), "no entry");
}

// Factor: writing=writeError
// Proves: TC-011-001-E
#[test]
fn qso_handed_again_while_its_first_waits_is_written_when_the_first_meets_a_write_error() {
    let (before, q) = (qso(1), qso(2));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    b.store.answers(StoreAnswer::Locked);
    b.complete("A", q.clone());
    b.wait(FILE_WAIT_MS - 1);
    b.complete("A", q.clone());
    b.wait(1);
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &q)], "the first");
    assert!(b.kept().is_empty());
    b.store.answers(StoreAnswer::Product);
    b.run();

    assert_eq!(b.kept(), [log_qso("A", &q)], "the second");
    assert_eq!(b.records(), [record_of(&before), record_of(&q)]);
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &q)]);
}

// Factor: writing=lockedBriefly
// Proves: TC-011-001-E
#[test]
fn first_qso_after_a_start_without_a_log_file_waits_while_the_new_file_is_locked() {
    let mut b = started_without_creating_the_file();
    let q = qso(1);
    b.store.answers(StoreAnswer::Locked);
    b.complete("A", q.clone());
    b.wait(FILE_WAIT_MS - 1);
    assert!(b.kept().is_empty() && b.log().not_logged_qsos().is_empty());
    b.store.answers(StoreAnswer::Product);
    b.run();

    assert_eq!(b.kept(), [log_qso("A", &q)]);
    assert!(b.log().not_logged_qsos().is_empty());
}

// Factor: writing=writeError
// Proves: TC-011-001-N
#[test]
fn log_file_that_appears_after_a_start_without_one_is_left_by_each_write_and_no_qso_logged() {
    let mut b = started_without_creating_the_file();
    let appeared = b"a log file put there by the operator";
    fs::write(b.log_file(), appeared).expect("a file of the test");
    let (lost, lost_too, next) = (qso(1), qso(3), qso(2));
    b.complete("A", lost.clone());
    b.complete("B", lost_too.clone());
    assert_eq!(
        b.log().not_logged_qsos(),
        [log_qso("A", &lost), log_qso("B", &lost_too)]
    );
    assert!(b.kept().is_empty() && b.records().is_empty());
    assert_eq!(fs::read(b.log_file()).unwrap(), appeared, "left as it is");

    fs::remove_file(b.log_file()).expect("a file of the test");
    b.complete("A", next.clone());
    assert_eq!(b.kept(), [log_qso("A", &next)]);
    b.restart();
    assert_eq!(b.records(), [record_of(&next)]);
}

// Factor: writing=writeError
// Proves: TC-011-001-E
#[test]
fn qso_is_not_logged_while_the_directory_is_missing_and_the_next_is_once_it_stands() {
    let mut b = Bench::unstarted();
    let missing = b.folder.join("gone");
    b.run_in_missing(&missing);
    b.start();
    let (lost, next) = (qso(1), qso(2));
    b.complete("A", lost.clone());
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    assert!(!missing.exists(), "no directory is created");

    fs::create_dir(&missing).expect("a folder of the test");
    b.complete("A", next.clone());
    assert_eq!(b.kept(), [log_qso("A", &next)]);
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    b.restart();
    assert_eq!(b.records(), [record_of(&next)]);
}

// Proves: TC-011-001-E
#[test]
fn log_file_that_vanishes_during_the_run_is_made_again_with_every_record_by_the_next_write() {
    let (first, second) = (qso(1), qso(2));
    let mut b = Bench::keeping(std::slice::from_ref(&first));
    b.restart();
    fs::remove_file(b.log_file()).expect("the log file");
    b.complete("A", second.clone());
    assert_eq!(b.kept(), [log_qso("A", &second)]);
    b.restart();

    assert_eq!(b.records(), [record_of(&first), record_of(&second)]);
}
