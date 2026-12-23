//! TC-097-023 "The CQ pause counted and ended". Base run: a pause of 2 lists, each with nothing to
//! call, runs out.

use wsjt_rust_settings::AutoKeys;

use crate::bench::*;

/// Auto has ended its CQ after two CQs without an answer: the pause has begun.
fn in_the_pause(mut b: Bench) -> Bench {
    b.list(vec![]);
    b.list(vec![]);
    b.round(vec![]);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq, Asked::Halt]);
    b
}

/// The pause is over: the CQ wait of two lists brings the CQ.
#[track_caller]
fn the_cq_wait_follows(b: &mut Bench) {
    assert_eq!(b.auto.cq_pause_left(), None);
    b.list(vec![]);
    assert_eq!(b.asked(), []);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
}

// Proves: TC-097-023-P
#[test]
fn after_two_lists_of_pause_the_next_one_brings_the_cq() {
    let mut b = in_the_pause(Bench::new(cq_keys()));
    assert_eq!(b.auto.cq_pause_left(), Some(2));
    b.list(vec![]);
    assert_eq!(b.auto.cq_pause_left(), Some(1));
    b.list(vec![]);
    assert_eq!(
        b.auto.cq_pause_left(),
        None,
        "after the last list of the pause"
    );
    assert_eq!(b.asked(), []);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq], "the CQ wait does not add");
}

// Factor: pauseList=callable
// Proves: TC-097-023-P
#[test]
fn a_station_is_called_also_during_the_pause() {
    let mut b = in_the_pause(Bench::new(cq_keys()));
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: pauseList=reasonApplies
// Proves: TC-097-023-P
#[test]
fn a_list_under_a_reason_or_not_complete_does_not_count_for_the_pause() {
    let mut b = in_the_pause(Bench::new(cq_keys()));
    b.set_receive_ready(false);
    b.list(vec![]);
    b.set_receive_ready(true);
    assert_eq!(b.auto.cq_pause_left(), Some(2));
    let incomplete = How {
        complete: false,
        ..AS_EVER
    };
    let start = b.next_start();
    b.list_of(start, vec![], incomplete);
    assert_eq!(b.auto.cq_pause_left(), Some(2));
    b.list(vec![]);
    b.list(vec![]);
    assert_eq!(b.asked(), []);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
}

// Factor: pauseEnd=qsoStarted
// Proves: TC-097-023-P
#[test]
fn a_qso_ends_the_pause_and_the_cq_wait_follows_it() {
    let mut b = in_the_pause(Bench::new(cq_keys()));
    b.list(vec![cq(HIS)]);
    assert_eq!(b.auto.cq_pause_left(), None);
    b.operator_halts();
    b.asked();
    the_cq_wait_follows(&mut b);
}

// Factor: pauseEnd=autoStart
// Proves: TC-097-023-P
#[test]
fn a_start_of_auto_ends_the_pause() {
    let mut b = in_the_pause(Bench::new(cq_keys()));
    b.off_and_on();
    the_cq_wait_follows(&mut b);
}

// Factor: pauseEnd=selectionChanged
// Proves: TC-097-023-P
#[test]
fn a_change_of_the_selection_ends_the_pause() {
    let mut b = in_the_pause(Bench::new(cq_keys()));
    b.select_contest(Some(contest(CONTEST, cq_keys())));
    the_cq_wait_follows(&mut b);
}

// Factor: quietPeriods=0; from the requirement
// Proves: TC-097-023-N
#[test]
fn with_no_quiet_periods_there_is_no_pause() {
    let mut b = in_the_pause(Bench::new(AutoKeys {
        cq_quiet_periods: 0,
        ..cq_keys()
    }));
    assert_eq!(b.auto.cq_pause_left(), None);
    // The list at which the CQ ended is not the first of the CQ wait.
    b.list(vec![]);
    assert_eq!(b.asked(), [], "the first list of the CQ wait");
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq], "the second");
}
