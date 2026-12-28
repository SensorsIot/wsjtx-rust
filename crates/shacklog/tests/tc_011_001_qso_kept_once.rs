//! TC-011-001 'A completed QSO kept once' ('CL-010-04'): what the write of a CompletedQSO meets. The
//! log file is held by the test as another program would hold it.

#![cfg(windows)]

mod support;

use support::adif::*;
use support::*;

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
