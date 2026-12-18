//! TC-011-001 'A completed QSO kept once' ('CL-010-04').
//!
//! Base run: identity newToLog, writing written: station A's QSO hands over a CompletedQSO the
//! shack log does not hold, and it is written at once.

mod support;

use std::fs;

use support::adif::*;
use support::*;
use wstx_shacklog::*;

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
    again.app_wstxrust_contact_id = q.app_wstxrust_contact_id.clone();
    b.complete("B", again);

    assert_eq!(b.records(), [record_of(&q)]);
    assert!(b.kept().is_empty(), "no QSOKept");
    assert!(b.log().not_logged_qsos().is_empty(), "no entry");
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
// Proves: TC-011-001-N
#[test]
fn log_file_that_appears_after_a_start_without_one_is_left_and_the_qso_not_logged() {
    let mut b = Bench::started();
    let appeared = b"a log file put there by the operator";
    fs::write(b.log_file(), appeared).expect("a file of the test");
    let (lost, next) = (qso(1), qso(2));
    b.complete("A", lost.clone());
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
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
