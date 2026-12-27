//! TC-039-042 "Auto goes on or starts anew". Base run: Auto is switched on for the first time while
//! no QSO is active.

use wsjt_rust_auto::{LeaveReason, SettingsAttribute};
use wsjt_rust_settings::AutoKeys;

use crate::bench::*;

/// HIS is called and left, and no QSO is active.
fn left_him(b: &mut Bench) {
    b.list(vec![cq(HIS)]);
    for _ in 0..3 {
        b.round(vec![]);
    }
    let left = b.auto.left().expect("a station left");
    assert_eq!(left.other_callsign, HIS);
    assert_eq!(left.leave_reason, LeaveReason::Repetitions);
    assert!(!b.active());
    b.asked();
}

#[track_caller]
fn assert_memory_empty(b: &Bench) {
    assert_eq!(b.auto.left(), None);
    assert_eq!(b.auto.cq_pause_left(), None);
}

// Proves: TC-039-042
#[test]
fn auto_starts_with_an_empty_memory_and_asks_nothing() {
    let mut b = Bench::new(keys());
    assert_memory_empty(&b);
    assert_eq!(b.asked(), []);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Proves: TC-039-042
#[test]
fn auto_switched_off_and_on_again_has_forgotten_whom_it_left_and_its_cq_pause() {
    let mut b = Bench::new(cq_keys());
    left_him(&mut b);
    b.list(vec![]);
    b.list(vec![]);
    b.round(vec![]);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq, Asked::Halt], "inconclusive");
    assert!(b.auto.left().is_some(), "inconclusive");
    assert_eq!(b.auto.cq_pause_left(), Some(2), "inconclusive");
    b.off_and_on();
    assert_memory_empty(&b);
    b.list(vec![]);
    assert_eq!(b.asked(), []);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq], "after a CQ wait from 0");
}

/// The keys with which a station is left after this many unanswered calls.
fn leave_after(calls: i64) -> AutoKeys {
    AutoKeys {
        leave_calls: Some(calls),
        ..keys()
    }
}

/// After one unanswered call the keys of the selection change to two; the next list leaves him, and
/// the station left before stays named until then.
fn new_keys_count_from_the_next_list(b: &mut Bench, change: impl FnOnce(&mut Bench, AutoKeys)) {
    left_him(b);
    let left = b.auto.left().cloned();
    b.list(vec![cq(OTHER)]);
    b.round(vec![]);
    assert_eq!(b.asked(), [called(OTHER)]);
    change(b, leave_after(2));
    assert_eq!(b.auto.left().cloned(), left);
    assert_eq!(b.asked(), [], "the changed key itself does nothing");
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt], "the second unanswered call");
}

// Proves: TC-039-042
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

// Proves: TC-039-042
#[test]
fn a_qso_in_progress_started_or_not_stays_at_the_switching_on_and_auto_works_on_it() {
    // He counts as one that has answered, so nobody that calls the station takes his place.
    let calls = || heard(standard(OWN, OTHER, "FN42"));
    for started in [false, true] {
        let mut b = Bench::with(keys(), |_| {}, |_| {}, |q| with_a_qso(q, started));
        assert_memory_empty(&b);
        assert_eq!(b.asked(), [], "started: {started}");
        assert_eq!(b.other().as_deref(), Some(HIS), "started: {started}");
        for _ in 0..2 {
            b.round(vec![calls()]);
            assert_eq!(b.asked(), [], "started: {started}");
        }
        b.round(vec![calls()]);
        assert_eq!(b.asked(), [Asked::Halt], "started: {started}");
        b.list_again(vec![calls()]);
        let next = Asked::Call(calls().message.content);
        assert_eq!(b.asked(), [next], "started: {started}");
    }
}

// Factor: base; a CQ in progress, from the requirement
// Proves: TC-039-042-P
#[test]
fn a_cq_in_progress_stays_at_the_switching_on_and_auto_calls_from_it() {
    let mut b = Bench::with(cq_keys(), |_| {}, |_| {}, |q| q.start_cq());
    assert_eq!(b.asked(), []);
    assert!(b.active());
    assert_eq!(b.other(), None);
    b.round(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)], "from the CQ, without a HaltQSO");
}
