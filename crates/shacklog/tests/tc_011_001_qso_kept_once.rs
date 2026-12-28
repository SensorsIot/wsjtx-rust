//! TC-011-001 'A completed QSO kept once' ('CL-010-04'): what the write of a CompletedQSO meets. The
//! log file is held by the test as another program would hold it.

#![cfg(windows)]

mod support;

use support::adif::*;
use support::*;
use wsjt_rust_shacklog::CompletedQSO;

/// A QSO completed while a backup or another log program has the log open still gets into the log,
/// and only once, so that the operator neither loses it nor finds it twice.
// Proves: TC-011-001
#[test]
fn completed_qso_waits_for_a_locked_file_and_is_kept_once_when_it_is_free() {
    let (before, q) = (qso(1), qso(2));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    let held = open_in_another_program(&b.log_file());
    b.complete("A", q.clone());
    b.wait(FILE_WAIT_MS - 1);
    assert_eq!(b.kept(), [], "not kept while it waits");
    assert_eq!(b.records(), [record_of(&before)]);
    drop(held);
    b.run();

    assert_eq!(b.kept(), [log_qso("A", &q)], "one QSOKept");
    b.wait(2 * FILE_WAIT_MS);
    assert_eq!(b.kept(), [log_qso("A", &q)], "and no other later");
    assert_eq!(b.log().not_logged_qsos(), []);
    for run in ["this run", "the next"] {
        assert_eq!(b.records(), [record_of(&before), record_of(&q)], "{run}");
        b.restart();
    }
}

/// The operator is told of a QSO that could not be written to the log, so that he can enter it by
/// hand, and the QSOs after it are logged as ever.
// Proves: TC-011-001
#[test]
fn completed_qso_whose_write_fails_is_named_as_not_logged_and_the_next_is_kept() {
    let (before, lost, next) = (qso(1), qso(2), qso(3));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    let held = open_in_another_program(&b.log_file());
    b.complete("A", lost.clone());
    // The lock lasts as long as the shack log waits at most.
    b.wait(FILE_WAIT_MS);
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    assert_eq!(b.records(), [record_of(&before)]);
    drop(held);
    b.wait(2 * FILE_WAIT_MS);
    assert_eq!(b.kept(), [], "no QSOKept");

    b.complete("A", next.clone());
    assert_eq!(b.kept(), [log_qso("A", &next)]);
    assert_eq!(b.log().not_logged_qsos(), [log_qso("A", &lost)]);
    for run in ["this run", "the next"] {
        assert_eq!(b.records(), [record_of(&before), record_of(&next)], "{run}");
        b.restart();
    }
}

/// Once everything handed over is carried out, the QSO is reported as kept once and stands once in
/// the log behind the one before it, in this run and the next.
#[track_caller]
fn assert_kept_once(b: &mut Bench, before: &CompletedQSO, q: &CompletedQSO) {
    b.wait(2 * FILE_WAIT_MS);
    assert_eq!(b.kept(), [log_qso("A", q)], "one QSOKept");
    for run in ["this run", "the next"] {
        assert_eq!(
            b.records(),
            [record_of(before), record_of(q)],
            "the QSO handed over twice stands once in the log, {run}"
        );
        b.restart();
    }
}

/// A QSO handed over a second time while the log is still locked by another program does not stand
/// twice in the operator's log.
// Proves: TC-011-001
#[test]
fn qso_handed_over_again_while_its_write_waits_is_kept_once_when_the_file_is_free() {
    let (before, q) = (qso(1), qso(2));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    let held = open_in_another_program(&b.log_file());
    b.complete("A", q.clone());
    b.wait(FILE_WAIT_MS / 2);
    b.complete("A", q.clone());
    assert_eq!(b.kept(), [], "inconclusive: the first write does not wait");
    drop(held);
    b.wait(2 * FILE_WAIT_MS);

    assert_eq!(b.log().not_logged_qsos(), [], "it is logged");
    assert_kept_once(&mut b, &before, &q);
}

/// A QSO handed over a second time while its first write still waits is not lost when that write
/// then fails: the second one brings it into the log.
// Proves: TC-011-001
#[test]
fn qso_handed_over_again_during_a_wait_that_then_fails_is_kept_once() {
    let (before, q) = (qso(1), qso(2));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    let held = open_in_another_program(&b.log_file());
    b.complete("A", q.clone());
    let until_again = FILE_WAIT_MS / 2;
    b.wait(until_again);
    assert_eq!(b.log().not_logged_qsos(), [], "the first write still waits");
    b.complete("A", q.clone());
    b.wait(FILE_WAIT_MS - until_again);
    let not_logged = b.log().not_logged_qsos().to_vec();
    assert_eq!(not_logged, [log_qso("A", &q)], "the first write has failed");
    drop(held);

    assert_kept_once(&mut b, &before, &q);
}

/// A QSO that could not be written gets into the log when it is handed over again later: that its
/// first write failed does not count as having it.
// Proves: TC-011-001
#[test]
fn qso_handed_over_again_after_its_write_failed_is_kept_once() {
    let (before, q) = (qso(1), qso(2));
    let mut b = Bench::keeping(std::slice::from_ref(&before));
    let held = open_in_another_program(&b.log_file());
    b.complete("A", q.clone());
    b.wait(FILE_WAIT_MS);
    let not_logged = b.log().not_logged_qsos().to_vec();
    assert_eq!(not_logged, [log_qso("A", &q)], "the first write has failed");
    drop(held);
    b.complete("A", q.clone());

    assert_kept_once(&mut b, &before, &q);
}
