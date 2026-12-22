//! TC-039-045 "The CQ when idle, its count and the calls from it". Base run: Auto has started, two
//! lists bring nothing to call, Auto gives StartCQ, and the CQ goes on.

use wsjt_rust_auto::WaitReason;
use wsjt_rust_settings::SettingChange;

use crate::bench::*;

/// Two lists with nothing to call make the CQ, which has not yet been sent.
fn calling_cq() -> Bench {
    let mut b = Bench::new(cq_keys());
    empty_lists_until_cq(&mut b);
    b
}

/// The first list with nothing to call counts as the first, and the second brings the CQ.
#[track_caller]
fn empty_lists_until_cq(b: &mut Bench) {
    b.list(vec![]);
    assert_eq!(b.asked(), [], "the first list");
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq], "the second list");
    assert_cq(b);
}

#[track_caller]
fn assert_cq(b: &Bench) {
    assert!(b.active());
    assert_eq!(b.other(), None);
}

// Proves: TC-039-045-P
#[test]
fn after_two_lists_with_nothing_to_call_auto_transmits_cq() {
    let mut b = Bench::new(cq_keys());
    b.list(vec![]);
    assert_eq!(b.asked(), []);
    b.list(vec![cq(HIS).unranked()]);
    assert_eq!(b.asked(), [Asked::StartCq]);
    assert_cq(&b);
    b.round(vec![cq(HIS).unranked()]);
    assert_eq!(b.asked(), []);
    assert_cq(&b);
}

// Factor: cqWhenIdleOn=false
// Proves: TC-039-045-N
#[test]
fn with_cq_when_idle_off_auto_never_transmits_cq() {
    let mut b = Bench::new(keys());
    for _ in 0..5 {
        b.list(vec![]);
    }
    assert_eq!(b.asked(), []);
}

// Factor: cqOrigin=inProgressAtAutoStart
// Proves: TC-039-045-P
#[test]
fn the_calls_of_a_cq_in_progress_at_the_start_count_from_then() {
    let in_progress = |q: &mut shack::Bench| {
        q.start_cq();
        q.transmit();
        q.transmit();
    };
    let mut b = Bench::with(cq_keys(), |_| {}, |_| {}, in_progress);
    b.round(vec![]);
    assert_eq!(b.asked(), []);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
}

// Factor: cqOrigin=notSendingAtAutoStart
// Proves: TC-039-045-P
#[test]
fn a_cq_that_sends_no_more_at_the_start_ends_at_the_first_list() {
    let mut b = Bench::with(
        cq_keys(),
        |s| s.settings.push(SettingChange::RepetitionLimit(1)),
        |_| {},
        |q| {
            q.start_cq();
            q.transmit();
            assert_eq!(q.text(), None, "at its repetition limit");
            assert!(q.active());
        },
    );
    assert_eq!(b.asked(), []);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_eq!(b.auto.cq_pause_left(), None, "the CQ wait follows");
    // The list at which the CQ ended is not the first of the wait.
    b.list(vec![]);
    assert_eq!(b.asked(), [], "the first list after the end");
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq], "the second");
}

// Factor: countStart=afterCompletion
// Proves: TC-039-045-P
#[test]
fn after_a_completion_its_list_counts_as_the_first() {
    let mut b = Bench::new(cq_keys());
    b.list(vec![]);
    b.list(vec![to_me("R-12")]);
    b.asked();
    b.round(vec![to_me("73").unranked()]);
    assert_eq!(b.ends(), [true]);
    assert_eq!(b.asked(), []);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
}

// Factor: countStart=afterLeaving
// Proves: TC-039-045-P
#[test]
fn after_a_leaving_its_list_counts_as_the_first() {
    let mut b = Bench::new(cq_keys());
    b.list(vec![]);
    b.list(vec![cq(HIS)]);
    b.round(vec![]);
    b.round(vec![]);
    b.asked();
    b.round(vec![cq(HIS)]);
    assert_eq!(b.asked(), [Asked::Halt]);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [Asked::StartCq]);
}

// Factor: countStart=afterEndByAnother
// Proves: TC-039-045-P
#[test]
fn after_an_end_by_the_operator_a_list_with_the_station_left_out_counts_as_the_first() {
    let mut b = Bench::new(cq_keys());
    b.list(vec![]);
    b.list(vec![cq(HIS)]);
    b.operator_halts();
    b.asked();
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), []);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
}

// Factor: countStart=afterCQEnd
// Proves: TC-039-045-P
#[test]
fn after_the_operator_ends_the_cq_the_count_starts_anew() {
    let mut b = calling_cq();
    b.operator_halts();
    assert_eq!(b.auto.cq_pause_left(), None);
    empty_lists_until_cq(&mut b);
}

// Factor: countStart=afterSelectionChange
// Proves: TC-039-045-P
#[test]
fn after_a_change_of_the_selection_the_count_starts_anew() {
    let mut b = Bench::new(cq_keys());
    b.list(vec![]);
    b.select_contest(Some(contest(CONTEST, cq_keys())));
    empty_lists_until_cq(&mut b);
}

// Factor: waitList=callable
// Proves: TC-039-045-P
#[test]
fn a_list_with_a_station_to_call_brings_the_call_and_no_cq() {
    let mut b = Bench::new(cq_keys());
    b.list(vec![]);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: waitList=reasonApplies
// Proves: TC-039-045-P
#[test]
fn a_list_while_a_reason_applies_neither_counts_nor_clears_the_count() {
    let mut b = Bench::new(cq_keys());
    b.list(vec![]);
    b.set_receive_ready(false);
    b.list(vec![]);
    b.list(vec![]);
    assert_eq!(b.asked(), []);
    b.set_receive_ready(true);
    assert_eq!(b.asked(), []);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
}

// Factor: waitList=nothingCallable; a StartCQ that starts nothing, from the requirement
// Proves: TC-039-045-P
#[test]
fn a_start_cq_that_starts_no_cq_is_given_again_at_the_next_list() {
    let slice_live = |b: &Bench, live| b.shack.borrow().values.borrow_mut().slice_live = live;
    let mut b = Bench::new(cq_keys());
    slice_live(&b, false);
    b.list(vec![]);
    for _ in 0..2 {
        b.list(vec![]);
        assert_eq!(b.asked(), [Asked::StartCq]);
        assert!(!b.active());
    }
    slice_live(&b, true);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
    assert_cq(&b);
}

// Factor: duringCQ=callableOnOtherParity
// Proves: TC-039-045-P
#[test]
fn from_the_cq_the_first_station_is_called_without_a_halt() {
    let mut b = calling_cq();
    b.round(vec![cq(OTHER), to_me("FN42")]);
    assert_eq!(b.asked(), [called(OTHER)], "in the order of the list");
    assert_eq!(b.other().as_deref(), Some(OTHER));
    assert_eq!(b.ends(), [false; 0]);
}

// Factor: duringCQ=callableOnOwnParity
// Proves: TC-039-045-N
#[test]
fn a_list_of_the_own_parity_changes_nothing_in_the_cq() {
    let mut b = calling_cq();
    b.own_list(vec![cq(HIS)]);
    assert_eq!(b.asked(), []);
    assert_cq(&b);
}

// Factor: duringCQ=reasonComesUp
// Proves: TC-039-045-P
#[test]
fn a_reason_that_comes_up_ends_the_cq() {
    let mut b = calling_cq();
    b.set_receive_ready(false);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert!(!b.active());
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoReceive));
    assert_eq!(b.auto.cq_pause_left(), None);
}

// Factor: duringCQ=cqCallsReached
// Proves: TC-039-045-P
#[test]
fn after_two_cqs_without_an_answer_auto_ends_the_cq() {
    let mut b = calling_cq();
    let start = b.next_of_his_parity();
    b.list_of(start, vec![], AS_EVER);
    assert_eq!(b.asked(), [], "no transmission went before it");
    b.round(vec![]);
    assert_eq!(b.asked(), []);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert!(!b.active());
    assert_eq!(b.auto.cq_pause_left(), Some(2));
}
