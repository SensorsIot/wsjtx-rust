//! TC-039-043 "Auto leaves a station by the LeaveMode". Base run: Auto called the station, which
//! does not hear it and does not answer, and leaves it after leaveCalls unanswered calls for the
//! next one of the same list; the station left is in its retry pause.

use wsjt_rust_auto::{LeaveReason, WaitReason};
use wsjt_rust_settings::{AutoKeys, LeaveMode, SettingChange};

use crate::bench::*;

/// Auto has called HIS on his CQ; the start of that list.
fn called_him(b: &mut Bench) -> i64 {
    let start = b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    start
}

/// `n` rounds with this list at which Auto asks nothing.
#[track_caller]
fn nothing_for(b: &mut Bench, n: usize, list: &[Heard]) {
    for round in 1..=n {
        b.round(list.to_vec());
        assert_eq!(b.asked(), [], "round {round}");
    }
}

#[track_caller]
fn assert_left(b: &Bench, reason: LeaveReason) {
    let left = b.auto.left().expect("a station left");
    assert_eq!(left.other_callsign, HIS);
    assert_eq!(left.leave_reason, reason);
}

/// HIS is left with nobody else to call; the start of the list at which he is.
fn left_alone(b: &mut Bench) -> i64 {
    called_him(b);
    nothing_for(b, 2, &[]);
    let left_at = b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    left_at
}

// Proves: TC-039-043-P
#[test]
fn at_the_third_unanswered_call_he_is_left_for_the_next_of_the_same_list() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    assert_eq!(b.remaining(), 3);
    nothing_for(&mut b, 1, &[cq(HIS), cq(OTHER)]);
    assert_eq!(b.remaining(), 2);
    nothing_for(&mut b, 1, &[cq(HIS), cq(OTHER)]);
    assert_eq!(b.remaining(), 1);
    assert_eq!(b.auto.left(), None);
    let left_at = b.round(vec![cq(HIS), cq(OTHER)]);
    assert_eq!(b.asked(), [Asked::Halt, called(OTHER)]);
    assert_left(&b, LeaveReason::Repetitions);
    let [pause] = b.auto.retry_pauses() else {
        panic!("one retry pause");
    };
    assert_eq!(pause.other_callsign, HIS);
    assert_eq!(pause.end_ms, T0 + left_at + 10 * MINUTES);
}

// Factor: leaveCase=callsHeard
// Proves: TC-039-043-P
#[test]
fn while_he_hears_the_station_he_is_left_at_the_fifth() {
    let mut b = Bench::new(keys());
    b.psk(true);
    called_him(&mut b);
    assert_eq!(b.remaining(), 5);
    nothing_for(&mut b, 4, &[]);
    assert_eq!(b.remaining(), 1);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_left(&b, LeaveReason::Repetitions);
}

// Factor: leaveCase=callsHeardThenNot
// Proves: TC-039-043-P
#[test]
fn when_he_hears_the_station_no_longer_a_count_past_the_value_leaves_him() {
    let mut b = Bench::new(keys());
    b.psk(true);
    called_him(&mut b);
    nothing_for(&mut b, 3, &[]);
    b.psk(false);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt], "the fourth, with three calls");
    assert_left(&b, LeaveReason::Repetitions);
}

/// He is left when he is not decoded for two minutes.
fn until_logged() -> AutoKeys {
    AutoKeys {
        leave_mode: LeaveMode::UntilLogged,
        leave_calls: None,
        leave_calls_heard: None,
        gone_minutes: Some(2),
        ..keys()
    }
}

// Factor: leaveCase=untilLogged
// Proves: TC-039-043-P
#[test]
fn until_logged_he_is_left_two_minutes_after_his_newest_message() {
    let mut b = Bench::new(until_logged());
    let heard_at = called_him(&mut b);
    assert_eq!(b.remaining(), 2);
    nothing_for(&mut b, 2, &[]);
    assert_eq!(b.remaining(), 1, "one minute has passed");
    nothing_for(&mut b, 1, &[]);
    let left_at = b.round(vec![]);
    assert_eq!(left_at - heard_at, 2 * MINUTES);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_left(&b, LeaveReason::Gone);
}

// Factor: leaveCase=untilLogged; decoded then, and after his answer, from the requirement
// Proves: TC-039-043-P
#[test]
fn until_logged_each_message_of_his_begins_the_two_minutes_anew() {
    let mut b = Bench::new(until_logged());
    called_him(&mut b);
    nothing_for(&mut b, 3, &[]);
    nothing_for(&mut b, 1, &[cq(HIS)]);
    nothing_for(&mut b, 3, &[]);
    nothing_for(&mut b, 1, &[to_me("-12")]);
    nothing_for(&mut b, 3, &[]);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_left(&b, LeaveReason::Gone);
}

// Factor: leaveCase=contestCounting
// Proves: TC-039-043-P
#[test]
fn under_contest_he_is_left_at_the_change_point_after_the_last_change() {
    let mut b = Bench::new(contest_keys());
    called_him(&mut b);
    assert_eq!(b.remaining(), 2);
    for (moved_to, left) in [(1650.0, 1), (1600.0, 0)] {
        nothing_for(&mut b, 1, &[]);
        b.round(vec![]);
        assert_eq!(b.asked(), [Asked::TxOffset(moved_to)]);
        assert_eq!(b.remaining(), left);
    }
    nothing_for(&mut b, 1, &[]);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt], "the sixth unanswered call");
    assert_left(&b, LeaveReason::TxChangesUsed);
}

// Factor: leaveCase=contestStaying
// Proves: TC-039-043-P
#[test]
fn under_contest_he_stays_while_he_is_heard_hears_and_is_the_most_valuable() {
    let mut b = Bench::new(contest_keys());
    b.psk(true);
    called_him(&mut b);
    nothing_for(&mut b, 7, &[cq(OTHER).unranked(), cq(HIS), cq(THIRD)]);
    let count = b.auto.leave_count().expect("a leave count");
    assert!(count.staying);
    assert_eq!(count.remaining, 2);
    nothing_for(&mut b, 1, &[]);
    let count = b.auto.leave_count().expect("a leave count");
    assert!(!count.staying, "he is not decoded");
    b.round(vec![]);
    assert!(matches!(b.asked()[..], [Asked::TxOffset(_)]), "the second");
}

// Factor: leaveCase=contestStayingMoreValuable
// Proves: TC-039-043-P
#[test]
fn under_contest_a_more_valuable_station_makes_the_calls_count() {
    let mut b = Bench::new(contest_keys());
    b.psk(true);
    called_him(&mut b);
    let list = [cq(OTHER), cq(HIS)];
    for _ in 0..5 {
        b.round(list.to_vec());
        let count = b.auto.leave_count().expect("a leave count");
        assert!(!count.staying);
    }
    b.asked();
    b.round(list.to_vec());
    assert_eq!(b.asked(), [Asked::Halt, called(OTHER)]);
    assert_left(&b, LeaveReason::TxChangesUsed);
}

// Factor: leaveCase=contestWithoutRank
// Proves: TC-039-043-P
#[test]
fn without_a_rank_he_is_judged_by_the_message_he_was_called_on() {
    // (new multiplier, points) of his message when he was called and of the other station's now.
    for (his, others, staying) in [
        ((true, 1), (false, 5), true),
        ((false, 2), (false, 1), true),
        ((false, 1), (true, 1), false),
        ((false, 2), (false, 5), false),
    ] {
        let mut b = Bench::under(contest(CONTEST, contest_keys()));
        b.psk(true);
        b.list(vec![cq(HIS).worth(his.0, his.1)]);
        let other = cq(OTHER).worth(others.0, others.1);
        b.round(vec![other, cq(HIS).unranked()]);
        let count = b.auto.leave_count().expect("a leave count");
        assert_eq!(count.staying, staying, "{his:?} {others:?}");
    }
}

// Factor: leaveCase=contestMoveEveryZero
// Proves: TC-039-043-P
#[test]
fn with_a_value_of_zero_every_unanswered_call_is_a_change_point_without_a_move() {
    let mut b = Bench::new(AutoKeys {
        move_every_no_reports: 0,
        ..contest_keys()
    });
    called_him(&mut b);
    nothing_for(&mut b, 1, &[]);
    assert_eq!(b.remaining(), 1);
    nothing_for(&mut b, 1, &[]);
    assert_eq!(b.remaining(), 0);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_left(&b, LeaveReason::TxChangesUsed);
}

// Factor: leaveProgress=answerCame
// Proves: TC-039-043-P
#[test]
fn an_answer_of_his_also_a_repeated_one_puts_the_count_back() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    for _ in 0..2 {
        nothing_for(&mut b, 2, &[]);
        assert_eq!(b.remaining(), 1);
        nothing_for(&mut b, 1, &[to_me("-12")]);
        assert_eq!(b.remaining(), 3);
    }
    nothing_for(&mut b, 2, &[]);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
}

// Factor: leaveProgress=noProgress; lists that follow no transmission or are of the own parity
// Proves: TC-039-043-N
#[test]
fn a_list_after_a_period_without_a_transmission_counts_no_call() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    for _ in 0..4 {
        let start = b.next_of_his_parity();
        b.list_of(start, vec![], AS_EVER);
        b.own_list(vec![]);
    }
    assert_eq!(b.asked(), []);
    assert_eq!(b.remaining(), 3);
}

// Factor: leaveProgress=whileBusy
// Proves: TC-039-043-P
#[test]
fn while_he_is_busy_he_is_not_left() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    nothing_for(&mut b, 2, &[]);
    nothing_for(&mut b, 4, &[heard(standard(OTHER, HIS, "-10")).unranked()]);
    assert_eq!(b.remaining(), 1);
    assert_eq!(b.other().as_deref(), Some(HIS));
}

// Factor: leaveProgress=calledOnMessageAgain
// Proves: TC-039-043-P
#[test]
fn the_message_he_was_called_on_is_no_progress_when_he_repeats_it() {
    let mut b = Bench::new(keys());
    b.list(vec![to_me("FN42")]);
    assert_eq!(b.asked(), [Asked::Call("HB9BLA K1ABC FN42".into())]);
    assert_eq!(b.remaining(), 3);
    nothing_for(&mut b, 2, &[to_me("FN42")]);
    assert_eq!(b.remaining(), 1);
    b.round(vec![to_me("FN42")]);
    // Left, and in his retry pause his message that calls the station can be called again.
    assert_eq!(b.asked(), [Asked::Halt, answered(&to_me("FN42"))]);
    assert_left(&b, LeaveReason::Repetitions);
}

// Factor: origin=inProgressAtAutoStart
// Proves: TC-039-043-P
#[test]
fn for_a_qso_in_progress_at_the_start_the_count_begins_at_zero() {
    let in_progress = |q: &mut shack::Bench| {
        q.call(to_me("FN42").message);
        q.transmit();
        q.transmit();
    };
    let mut b = Bench::with(keys(), |_| {}, |_| {}, in_progress);
    assert_eq!(b.auto.leave_count(), None, "absent at Auto's start");
    nothing_for(&mut b, 1, &[]);
    // Present from the first list: one unanswered call, counted from 0.
    assert_eq!(b.remaining(), 2);
    nothing_for(&mut b, 1, &[]);
    nothing_for(&mut b, 1, &[to_me("FN42")]);
    assert_eq!(b.remaining(), 3, "Auto did not call him");
    nothing_for(&mut b, 2, &[]);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    // Until logged, the first list Auto takes stands for his newest message.
    let mut b = Bench::with(until_logged(), |_| {}, |_| {}, in_progress);
    let first = b.round(vec![]);
    nothing_for(&mut b, 3, &[]);
    let left_at = b.round(vec![]);
    assert_eq!(left_at - first, 2 * MINUTES);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_left(&b, LeaveReason::Gone);
}

// Factor: origin=notSendingAtAutoStart
// Proves: TC-039-043-P
#[test]
fn a_qso_that_sends_no_more_at_the_start_is_halted_at_the_first_list() {
    let mut b = Bench::with(
        keys(),
        |s| {
            s.settings.push(SettingChange::RepetitionLimit(1));
            // Else the start before Auto moves the Tx offset onto HIS signal, where OTHER is heard
            // too, and Auto asks for one clear of him before the call.
            s.settings[3] = SettingChange::HoldTx(true);
        },
        |_| {},
        |q| {
            q.call(cq(HIS).message);
            q.transmit();
            assert_eq!(q.text(), None, "at its repetition limit");
            assert!(q.active());
        },
    );
    assert_eq!(b.asked(), []);
    b.list(vec![cq(OTHER)]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_eq!(b.auto.retry_pauses(), []);
    b.list(vec![cq(OTHER)]);
    assert_eq!(b.asked(), [called(OTHER)]);
}

// Factor: origin=goesOnAtSelectionChange
// Proves: TC-039-043-P
#[test]
fn a_started_qso_that_goes_on_at_a_change_is_counted_anew() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    nothing_for(&mut b, 1, &[to_me("-12")]);
    nothing_for(&mut b, 2, &[]);
    b.select_contest(Some(contest(CONTEST, keys())));
    assert_eq!(b.asked(), []);
    nothing_for(&mut b, 2, &[]);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    // Until logged, his newest message before the change counts.
    let mut b = Bench::new(until_logged());
    called_him(&mut b);
    let answered_at = b.round(vec![to_me("-12")]);
    nothing_for(&mut b, 2, &[]);
    b.select_contest(Some(contest(CONTEST, until_logged())));
    nothing_for(&mut b, 1, &[]);
    let left_at = b.round(vec![]);
    assert_eq!(left_at - answered_at, 2 * MINUTES);
    assert_eq!(b.asked(), [Asked::Halt]);
}

// Factor: origin=calledAgainAfterLeaving
// Proves: TC-039-043-P
#[test]
fn called_again_after_a_leaving_he_is_counted_from_zero_though_the_qso_is_started() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    nothing_for(&mut b, 1, &[to_me("-12")]);
    nothing_for(&mut b, 2, &[]);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    let start = b.next_of_his_parity();
    b.list_of(start, vec![to_me("-12")], AS_EVER);
    assert_eq!(b.asked(), [answered(&to_me("-12"))]);
    let started = b.shack.borrow().qso.started();
    assert!(started, "inconclusive: the earlier QSO goes on");
    assert_eq!(b.remaining(), 3);
    // The message he was called on is no progress when he repeats it.
    nothing_for(&mut b, 2, &[to_me("-12")]);
    assert_eq!(b.remaining(), 1);
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_left(&b, LeaveReason::Repetitions);
}

// Factor: ending=receiveNotReady
// Proves: TC-039-043-P
#[test]
fn when_receive_turns_not_ready_the_qso_ends_at_once() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    b.set_receive_ready(false);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert!(!b.active());
    assert_eq!(b.auto.left(), None, "that is no leaving");
}

// Factor: ending=sendsNoMore
// Proves: TC-039-043-P
#[test]
fn a_qso_that_sends_no_more_ends_at_the_list_without_a_retry_pause() {
    // The real QSO cannot be made to show this while Auto is on: no limit halts its message then.
    let mut b = Bench::new(keys());
    called_him(&mut b);
    b.qso_sends_no_more();
    assert_eq!(b.asked(), []);
    b.list(vec![cq(OTHER)]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert_eq!(b.auto.retry_pauses(), []);
    b.list(vec![cq(OTHER)]);
    assert_eq!(b.asked(), [called(OTHER)], "from the next list");
}

// Factor: ending=bandBecomesUnknown
// Proves: TC-039-043-N
#[test]
fn an_unknown_band_ends_no_qso() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    b.values.borrow_mut().band = None;
    nothing_for(&mut b, 2, &[cq(OTHER)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
}

// Factor: ending=moreValuable
// Proves: TC-039-043-N
#[test]
fn a_more_valuable_station_does_not_end_the_qso() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    nothing_for(&mut b, 2, &[cq(THIRD), cq(OTHER), cq(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
}

// ---------------------------------------------------------------------------------------------
// A station that calls the station.

/// A fourth station beside HIS, OTHER and THIRD.
const FOURTH: &str = "DL1ABC";

/// "<shack's callsign> <callsign> FN42": a station that calls the station, with a rank.
fn caller(callsign: &str) -> Heard {
    heard(standard(OWN, callsign, "FN42"))
}

/// A station that calls the station whose callsign is a hash not resolved: its CallStation starts
/// nothing ('CL-010-01').
fn caller_unknown() -> Heard {
    heard(standard(OWN, "<...>", "FN42"))
}

/// The CallStation on this message.
fn answered(message: &Heard) -> Asked {
    Asked::Call(message.message.content.clone())
}

/// HIS is left for a station that calls the station at the list of `left_at`.
#[track_caller]
fn left_for_a_caller(b: &Bench, left_at: i64) {
    assert_left(b, LeaveReason::CallingStation);
    let [pause] = b.auto.retry_pauses() else {
        panic!("one retry pause");
    };
    assert_eq!(pause.other_callsign, HIS);
    assert_eq!(pause.end_ms, T0 + left_at + 10 * MINUTES);
}

/// Keys that leave by the LeaveMode alone.
fn by_leave_mode() -> AutoKeys {
    AutoKeys {
        leave_for_calling_stations: false,
        ..keys()
    }
}

// Factor: caller=callerInList
// Proves: TC-039-043-P
#[test]
fn a_station_that_calls_the_station_is_answered_and_the_silent_one_left_at_once() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    let left_at = b.round(vec![cq(HIS), caller(OTHER)]);
    assert_eq!(b.asked(), [Asked::Halt, answered(&caller(OTHER))]);
    left_for_a_caller(&b, left_at);
    assert_eq!(b.other().as_deref(), Some(OTHER));
}

// Factor: caller=callerInList; at the first list after the call, before any unanswered call
// Proves: TC-039-043-E
#[test]
fn a_caller_in_the_first_list_after_the_call_leaves_him_before_any_unanswered_call() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    let left_at = b.list(vec![caller(OTHER)]);
    assert_eq!(b.asked(), [Asked::Halt, answered(&caller(OTHER))]);
    left_for_a_caller(&b, left_at);
}

// Factor: caller=callerInList; a caller without a rank cannot be called (CL-039-05)
// Proves: TC-039-043-N
#[test]
fn a_caller_without_a_rank_leaves_nobody() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    nothing_for(&mut b, 2, &[caller(OTHER).unranked()]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.auto.left(), None);
}

// Factor: caller=keptCallerSignsOff
// Factor: caller=keptCallerSignsOff; his 73 too, from the requirement
// Proves: TC-039-043-P
#[test]
fn a_station_whose_unlogged_qso_is_kept_is_a_caller_with_its_rr73() {
    for tail in ["RR73", "73"] {
        let kept = |q: &mut shack::Bench| {
            q.call(standard(OWN, OTHER, "-12"));
            q.transmit();
            q.halt();
            assert_eq!(q.qso.kept_callsigns(), [OTHER], "inconclusive");
        };
        let mut b = Bench::with(keys(), |_| {}, |_| {}, kept);
        called_him(&mut b);
        let signs_off = heard(standard(OWN, OTHER, tail));
        let left_at = b.round(vec![cq(HIS), signs_off.clone()]);
        assert_eq!(b.asked(), [Asked::Halt, answered(&signs_off)], "{tail}");
        left_for_a_caller(&b, left_at);
        assert_eq!(b.other().as_deref(), Some(OTHER));
    }
}

// Factor: caller=noCaller; the 73 or RR73 of a station not kept does not call the station
// Proves: TC-039-043-N
#[test]
fn a_73_or_rr73_to_the_station_is_no_caller() {
    for tail in ["73", "RR73"] {
        let mut b = Bench::new(keys());
        called_him(&mut b);
        nothing_for(&mut b, 2, &[heard(standard(OWN, OTHER, tail))]);
        assert_eq!(b.other().as_deref(), Some(HIS), "{tail}");
        assert_eq!(b.auto.left(), None, "{tail}");
    }
}

// Factor: caller=callersInListOrder
// Proves: TC-039-043-P
#[test]
fn of_two_callers_the_first_in_the_list_is_answered_before_a_wanted_station() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    b.round(vec![cq(THIRD), caller(OTHER), caller(FOURTH)]);
    assert_eq!(b.asked(), [Asked::Halt, answered(&caller(OTHER))]);
    assert_left(&b, LeaveReason::CallingStation);
    assert_eq!(b.other().as_deref(), Some(OTHER));
}

// Factor: caller=firstCallerStartsNothing
// Proves: TC-039-043-P
#[test]
fn when_the_first_callers_call_starts_nothing_the_next_caller_is_answered() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    b.round(vec![cq(THIRD), caller_unknown(), caller(OTHER)]);
    assert_eq!(
        b.asked(),
        [
            Asked::Halt,
            answered(&caller_unknown()),
            answered(&caller(OTHER))
        ]
    );
    assert_left(&b, LeaveReason::CallingStation);
    assert_eq!(b.other().as_deref(), Some(OTHER));
}

// Factor: caller=firstCallerStartsNothing; with no caller left the list is taken as CL-039-05 takes it
// Proves: TC-039-043-P
#[test]
fn when_no_callers_call_starts_anything_the_list_is_taken_as_waiting() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    b.round(vec![cq(HIS), caller_unknown(), cq(THIRD)]);
    assert_eq!(
        b.asked(),
        [Asked::Halt, answered(&caller_unknown()), called(THIRD)],
        "HIS is in his pause, the caller left out"
    );
    assert_left(&b, LeaveReason::CallingStation);
    assert_eq!(b.other().as_deref(), Some(THIRD));
}

// Factor: caller=callerAtLeaveModeLeaving
// Proves: TC-039-043-P
#[test]
fn at_the_list_the_leave_mode_leaves_him_a_caller_makes_the_reason_calling_station() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    nothing_for(&mut b, 2, &[cq(OTHER)]);
    assert_eq!(b.remaining(), 1);
    let left_at = b.round(vec![cq(OTHER), caller(THIRD)]);
    assert_eq!(b.asked(), [Asked::Halt, answered(&caller(THIRD))]);
    left_for_a_caller(&b, left_at);
}

// Factor: caller=callerWhileBusy, leaveProgress=whileBusy
// Proves: TC-039-043-P
#[test]
fn a_busy_station_is_left_for_a_caller_all_the_same() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    let busy = heard(standard(OTHER, HIS, "-10")).unranked();
    nothing_for(&mut b, 1, std::slice::from_ref(&busy));
    let left_at = b.round(vec![busy, caller(THIRD)]);
    assert_eq!(b.asked(), [Asked::Halt, answered(&caller(THIRD))]);
    left_for_a_caller(&b, left_at);
}

// Factor: caller=callerAfterProgress, leaveProgress=answerCame
// Proves: TC-039-043-N
#[test]
fn after_his_answer_a_caller_does_not_end_the_qso() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    nothing_for(&mut b, 1, &[to_me("-12")]);
    nothing_for(&mut b, 2, &[caller(OTHER)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.auto.left(), None);
}

// Factor: caller=callerOnCalledMessage
// Proves: TC-039-043-N
#[test]
fn a_qso_started_on_his_call_of_the_station_is_not_left_for_a_caller() {
    let mut b = Bench::new(keys());
    b.list(vec![to_me("FN42")]);
    assert_eq!(b.asked(), [answered(&to_me("FN42"))]);
    nothing_for(&mut b, 1, &[caller(OTHER)]);
    nothing_for(&mut b, 1, &[to_me("FN42"), caller(OTHER)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.auto.left(), None);
}

// Factor: caller=callerAtAutoStart, origin=inProgressAtAutoStart
// Proves: TC-039-043-N
#[test]
fn a_qso_in_progress_at_autos_start_is_not_left_for_a_caller() {
    let mut b = Bench::with(
        keys(),
        |_| {},
        |_| {},
        |q| {
            q.call(cq(HIS).message);
            q.transmit();
        },
    );
    nothing_for(&mut b, 2, &[caller(OTHER)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.auto.left(), None);
}

// Factor: caller=callerInList, origin=goesOnAtSelectionChange; from the requirement
// Proves: TC-039-043-N
#[test]
fn a_qso_going_on_across_a_change_of_the_selection_is_not_left_for_a_caller() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    // Started (QSO::started): an own transmission and his answer are in the dialogue.
    nothing_for(&mut b, 1, &[to_me("-12")]);
    b.select_contest(Some(contest(CONTEST, keys())));
    assert_eq!(b.asked(), [], "a started QSO goes on");
    nothing_for(&mut b, 2, &[caller(OTHER)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.auto.left(), None);
}

// Factor: caller=callerWhileContextReason
// Proves: TC-039-043-N
#[test]
fn while_a_context_reason_applies_a_caller_does_not_end_the_qso() {
    let off_band = How {
        off_band: true,
        ..AS_EVER
    };
    let mut b = Bench::new(keys());
    called_him(&mut b);
    b.round_as(vec![caller(OTHER)], off_band);
    assert_eq!(b.asked(), []);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::OffBand));
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.auto.left(), None);
}

// Factor: forCallers=leaveByLeaveMode, caller=callerInList
// Proves: TC-039-043-N
#[test]
fn leaving_by_the_leave_mode_alone_a_caller_waits_for_the_next_pick() {
    let mut b = Bench::new(by_leave_mode());
    called_him(&mut b);
    let list = [caller(OTHER), cq(THIRD), cq(HIS)];
    nothing_for(&mut b, 2, &list);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.remaining(), 1);
    b.round(list.to_vec());
    assert_eq!(b.asked(), [Asked::Halt, answered(&caller(OTHER))]);
    assert_left(&b, LeaveReason::Repetitions);
}

// Factor: leaveList=noneInIt
// Proves: TC-039-043-P
#[test]
fn with_nobody_else_in_the_list_he_is_left_and_nobody_called() {
    let mut b = Bench::new(keys());
    called_him(&mut b);
    nothing_for(&mut b, 2, &[cq(HIS)]);
    b.round(vec![cq(HIS)]);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert!(!b.active());
    assert_left(&b, LeaveReason::Repetitions);
}

// Factor: retry=afterPause
// Proves: TC-039-043-P
#[test]
fn he_is_called_again_at_the_first_list_that_starts_at_the_end_of_his_pause() {
    let mut b = Bench::new(keys());
    let end = left_alone(&mut b) + 10 * MINUTES;
    b.list_of(end - 15_000, vec![cq(HIS)], AS_EVER);
    assert_eq!(b.asked(), [], "the list before it");
    b.list_of(end, vec![cq(HIS)], AS_EVER);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: retry=onOtherBand
// Proves: TC-039-043-P
#[test]
fn his_pause_holds_on_its_band_and_in_its_operating_mode_alone() {
    let mut b = Bench::new(keys());
    left_alone(&mut b);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), []);
    b.values.borrow_mut().band = Some("40m".into());
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    let mut b = Bench::new(keys());
    left_alone(&mut b);
    b.shack.borrow().values.borrow_mut().mode = Ft4;
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: retry=leftWithBandUnknown
// Proves: TC-039-043-P
#[test]
fn a_pause_of_an_unknown_band_holds_while_the_band_is_unknown() {
    let mut b = Bench::with(keys(), |_| {}, |v| v.band = None, |_| {});
    left_alone(&mut b);
    assert_eq!(b.auto.retry_pauses()[0].band, None);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), []);
    b.values.borrow_mut().band = Some(BAND.into());
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: retry=clearedByAutoStart
// Proves: TC-039-043-P
#[test]
fn after_a_start_of_auto_he_can_be_called_again() {
    let mut b = Bench::new(keys());
    left_alone(&mut b);
    b.off_and_on();
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: retry=clearedBySelectionChange
// Proves: TC-039-043-P
#[test]
fn after_a_change_of_the_selection_he_can_be_called_again() {
    let mut b = Bench::new(keys());
    left_alone(&mut b);
    b.select_contest(Some(contest(CONTEST, keys())));
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}
