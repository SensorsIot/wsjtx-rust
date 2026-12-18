//! TC-011-001 'A completed QSO kept once' ('CL-010-04').
//!
//! Base run: identity newToLog, waiting noWait: station A's QSO hands over a CompletedQSO the
//! shack log does not hold, and the store takes it at once.

mod support;

use support::adif::*;
use support::*;
use wstx_settings::RunDirectory;
use wstx_shacklog::*;

const RETRY_MS: i64 = log_limits::RETRY_SECONDS * 1000;
const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;

fn told(b: &Bench, value: ShackLogValue) -> bool {
    b.readers.0.borrow().contains(&value)
}

/// Lets time pass until the shack log has given up or kept every record; the passed time it
/// took.
fn until_none_waits(b: &mut Bench) -> i64 {
    let from = b.passed.0.get();
    b.until(|log| !log.saving());
    b.passed.0.get() - from
}

// Proves: TC-011-001-P
#[test]
fn completed_qso_is_kept_once_and_reported_once_as_kept() {
    let mut b = Bench::started();
    b.readers.0.borrow_mut().clear();
    let q = qso(1);
    b.complete("A", q.clone());
    b.until(|log| !log.saving());

    assert_eq!(
        b.records(),
        [record_of(&q)],
        "the CompletedQSO and 'lotw_qsl_sent' N"
    );
    assert_eq!(b.kept(), [log_qso("A", &q)]);
    assert!(told(&b, ShackLogValue::Records));
    assert_eq!(b.log().blocked_qso(), None);
    assert!(b.log().given_up_qsos().is_empty());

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
fn completed_qso_whose_id_the_shack_log_holds_adds_nothing_and_gives_no_qso_kept() {
    let mut b = Bench::started();
    let q = qso(1);
    b.complete("A", q.clone());
    b.until(|log| !log.saving());
    b.restart();
    let kept_before = b.kept().len();

    let mut again = qso(2);
    again.app_wstxrust_contact_id = q.app_wstxrust_contact_id.clone();
    b.complete("B", again);
    b.until(|log| !log.saving());

    assert_eq!(b.records(), [record_of(&q)]);
    assert_eq!(b.kept().len(), kept_before);
}

// Factor: identity=delayed
// Proves: TC-011-001-P
#[test]
fn completed_qso_whose_id_a_delayed_record_has_adds_no_second_record() {
    let mut b = Bench::started();
    b.store.refuse_changes(true);
    let q = qso(1);
    b.complete("A", q.clone());
    b.run();
    assert!(b.log().saving(), "its keeping is delayed");
    b.complete("A", q.clone());
    b.store.refuse_changes(false);
    until_none_waits(&mut b);

    assert_eq!(b.records(), [record_of(&q)]);
    assert_eq!(b.kept(), [log_qso("A", &q)]);
}

// Factor: waiting=delayedThenKept
// Proves: TC-011-001-P
#[test]
fn delayed_record_is_named_blocked_while_it_waits_then_kept_once() {
    let mut b = Bench::started();
    b.readers.0.borrow_mut().clear();
    b.store.refuse_changes(true);
    let q = qso(1);
    b.complete("A", q.clone());
    b.wait(RUN_MS);

    assert!(b.log().saving());
    assert_eq!(b.log().blocked_qso(), Some(&log_qso("A", &q)));
    assert!(told(&b, ShackLogValue::Saving) && told(&b, ShackLogValue::BlockedQSO));
    assert!(b.kept().is_empty() && b.records().is_empty());

    b.store.refuse_changes(false);
    until_none_waits(&mut b);
    assert_eq!(b.kept(), [log_qso("A", &q)], "one QSOKept, after the delay");
    assert_eq!(b.records(), [record_of(&q)]);
    assert_eq!(b.log().blocked_qso(), None);
    assert!(b.log().given_up_qsos().is_empty());
}

// Factor: waiting=delayedThenGivenUp
// Proves: TC-011-001-P
#[test]
fn record_whose_tries_are_spent_is_given_up_and_not_in_the_shack_log() {
    let mut b = Bench::started();
    b.readers.0.borrow_mut().clear();
    b.store.refuse_changes(true);
    let q = qso(1);
    b.complete("A", q.clone());
    b.until_tries_spent(|b| !b.log().given_up_qsos().is_empty());

    assert!(!b.log().saving());
    assert_eq!(b.log().given_up_qsos(), [log_qso("A", &q)]);
    assert!(told(&b, ShackLogValue::GivenUpQSOs));
    assert_eq!(b.log().blocked_qso(), None);
    assert!(b.kept().is_empty(), "no QSOKept");
    assert!(b.records().is_empty());

    b.store.refuse_changes(false);
    b.restart();
    assert!(
        b.records().is_empty(),
        "a record given up is not in the shack log"
    );
}

// Factor: waiting=twoDelayedThenGivenUp
// Proves: TC-011-001-P
#[test]
fn records_delayed_together_are_given_up_together_the_older_first() {
    let mut b = Bench::started();
    b.store.refuse_changes(true);
    let (older, newer) = (qso(1), qso(2));
    b.complete("A", older.clone());
    b.wait(RUN_MS);
    // The newer one comes late in the tries of the older; the tries run together, from the
    // older's first refusal.
    b.wait(RETRY_MS * 2 / 3);
    b.complete("B", newer.clone());
    b.wait(RUN_MS);
    assert_eq!(b.log().blocked_qso(), Some(&log_qso("A", &older)));

    b.until_tries_spent(|b| !b.log().given_up_qsos().is_empty());
    assert_eq!(
        b.log().given_up_qsos(),
        [log_qso("A", &older), log_qso("B", &newer)],
        "both at once, in the order taken"
    );
    assert!(!b.log().saving());
    assert!(b.kept().is_empty());
}

// Factor: waiting=givenUpThenClosed
// Proves: TC-011-001-P
#[test]
fn record_given_up_goes_from_the_list_when_the_operator_closes_it() {
    // closedInShackUI is the same call: the ModuleAPI takes the close of both ports alike.
    let mut b = Bench::started();
    b.store.refuse_changes(true);
    let (first, second) = (qso(1), qso(2));
    b.complete("A", first.clone());
    b.complete("A", second.clone());
    until_none_waits(&mut b);
    b.readers.0.borrow_mut().clear();

    b.log().close_not_logged(CloseNotLogged {
        contact_id: first.app_wstxrust_contact_id.clone(),
    });
    assert_eq!(b.log().given_up_qsos(), [log_qso("A", &second)]);
    assert!(told(&b, ShackLogValue::GivenUpQSOs));
    b.log().close_not_logged(CloseNotLogged {
        contact_id: second.app_wstxrust_contact_id.clone(),
    });
    assert!(b.log().given_up_qsos().is_empty());
}

// Factor: waiting=givenUpAtOnce
// Proves: TC-011-001-P
#[test]
fn record_taken_in_a_run_whose_directory_is_missing_is_given_up_at_once() {
    let mut b = Bench::unstarted();
    let missing = b.folder.join("gone").to_string_lossy().into_owned();
    b.settings.0.borrow_mut().run_directory = RunDirectory {
        path: Some(missing),
        missing: true,
    };
    b.start_only();
    assert!(b.log().log_ready(), "ready when new returns");
    let q = qso(1);
    b.complete("A", q.clone());

    assert_eq!(
        b.log().given_up_qsos(),
        [log_qso("A", &q)],
        "in the same call"
    );
    assert!(!b.log().saving());
    assert!(b.kept().is_empty() && b.records().is_empty());
    assert_eq!(b.store.calls(), [], "no keeping is tried");
}

// Factor: waiting=givenUpAtOnce
// Proves: TC-011-001-E
#[test]
fn record_taken_in_a_run_whose_read_made_the_file_not_usable_is_given_up_at_once() {
    let mut b = Bench::started_not_as_kept(&[qso(1)]);
    let kept_before = b.kept().len();
    let q = qso(2);
    b.complete("A", q.clone());

    assert_eq!(
        b.log().given_up_qsos(),
        [log_qso("A", &q)],
        "in the same call"
    );
    assert!(!b.log().saving());
    b.wait(RETRY_MS + 2 * RUN_MS);
    assert_eq!(b.kept().len(), kept_before, "no QSOKept");
    assert_eq!(b.store.calls(), [], "no keeping is tried");
}

// Proves: TC-011-001-E
#[test]
fn record_delayed_twice_stays_blocked_throughout_then_gives_one_qso_kept() {
    let mut b = Bench::started();
    b.store.refuse_next_changes(2);
    let q = qso(1);
    b.complete("A", q.clone());
    while b.store.refusals() < 2 {
        assert_eq!(b.log().blocked_qso(), Some(&log_qso("A", &q)));
        assert!(b.kept().is_empty());
        b.wait(RUN_MS);
    }
    until_none_waits(&mut b);
    assert_eq!(b.kept(), [log_qso("A", &q)]);
    assert_eq!(b.records(), [record_of(&q)]);
}

// Proves: TC-011-001-E
#[test]
fn records_queued_behind_a_delay_are_kept_oldest_first_each_with_its_station() {
    let mut b = Bench::started();
    b.store.refuse_changes(true);
    let (first, second, third) = (qso(1), qso(2), qso(3));
    b.complete("A", first.clone());
    b.wait(RUN_MS);
    b.complete("C", second.clone());
    b.complete("B", third.clone());
    assert_eq!(b.log().blocked_qso(), Some(&log_qso("A", &first)));
    b.store.refuse_changes(false);
    until_none_waits(&mut b);

    assert_eq!(
        b.records(),
        [record_of(&first), record_of(&second), record_of(&third)]
    );
    assert_eq!(
        b.kept(),
        [
            log_qso("A", &first),
            log_qso("C", &second),
            log_qso("B", &third)
        ],
        "in the order kept, with the letter of the station whose QSO handed it"
    );
}

// Proves: TC-011-001-N
#[test]
fn close_of_a_record_given_up_lists_not_changes_nothing() {
    let mut b = Bench::started();
    b.store.refuse_changes(true);
    let q = qso(1);
    b.complete("A", q.clone());
    until_none_waits(&mut b);
    b.store.refuse_changes(false);

    b.log().close_not_logged(CloseNotLogged {
        contact_id: uuid(99),
    });
    assert_eq!(b.log().given_up_qsos(), [log_qso("A", &q)]);
    assert!(b.records().is_empty());
}
