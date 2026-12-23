//! TC-039-042 "Auto goes on or starts anew". Base run: Auto is switched on for the first time while
//! no QSO is active.

use wsjt_rust_auto::{LeaveReason, SettingsAttribute};
use wsjt_rust_settings::AutoKeys;

use crate::bench::*;

/// HIS is called and left; he is in his retry pause, and no QSO is active.
fn left_him(b: &mut Bench) {
    b.list(vec![cq(HIS)]);
    for _ in 0..3 {
        b.round(vec![]);
    }
    let left = b.auto.left().expect("a station left");
    assert_eq!(left.other_callsign, HIS);
    assert_eq!(left.leave_reason, LeaveReason::Repetitions);
    assert_eq!(b.auto.retry_pauses().len(), 1);
    assert!(!b.active());
    b.asked();
}

#[track_caller]
fn assert_memory_empty(b: &Bench) {
    assert_eq!(b.auto.retry_pauses(), []);
    assert_eq!(b.auto.left(), None);
    assert_eq!(b.auto.cq_pause_left(), None);
}

// Proves: TC-039-042-P
#[test]
fn auto_starts_with_an_empty_memory_and_asks_nothing() {
    let mut b = Bench::new(keys());
    assert_memory_empty(&b);
    assert_eq!(b.asked(), []);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: autoBefore=afterAnOff
// Proves: TC-039-042-P
#[test]
fn auto_switched_off_and_on_again_has_forgotten_whom_it_left() {
    let mut b = Bench::new(keys());
    left_him(&mut b);
    b.off_and_on();
    assert_memory_empty(&b);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: trigger=selectionChanged
// Proves: TC-039-042-P
#[test]
fn another_contest_or_none_starts_auto_anew() {
    for next in [Some(contest(OTHER_CONTEST, keys())), None] {
        let mut b = Bench::under(contest(CONTEST, keys()));
        left_him(&mut b);
        b.select_contest(next);
        assert_memory_empty(&b);
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), [called(HIS)]);
    }
}

/// The keys with which a station is left after this many unanswered calls.
fn leave_after(calls: i64) -> AutoKeys {
    AutoKeys {
        leave_calls: Some(calls),
        ..keys()
    }
}

/// After one unanswered call the keys of the selection change to two; the next list leaves him, and
/// the retry pause that was there stays.
fn new_keys_count_from_the_next_list(b: &mut Bench, change: impl FnOnce(&mut Bench, AutoKeys)) {
    left_him(b);
    let pauses = b.auto.retry_pauses().to_vec();
    b.list(vec![cq(OTHER)]);
    b.round(vec![]);
    assert_eq!(b.asked(), [called(OTHER)]);
    change(b, leave_after(2));
    assert_eq!(b.auto.retry_pauses(), pauses);
    assert_eq!(b.asked(), [], "the changed key itself does nothing");
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt], "the second unanswered call");
}

// Factor: trigger=keysChanged
// Proves: TC-039-042-P
#[test]
fn changed_keys_of_the_same_selection_count_from_the_next_list_and_clear_nothing() {
    let mut b = Bench::new(keys());
    new_keys_count_from_the_next_list(&mut b, Bench::change_keys);
    let mut b = Bench::under(contest(CONTEST, keys()));
    new_keys_count_from_the_next_list(&mut b, |b, keys| {
        b.settings(SettingsAttribute::SelectedContest, |v| {
            v.contest = Some(contest(CONTEST, keys));
        });
    });
}

/// The QSO with HIS before Auto is switched on; with one transmission and his report it is started.
fn with_a_qso(b: &mut shack::Bench, started: bool) {
    b.call(cq(HIS).message);
    b.transmit();
    if started {
        b.hear(to_me("-12").message);
    }
    assert_eq!(b.qso.started(), started);
}

// Factor: holding=notStarted
// Factor: trigger=selectionChanged, holding=notStarted; from the requirement
// Proves: TC-039-042-P
#[test]
fn a_qso_not_started_stays_at_the_switching_on_and_goes_at_a_change_of_the_selection() {
    let mut b = Bench::with(keys(), |_| {}, |_| {}, |q| with_a_qso(q, false));
    assert_eq!(b.asked(), []);
    assert_eq!(b.other().as_deref(), Some(HIS));
    b.select_contest(Some(contest(CONTEST, keys())));
    assert_eq!(b.asked(), [Asked::Halt]);
    assert!(!b.active());
    assert_memory_empty(&b);
}

// Factor: holding=startedQSO
// Factor: trigger=selectionChanged, holding=startedQSO; from the requirement
// Proves: TC-039-042-P
#[test]
fn a_started_qso_stays_at_both_and_its_count_begins_anew() {
    let mut b = Bench::with(keys(), |_| {}, |_| {}, |q| with_a_qso(q, true));
    assert_eq!(b.asked(), []);
    b.round(vec![]);
    assert_eq!(b.remaining(), 2);
    b.select_contest(Some(contest(CONTEST, keys())));
    assert_eq!(b.asked(), []);
    assert_eq!(b.other().as_deref(), Some(HIS));
    b.round(vec![]);
    assert_eq!(b.remaining(), 2, "one unanswered call since the change");
}

// Factor: trigger=selectionChanged, holding=noQSO; a CQ in progress, from the requirement
// Proves: TC-039-042-P
#[test]
fn a_cq_stays_at_the_switching_on_and_goes_at_a_change_of_the_selection() {
    let mut b = Bench::with(cq_keys(), |_| {}, |_| {}, |q| q.start_cq());
    assert_eq!(b.asked(), []);
    assert!(b.active());
    b.select_contest(Some(contest(CONTEST, cq_keys())));
    assert_eq!(b.asked(), [Asked::Halt]);
    assert!(!b.active());
}
