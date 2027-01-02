//! Calls and replies from the operator's choice through the final transmission.

mod common;

use common::*;
use wsjt_rust_qso::unlogged_qso_limits::KEPT_MINUTES;
use wsjt_rust_qso::{
    CallStation, LeaveReason, LogHandover, MoveToFreeSlot, NoFreeSlot, QSOEnd, QSOEndCause,
    QSOEnded, QSOFinished, QSOStage, StartRefusal, StartRefused,
};
use wsjt_rust_ranking::RankingResultKind;
use wsjt_rust_receive::{FreeSlot, FreeSlotGridOffset, FreeSlotStatus};
use wsjt_rust_settings::{contest_table, AutoKeys, LeaveMode};

// A second CQ request and an unselected answer must not buy another transmission.
// Proves: TC-010-050
#[test]
fn cq_stops_at_the_last_start_without_waiting_for_a_list() {
    let mut b = Bench::with(|s| s.values.strategy.auto_keys.cq_calls = 2);
    b.start_cq();
    b.transmit();
    b.start_cq();
    b.hear(to_me("FN42"));
    let mut own = standard("CQ", OWN, "JN47");
    own.period_start_ms = T0 + 30_000;
    let refusal = b.start(|q| {
        q.call_station(CallStation {
            received_message: own,
            chosen_by_operator: true,
        })
    });
    assert_eq!(
        refusal,
        Some(StartRefused {
            reason: StartRefusal::StationNotCallable
        })
    );
    assert_eq!(b.text().as_deref(), Some("CQ HB9BLA JN47"));
    assert_eq!(b.other(), None);
    assert!(ends(&b.take()).is_empty());
    let last = b.transmit();
    b.assert_not_started();
    assert_eq!(
        ends(&b.take()),
        [QSOEnded {
            how_ended: QSOEnd::CqCallsMade,
            period_start_ms: Some(T0 + last),
        }]
    );
    b.hear(to_me("-12"));
    b.assert_not_started();
    assert!(b.log.borrow().records().is_empty());
}

fn list(b: &mut Bench, period: i64, complete: bool) {
    b.list(period, complete, Vec::new());
}

/// HIS CQ is decoded again in this period and stands first in its complete list.
fn he_calls_cq_and_stands_first(b: &mut Bench, period: i64) {
    b.to(period + b.period_ms());
    let cq = b.hear_now(his_cq(), period);
    let mut ranked = listed(&cq, T0 + period);
    ranked.rank = Some(1);
    ranked.result_kind = Some(RankingResultKind::Candidate);
    b.list(period, true, vec![ranked]);
}

fn unanswered(b: &mut Bench) {
    let sent = b.transmit();
    list(b, sent + b.period_ms(), true);
}

// A repeated list must not cost a call, and a reply must give the operator a fresh allowance.
// Proves: TC-010-050
#[test]
fn calls_count_once_and_progress_resets_the_limit() {
    let mut b = Bench::with(|s| {
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Calls;
        keys.leave_calls = Some(2);
    });
    b.call(his_cq());
    let first = b.transmit() + b.period_ms();
    list(&mut b, first, false);
    assert_eq!(b.qso.qso_counts().unwrap().unanswered_calls, 0);
    list(&mut b, first, true);
    list(&mut b, first, true);
    assert!(b.active(), "the same list cannot use both calls");
    assert_eq!(b.qso.qso_counts().unwrap().unanswered_calls, 1);
    let reply = b.transmit() + b.period_ms();
    b.hear_of(to_me("-12"), reply);
    assert_eq!(
        b.qso.qso_counts().unwrap().qso_stage,
        QSOStage::RunningQSO,
        "both have sent each other a message"
    );
    list(&mut b, reply, true);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 2);
    unanswered(&mut b);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 1);
    unanswered(&mut b);
    b.assert_not_started();
    assert_eq!(b.qso.left().unwrap().leave_reason, LeaveReason::Repetitions);
    assert_eq!(ends(&b.take())[0].how_ended, QSOEnd::GivenUp);
    assert!(b.log.borrow().records().is_empty());
}

// An OtherStation that hears us but never answers must not hold the shack in a contest: without the
// limit the transmitter calls it without end.
// Proves: TC-010-050
#[test]
fn a_silent_station_that_hears_us_and_stands_first_is_given_up_at_the_contest_limit() {
    let mut b = Bench::with(|s| {
        s.values.heard_by = Some(vec![HIS.into()]);
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Contest;
        // Each setting would end the calls at another one: the sixth, the fourth, the eighth.
        keys.move_every_psk_heard = 3;
        keys.move_every_psk_not_heard = 2;
        keys.move_every_no_psk_spots = 4;
        keys.tx_changes = Some(1);
    });
    b.call(his_cq());
    // The one change allowed comes after three calls, the change point that ends them after six.
    for call in 1..=5 {
        let his_period = b.transmit() + b.period_ms();
        he_calls_cq_and_stands_first(&mut b, his_period);
        next_call_is_ready(&b, &format!("call {call} of 6 is not the last"));
        assert_eq!(b.qso.left(), None, "call {call} of 6");
    }
    b.take();
    let his_period = b.transmit() + b.period_ms();
    he_calls_cq_and_stands_first(&mut b, his_period);
    b.assert_not_started();
    let left = b.qso.left().expect("given up after the sixth call");
    assert_eq!(left.leave_reason, LeaveReason::TxChangesUsed);
    assert_eq!(ends(&b.take())[0].how_ended, QSOEnd::GivenUp);

    let his_next_period = b.next_period(Even);
    he_calls_cq_and_stands_first(&mut b, his_next_period);
    b.assert_not_started();
}

// A contest must stop calling after the allowed change points even if the offset stays put.
// Proves: TC-010-050
#[test]
fn the_point_after_the_last_change_ends_the_call() {
    let mut b = Bench::with(|s| {
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Contest;
        keys.move_every_no_psk_spots = 2;
        keys.tx_changes = Some(1);
    });
    b.call(his_cq());
    unanswered(&mut b);
    assert_eq!(b.qso.qso_counts().unwrap().change_points, 0);
    unanswered(&mut b);
    assert_eq!(b.qso.qso_counts().unwrap().change_points, 1);
    unanswered(&mut b);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 0);
    unanswered(&mut b);
    b.assert_not_started();
    assert_eq!(
        b.qso.left().unwrap().leave_reason,
        LeaveReason::TxChangesUsed
    );
}

/// The QSO goes on without a message ready: what it has sent may have been its last call.
#[track_caller]
fn waits(b: &Bench, why: &str) {
    assert!(b.active(), "the QSO goes on: {why}");
    assert_eq!(b.text(), None, "{why}");
    assert!(b.qso.end_pending(), "{why}");
    let left = b.qso.leave_count();
    assert!(left.is_some(), "the calls left stay shown: {why}");
}

/// The next call is ready.
#[track_caller]
fn next_call_is_ready(b: &Bench, why: &str) {
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"), "{why}");
    assert!(!b.qso.end_pending(), "{why}");
}

/// The shack calls HIS, whom it leaves after this many UnansweredCalls.
fn calling_with_a_limit_of(calls: i64) -> Bench {
    let mut b = Bench::with(|s| {
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Calls;
        keys.leave_calls = Some(calls);
    });
    b.call(his_cq());
    b
}

// A message held back a call too early makes the next call start late or costs it; one still ready
// after the last call keys the transmitter for an OtherStation that is given up.
// Proves: TC-010-050
#[test]
fn the_next_call_stays_ready_after_every_unanswered_call_but_the_last() {
    for (leave_mode, last) in [(LeaveMode::Calls, 3), (LeaveMode::Contest, 4)] {
        let mut b = Bench::with(|s| {
            let keys = &mut s.values.strategy.auto_keys;
            keys.leave_mode = leave_mode;
            keys.leave_calls = Some(3);
            // The second change point ends the calls, one for every two of them.
            keys.move_every_no_psk_spots = 2;
            keys.tx_changes = Some(1);
        });
        b.call(his_cq());
        for call in 1..last {
            let his_period = b.transmit() + b.period_ms();
            let why = format!("{leave_mode:?}, call {call} of {last}");
            next_call_is_ready(&b, &why);
            list(&mut b, his_period, true);
            next_call_is_ready(&b, &why);
        }
        let his_period = b.transmit() + b.period_ms();
        waits(&b, &format!("{leave_mode:?}, the last call"));
        list(&mut b, his_period, true);
        b.assert_not_started();
    }
}

// On a full band the list of a period can come during the next call. Counted only then, the call on
// the air is the last one, and a whole further call would go to an OtherStation given up.
// Proves: TC-010-050
#[test]
fn a_list_that_comes_during_the_last_call_withdraws_the_message_before_the_next_own_period() {
    let mut b = calling_with_a_limit_of(3);
    unanswered(&mut b);
    let after_the_second = b.transmit() + b.period_ms();
    let after_the_last = b.transmit() + b.period_ms();
    next_call_is_ready(
        &b,
        "one unanswered call is counted at the start of the third",
    );
    list(&mut b, after_the_second, true);
    assert_eq!(b.qso.qso_counts().unwrap().unanswered_calls, 2);
    waits(&b, "the late list makes the call on the air the last one");
    b.to(after_the_last + b.period_ms());
    waits(&b, "the next own period begins before his list is there");
    list(&mut b, after_the_last, true);
    b.assert_not_started();
    assert_eq!(b.qso.left().unwrap().leave_reason, LeaveReason::Repetitions);
}

// A period can be decoded only in part or not at all. That is no reason to give the OtherStation
// up, and without a message to send the shack would stay silent without end.
// Proves: TC-010-050
#[test]
fn after_the_last_call_an_incomplete_list_or_the_next_one_after_a_missing_list_lets_the_calls_go_on(
) {
    let mut b = calling_with_a_limit_of(2);
    unanswered(&mut b);
    let his_period = b.transmit() + b.period_ms();
    waits(&b, "the last call");
    list(&mut b, his_period, false);
    next_call_is_ready(&b, "the list of his period is incomplete");

    let sent = b.transmit();
    waits(&b, "the last call again");
    list(&mut b, sent, true);
    waits(
        &b,
        "the list of the period of the call itself says nothing of him",
    );
    // That of his period is missing, and the shack is silent in its own period after it.
    let own = sent + 2 * b.period_ms();
    b.to(own + b.period_ms() - 1);
    waits(&b, "no later list is there");
    list(&mut b, own, true);
    next_call_is_ready(&b, "the list of a later period");

    unanswered(&mut b);
    b.assert_not_started();
}

/// "HB9BLA W9XYZ ...", a message of the third OtherStation to the shack.
fn other_to_me(tail: &str) -> wsjt_rust_bandpicture::DecodedMessage {
    standard(OWN, OTHER, tail)
}

/// The third OtherStation waits with this message.
fn waits_with(tail: &str) -> [(String, String); 1] {
    [(OTHER.into(), format!("{OWN} {OTHER} {tail}"))]
}

// With Auto on another caller can take his place after any call he has not answered. A message left
// ready would key the transmitter for an OtherStation while Auto calls another one.
// Proves: TC-010-050
#[test]
fn with_auto_on_the_message_is_withheld_after_every_call_until_the_list_of_his_period() {
    let mut b = Bench::with(|s| {
        s.values.auto_on = true;
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Calls;
        keys.leave_calls = Some(9);
    });
    b.call(his_cq());
    for complete in [true, false] {
        next_call_is_ready(&b, "before the call");
        let his_period = b.transmit() + b.period_ms();
        waits(&b, "a caller can take his place");
        list(&mut b, his_period, complete);
    }
    next_call_is_ready(&b, "nobody took his place");
    b.transmit();
    b.hear(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"), "at once");
    assert!(!b.qso.end_pending());
}

// Auto leaves an OtherStation by this value alone: told too early, he is left before he could
// answer, and told for another report value, an OtherStation that only repeats is called without
// end.
// Proves: TC-010-050
#[test]
fn nothing_new_is_judged_after_a_call_and_another_report_value_is_nothing_new() {
    let nothing_new = |b: &Bench| b.qso.qso_counts().is_some_and(|c| c.nothing_new);
    let unanswered = |b: &Bench| b.qso.qso_counts().map(|c| c.unanswered_calls);
    let mut b = calling_with_a_limit_of(9);
    let before = b.next_period(Even);
    list(&mut b, before, true);
    assert!(!nothing_new(&b), "nothing has been sent to him yet");
    let his_period = b.transmit() + b.period_ms();
    assert!(!nothing_new(&b), "his period is still to come");
    list(&mut b, his_period, true);
    assert!(nothing_new(&b), "silence");

    let his_period = b.transmit() + b.period_ms();
    b.hear_of(to_me("-12"), his_period);
    list(&mut b, his_period, true);
    assert!(!nothing_new(&b), "his report");
    assert_eq!(unanswered(&b), Some(0));
    for (n, tail) in ["-12", "-15", "-09"].into_iter().enumerate() {
        let his_period = b.transmit() + b.period_ms();
        b.hear_of(to_me(tail), his_period);
        list(&mut b, his_period, true);
        assert!(nothing_new(&b), "{tail}: the same step");
        assert_eq!(unanswered(&b), Some(n as i64 + 1), "{tail}");
    }
}

// Who repeats must not begin at zero each time another is worked in between, or he is answered
// without end; the operator who chooses him again wants all his calls.
// Proves: TC-010-050
#[test]
fn the_count_goes_on_after_another_was_worked_and_begins_anew_as_the_operator_chooses_him() {
    for (chosen_by_operator, remaining) in [(false, 1), (true, 3)] {
        let mut b = Bench::with(|s| {
            let keys = &mut s.values.strategy.auto_keys;
            keys.leave_mode = LeaveMode::Calls;
            keys.leave_calls = Some(3);
        });
        b.call(to_me("FN42"));
        for _ in 0..2 {
            let his_period = b.transmit() + b.period_ms();
            b.hear_of(to_me("FN42"), his_period);
            list(&mut b, his_period, true);
        }
        assert_eq!(b.qso.leave_count().unwrap().remaining, 1);

        b.call(standard("CQ", OTHER, "EN37"));
        assert_eq!(b.qso.leave_count().unwrap().remaining, 3, "the third one");
        unanswered(&mut b);
        assert_eq!(b.call_waiting(HIS, chosen_by_operator), None);
        assert_eq!(
            b.qso.leave_count().unwrap().remaining,
            remaining,
            "chosen by the operator: {chosen_by_operator}"
        );
    }
}

/// The operator selects another operating strategy, of this name and with these AutoKeys.
fn selects(b: &mut Bench, name: &str, change: impl FnOnce(&mut AutoKeys)) {
    {
        let strategy = &mut b.values.borrow_mut().strategy;
        assert_ne!(strategy.name, name, "inconclusive: another strategy");
        strategy.name = name.into();
        change(&mut strategy.auto_keys);
    }
    b.run();
}

/// He is left after this many UnansweredCalls.
fn by_calls(calls: i64) -> impl FnOnce(&mut AutoKeys) {
    move |keys| {
        keys.leave_mode = LeaveMode::Calls;
        keys.leave_calls = Some(calls);
    }
}

/// The sixth call under a limit of ten is on the air, and the operator selects a strategy with a limit
/// of four; the start of his next period.
#[track_caller]
fn the_limit_is_passed_during_the_sixth_call() -> (Bench, i64) {
    let mut b = calling_with_a_limit_of(10);
    for _ in 0..5 {
        unanswered(&mut b);
    }
    let his_period = b.transmit() + b.period_ms();
    next_call_is_ready(&b, "the sixth of ten calls is not the last");
    b.take();
    selects(&mut b, "Four calls", by_calls(4));
    waits(&b, "six calls are made, and four are allowed now");
    (b, his_period)
}

// Else the radio is keyed once more for an OtherStation that is given up.
// Proves: TC-010-050
#[test]
fn a_lower_limit_selected_when_it_is_passed_already_gives_a_silent_station_up_without_another_call()
{
    let (mut b, his_period) = the_limit_is_passed_during_the_sixth_call();
    b.to(his_period + b.period_ms());
    waits(&b, "only the list of his period gives him up");
    list(&mut b, his_period, true);
    b.assert_not_started();
    assert_eq!(b.qso.left().unwrap().leave_reason, LeaveReason::Repetitions);
    let calls = b.take();
    assert_eq!(ends(&calls)[0].how_ended, QSOEnd::GivenUp);
    let is_ready = |call: &Call| matches!(call, Call::Message(Some(_), ..));
    assert!(
        !calls.iter().any(is_ready),
        "no seventh call is given to transmit: {calls:?}"
    );
}

// Else an OtherStation that has just answered is dropped, and the QSO with him is lost.
// Proves: TC-010-050
#[test]
fn a_station_that_answers_as_a_lower_limit_is_passed_already_is_kept_and_gets_all_its_calls() {
    let (mut b, his_period) = the_limit_is_passed_during_the_sixth_call();
    b.hear_of(to_me("-12"), his_period);
    list(&mut b, his_period, true);
    assert_eq!(b.qso.left(), None, "he has answered");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    assert_eq!(b.qso.leave_count().unwrap().remaining, 4, "counted anew");
    unanswered(&mut b);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 3);
}

// Else a limit selected by mistake costs the operator the OtherStation, or the next call starts
// late.
// Proves: TC-010-050
#[test]
fn the_higher_limit_selected_again_before_the_list_gives_the_next_call_back_at_once() {
    let (mut b, his_period) = the_limit_is_passed_during_the_sixth_call();
    selects(&mut b, "Ten calls", by_calls(10));
    next_call_is_ready(&b, "at once, before the list");
    list(&mut b, his_period, true);
    next_call_is_ready(&b, "six of ten calls are made");
    assert_eq!(b.qso.left(), None);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 4);
}

// Else an OtherStation is called too long or left too early after a change between a strategy that
// counts the calls and one that counts the changes of Tx.
// Proves: TC-010-050
#[test]
fn the_calls_made_count_in_the_way_of_the_other_leave_mode_selected_during_them() {
    /// A change point for every two calls; the fourth, after eight calls, ends them.
    fn by_contest(keys: &mut AutoKeys) {
        keys.leave_mode = LeaveMode::Contest;
        keys.move_every_no_psk_spots = 2;
        keys.tx_changes = Some(3);
    }
    for (selected, remaining, last, leave_reason) in [
        (LeaveMode::Contest, 1, 8, LeaveReason::TxChangesUsed),
        (LeaveMode::Calls, 2, 7, LeaveReason::Repetitions),
    ] {
        let mut b = Bench::with(|s| {
            let keys = &mut s.values.strategy.auto_keys;
            match selected {
                LeaveMode::Contest => by_calls(20)(keys),
                LeaveMode::Calls => by_contest(keys),
            }
        });
        b.call(his_cq());
        for _ in 0..5 {
            unanswered(&mut b);
        }
        match selected {
            LeaveMode::Contest => selects(&mut b, "The other", by_contest),
            LeaveMode::Calls => selects(&mut b, "The other", by_calls(7)),
        }
        assert_eq!(
            b.qso.leave_count().unwrap().remaining,
            remaining,
            "after five calls, {selected:?} selected"
        );
        for call in 6..last {
            let his_period = b.transmit() + b.period_ms();
            list(&mut b, his_period, true);
            let why = format!("{selected:?} selected, call {call} of {last}");
            next_call_is_ready(&b, &why);
        }
        let his_period = b.transmit() + b.period_ms();
        waits(&b, &format!("{selected:?} selected, the last call"));
        list(&mut b, his_period, true);
        b.assert_not_started();
        assert_eq!(b.qso.left().unwrap().leave_reason, leave_reason);
    }
}

// A contest gives our report another text. Taken for something new, that text would buy an
// OtherStation that does not answer all its calls again.
// Proves: TC-010-050
#[test]
fn a_contest_that_alters_our_repeated_report_does_not_begin_the_count_anew() {
    let mut b = Bench::with(|s| by_calls(9)(&mut s.values.strategy.auto_keys));
    b.call(to_me("FN42"));
    for _ in 0..2 {
        unanswered(&mut b);
    }
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA -07"));

    let mut contest = contest_table().swap_remove(0);
    contest.contest_special_activity = Activity::Rtty;
    by_calls(4)(&mut contest.auto_keys);
    b.values.borrow_mut().contest = Some(contest);
    b.set_qso_exchange(Some("#"));
    b.set_activity(Activity::Rtty);
    let altered = Some("K1ABC HB9BLA 549 0001");
    assert_eq!(b.text().as_deref(), altered);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 2);

    unanswered(&mut b);
    assert_eq!(b.text().as_deref(), altered);
    assert_eq!(
        b.qso.leave_count().unwrap().remaining,
        1,
        "three of four calls are made, one with the altered text"
    );
    unanswered(&mut b);
    b.assert_not_started();
    assert_eq!(b.qso.left().unwrap().leave_reason, LeaveReason::Repetitions);
}

// Else who only repeats is answered without end, as often as the operator selects another strategy
// while somebody else is worked.
// Proves: TC-010-050
#[test]
fn the_count_of_an_interrupted_station_goes_on_after_another_strategy_was_selected() {
    let mut b = Bench::with(|s| by_calls(3)(&mut s.values.strategy.auto_keys));
    b.call(to_me("FN42"));
    let repeats = |b: &mut Bench| {
        let his_period = b.transmit() + b.period_ms();
        b.hear_of(to_me("FN42"), his_period);
        list(b, his_period, true);
    };
    for _ in 0..2 {
        repeats(&mut b);
    }
    b.call(standard("CQ", OTHER, "EN37"));
    selects(&mut b, "Five calls", by_calls(5));
    unanswered(&mut b);

    assert_eq!(b.call_waiting(HIS, false), None);
    for remaining in [3, 2, 1] {
        assert_eq!(b.other().as_deref(), Some(HIS));
        assert_eq!(b.qso.leave_count().unwrap().remaining, remaining);
        repeats(&mut b);
    }
    b.assert_not_started();
    assert_eq!(b.qso.left().unwrap().leave_reason, LeaveReason::Repetitions);
}

// An OtherStation that never hears our RR73 repeats without end. It gets its RR73 up to the limit
// and must then leave the top, or nobody else is worked; its QSO stays in the log, once.
// Proves: TC-010-050
#[test]
fn who_repeats_after_his_logged_qso_is_given_up_at_the_limit_and_nothing_ends_for_it() {
    let mut b = Bench::with(|s| {
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Calls;
        keys.leave_calls = Some(3);
    });
    b.call(to_me("R-12"));
    for call in 1..=3 {
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RR73"), "{call}");
        let his_period = b.transmit() + b.period_ms();
        let ends = b.finished.borrow().len();
        b.hear_of(to_me("R-12").snr(-20 + call), his_period);
        if call < 3 {
            assert_eq!(b.waiting().len(), 1, "his repeat {call} needs an answer");
            assert_eq!(b.call_waiting(HIS, false), None);
        } else {
            assert_eq!(b.waiting(), [], "given up with the period, before its list");
            assert_eq!(b.finished.borrow().len(), ends);
            assert!(b.qso.left().is_none());
        }
    }
    b.assert_not_started();
    let calls = b.take();
    assert_eq!(completed(&calls).len(), 1);
    assert!(!calls.iter().any(|c| matches!(c, Call::InLogAlready(_))));
    assert_eq!(b.log.borrow().records().len(), 1);
}

// Working the LoggedLast OtherStation again must notify the controls without duplicating the
// record.
// Proves: TC-010-051
#[test]
fn a_second_completion_on_the_same_band_and_mode_goes_to_the_controls() {
    let mut b = Bench::ft4();
    b.call(to_me("R-12"));
    b.transmit();
    assert_eq!(completed(&b.take()).len(), 1);
    assert_eq!(b.log.borrow().records().len(), 1);

    b.call(his_cq());
    assert!(b.active());
    b.transmit();
    b.hear(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    b.transmit();
    b.hear(to_me("RR73"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"));
    b.transmit();
    b.assert_not_started();
    let calls = b.take();
    assert_eq!(ended(&calls), [true]);
    assert!(completed(&calls).is_empty());
    let notified: Vec<_> = calls
        .iter()
        .filter_map(|call| match call {
            Call::InLogAlready(item) => Some(item.other_callsign.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(notified, [HIS]);
    assert_eq!(b.log.borrow().records().len(), 1);
}

// A resumed contest QSO must retain both exchanges without spending a second serial.
// Proves: TC-010-051
#[test]
fn a_resumed_roundup_qso_keeps_the_sent_serial_in_the_record() {
    let mut b = Bench::exchanging(Activity::Rtty, "#");
    b.call(his_cq());
    b.transmit();
    assert_eq!(serials(&b.take()), [1]);
    b.halt();
    assert!(b.log.borrow().records().is_empty());
    b.call(rtty(OWN, HIS, false, 579, "0013"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R 549 0001"));
    b.transmit();
    assert!(serials(&b.take()).is_empty());
    b.hear(to_me("RR73"));
    let records = completed(&b.take());
    assert_eq!(records.len(), 1);
    b.transmit();
    assert_eq!(completed(&b.take()), []);
    let q = &records[0];
    assert_eq!(q.stx.as_deref(), Some("0001"));
    assert_eq!(q.srx.as_deref(), Some("0013"));
    assert_eq!(q.stx_string.as_deref(), Some("549 0001"));
    assert_eq!(q.srx_string.as_deref(), Some("579 0013"));
    assert_eq!(b.log.borrow().records().len(), 1);
}

// A late RR73 completes an interrupted QSO with the reports of that QSO until its last millisecond.
// Later the reports are gone: he gets ours again, and a record without them must not be written.
// Proves: TC-010-051
#[test]
fn a_late_acknowledgement_recovers_only_an_unexpired_report() {
    let kept_ms = KEPT_MINUTES * 60_000;
    for (delay, answer, logged) in [(kept_ms, "73", 1), (kept_ms + 1, "-07", 0)] {
        let mut b = Bench::in_state(State::RogerSignalReport);
        b.transmit();
        b.halt();
        let end = b.now();
        b.to(end + delay);
        b.call_of(to_me("RR73"), b.next_period(Even) - 2 * b.period_ms());
        let answer = format!("K1ABC HB9BLA {answer}");
        assert_eq!(b.text(), Some(answer), "{delay} ms");
        let records = completed(&b.take());
        assert_eq!(records.len(), logged, "{delay} ms");
        for record in records {
            assert_eq!(record.rst_sent.as_deref(), Some("-07"));
            assert_eq!(record.rst_rcvd.as_deref(), Some("-12"));
        }
    }
}

// An RR73 heard while another OtherStation is worked, or none, completes the interrupted QSO at
// once and must not touch the one in progress; else a finished QSO is lost.
// Proves: TC-010-051
#[test]
fn an_rr73_for_an_interrupted_qso_logs_it_as_it_is_heard_while_another_or_nobody_is_worked() {
    for another in [true, false] {
        let mut b = Bench::in_state(State::RogerSignalReport);
        b.transmit();
        if another {
            b.call(standard("CQ", OTHER, "EN37"));
            b.transmit();
        } else {
            b.halt();
        }
        b.take();
        b.finished.borrow_mut().clear();
        let (text, other) = (b.text(), b.other());

        b.hear(to_me("RR73"));
        let calls = b.take();
        let [record] = &completed(&calls)[..] else {
            panic!("one record, another worked: {another}: {calls:?}");
        };
        assert_eq!(record.call, HIS);
        assert_eq!(record.rst_sent.as_deref(), Some("-07"));
        assert_eq!(record.rst_rcvd.as_deref(), Some("-12"));
        assert_eq!((b.text(), b.other()), (text, other), "what runs goes on");
        assert_eq!(ended(&calls), [false; 0]);
        assert_eq!(
            *b.finished.borrow(),
            [QSOFinished {
                other_callsign: Some(HIS.into()),
                end_cause: QSOEndCause::Completed,
                leave_reason: None,
                log_handover: Some(LogHandover::HandedOver),
            }]
        );
        let waits = (HIS.to_string(), format!("{OWN} {HIS} RR73"));
        assert_eq!(b.waiting(), [waits], "he still gets his 73");
        assert_eq!(b.call_waiting(HIS, false), None);
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"));
        b.transmit();
        assert_eq!(completed(&b.take()), []);
    }
}

// Whoever called must stay on the list until he has his answer or has gone, however long it takes,
// and must not stay on it after that.
// Proves: TC-010-051
#[test]
fn a_caller_waits_until_he_is_answered_or_goes_away_or_the_band_or_mode_changes() {
    type Leaves = fn(&mut Bench);
    let leaves: [(&str, Leaves); 5] = [
        ("he is answered", |b| {
            assert_eq!(b.call_waiting(OTHER, false), None);
            assert_eq!(b.text().as_deref(), Some("W9XYZ HB9BLA R-07"));
            b.transmit();
            b.call(his_cq());
        }),
        ("he sends 73", |b| b.hear(other_to_me("73"))),
        ("he answers another OtherStation", |b| {
            b.hear(standard("DL1AA", OTHER, "-10"))
        }),
        ("the band changes", |b| {
            b.values.borrow_mut().dial_hz = 7_074_000.0;
            b.run();
        }),
        ("the mode changes", |b| {
            b.values.borrow_mut().mode = Ft4;
            b.run();
        }),
    ];
    for (why, leaves) in leaves {
        let mut b = Bench::new();
        b.hear(other_to_me("EN37"));
        assert_eq!(b.waiting(), waits_with("EN37"));
        b.to(b.now() + 2 * KEPT_MINUTES * 60_000);
        assert_eq!(b.waiting(), waits_with("EN37"), "without a limit by time");
        b.hear(standard("CQ", OTHER, "EN37"));
        assert_eq!(b.waiting(), waits_with("EN37"), "a CQ of his");
        b.hear(other_to_me("-12"));
        assert_eq!(b.waiting(), waits_with("-12"), "his last message");

        // Chosen and left again before our answer is out.
        assert_eq!(b.call_waiting(OTHER, false), None);
        assert_eq!(b.waiting(), [], "the QSO's OtherStation does not wait");
        b.call(his_cq());
        assert_eq!(b.waiting(), waits_with("-12"), "left unanswered");
        b.halt();

        leaves(&mut b);
        assert_eq!(b.waiting(), [], "{why}");
    }
}

// Halt QSO names the OtherStation it ended the QSO with, so that Auto does not call it again at
// once; a halted CQ names nobody, or an OtherStation that called in vain would be passed over.
// Proves: TC-010-050
#[test]
fn halt_qso_gives_the_station_as_left_and_a_halted_cq_gives_none() {
    let mut b = Bench::new();
    b.call(his_cq());
    b.transmit();
    assert_eq!(b.qso.left(), None, "inconclusive: left already");
    b.halt();
    let left = b.qso.left().expect("the OtherStation halted");
    assert_eq!(left.other_callsign, HIS);
    assert_eq!(left.leave_reason, LeaveReason::HaltQsoGiven);

    b.start_cq();
    b.transmit();
    b.halt();
    assert_eq!(b.qso.left(), None, "a CQ has no OtherStation");
}

// Halt QSO must keep an OtherStation that goes on repeating from being called again, but not for
// longer than 10 minutes, and neither one that sends the next step nor one met on another band. The
// same holds for one given up, or he would be called without end.
// Proves: TC-010-051
#[test]
fn for_10_minutes_after_a_halt_a_repeat_does_not_make_him_wait_but_another_step_or_band_does() {
    const WAIT_MS: i64 = 10 * 60_000;
    let halted = || {
        let mut b = Bench::new();
        b.call(other_to_me("EN37"));
        b.transmit();
        b.hear(other_to_me("EN37"));
        // The newest period known at the end is that of his repeat.
        let newest = b.now() - b.period_ms();
        b.halt();
        assert_eq!(b.waiting(), [], "nothing from before the halt");
        (b, newest)
    };

    let (mut b, newest) = halted();
    b.hear(other_to_me("EN37"));
    assert_eq!(b.waiting(), [], "the same message again");
    b.to(newest + WAIT_MS - 3 * b.period_ms());
    b.hear(other_to_me("EN37"));
    assert!(b.now() < newest + WAIT_MS, "inconclusive: the time is over");
    assert_eq!(b.waiting(), [], "still within the 10 minutes");
    b.to(newest + WAIT_MS + b.period_ms());
    assert_eq!(b.waiting(), [], "only what he sends from then on");
    b.hear(other_to_me("EN37"));
    assert_eq!(b.waiting(), waits_with("EN37"), "after the 10 minutes");

    let (mut b, _) = halted();
    b.hear(other_to_me("-12"));
    assert_eq!(b.waiting(), waits_with("-12"), "another step");

    let (mut b, _) = halted();
    b.values.borrow_mut().dial_hz = 7_074_000.0;
    b.run();
    b.hear(other_to_me("EN37"));
    assert_eq!(b.waiting(), waits_with("EN37"), "on another band");
}

// The Hound must fall silent at both limits and log only the Fox's RR73 after a fresh report.
// Proves: TC-010-052
#[test]
fn the_hound_can_resume_after_both_limits() {
    let mut b = Bench::under(Activity::Hound);
    b.call(his_cq());
    let limit = b.now() + 300_000;
    b.to(limit - 1);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
    b.to(limit);
    assert!(b.hound_limit_reached());
    b.hear(to_me("-12").snr(-9));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-09"));
    assert_eq!(b.values.borrow().tx_offset_hz, HZ);
    let limit = b.now() + 11 * b.period_ms();
    b.to(limit - 1);
    assert!(!b.hound_limit_reached());
    b.to(limit);
    assert!(b.hound_limit_reached());
    b.hear(to_me("-12").snr(-9));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-09"));
    assert_eq!(b.values.borrow().tx_offset_hz, HZ - 300.0);
    b.transmit();
    b.hear(to_me("RRR"));
    hound_waits(
        &b,
        "the Fox's RRR neither completes the QSO nor changes the reply",
    );
    assert!(b.log.borrow().records().is_empty());
    b.hear(to_me("RR73"));
    b.assert_not_started();
    assert_eq!(b.log.borrow().records().len(), 1);
    assert_eq!(completed(&b.take()).len(), 1);
}

/// The Hound has sent its R and report and has no message ready.
#[track_caller]
fn hound_waits(b: &Bench, why: &str) {
    assert!(b.active(), "the QSO goes on: {why}");
    assert_eq!(b.text(), None, "{why}");
    assert!(b.qso.end_pending(), "{why}");
    assert!(!b.hound_limit_reached(), "no limit is reached: {why}");
}

// A Hound whose reply stays ready keys its transmitter although the Fox's late RR73 has completed the
// QSO; one whose reply does not come back stays silent, and the QSO with the DXpedition is lost.
// Proves: TC-010-052
#[test]
fn the_hounds_reply_comes_back_only_with_the_list_of_the_foxs_period_and_not_before_a_late_rr73() {
    let mut b = Bench::under(Activity::Hound);
    b.call(to_me("-12"));
    let reply = Some("K1ABC HB9BLA R-07");
    for complete in [false, true] {
        assert_eq!(b.text().as_deref(), reply);
        let sent = b.transmit();
        hound_waits(&b, "the reply has started");
        list(&mut b, sent, true);
        hound_waits(&b, "the list of its own period says nothing of the Fox");
        let his_period = sent + b.period_ms();
        b.to(his_period + b.period_ms());
        hound_waits(
            &b,
            "the next own period begins before the Fox's list is there",
        );
        list(&mut b, his_period, complete);
        assert_eq!(
            b.text().as_deref(),
            reply,
            "the Fox's list is there, complete: {complete}"
        );
        assert!(!b.qso.end_pending());
    }

    let his_period = b.transmit() + b.period_ms();
    b.to(his_period + b.period_ms() + 300);
    hound_waits(&b, "the Fox's period is not decoded yet");
    b.take();
    b.hear_of(to_me("RR73"), his_period);
    b.assert_not_started();
    assert!(!b.qso.end_pending());
    let calls = b.take();
    let is_ready = |call: &Call| matches!(call, Call::Message(Some(_), ..));
    assert!(
        !calls.iter().any(is_ready),
        "no message is given after the Fox's RR73: {calls:?}"
    );
    assert_eq!(completed(&calls).len(), 1);
    assert_eq!(b.log.borrow().records().len(), 1);
}

// Leaving the Hound after a timeout must not put the same reply back on the air, and a Hound at its
// limit must not go on waiting: it would hold the transmitter against the OtherStations without
// end.
// Proves: TC-010-052
#[test]
fn leaving_the_hound_keeps_a_timed_out_reply_silent() {
    let mut b = Bench::under(Activity::Hound);
    b.call(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    let limit = b.now() + 11 * b.period_ms();
    b.transmit();
    b.to(limit - 1);
    hound_waits(&b, "no list has come since the reply");
    b.to(limit);
    assert!(b.hound_limit_reached());
    assert!(!b.qso.end_pending(), "the limit ends the wait");
    b.set_activity(Activity::None);
    assert_eq!(b.text(), None);
    let period = b.next_period(Even);
    b.hear_of(to_me("-12"), period);
    assert!(b.hound_limit_reached());
    list(&mut b, period, true);
    b.assert_not_started();
    assert_eq!(ends(&b.take())[0].how_ended, QSOEnd::Halted);
    assert!(b.qso.left().is_none());
    assert!(b.log.borrow().records().is_empty());
}

// A busy OtherStation must not move our signal, and Free must keep clear of his newest frequency
// and of a strong signal that nobody can decode, whose place counts as free.
// Proves: TC-010-053
#[test]
fn free_respects_the_latest_signal_or_refuses_without_a_move() {
    let mut b = Bench::in_state(State::Replying);
    let text = b.text();
    let mut busy = standard(OTHER, HIS, "-09");
    busy.frequency_hz = 1500.0;
    b.hear(busy);
    assert_eq!(b.qso.busy_with(), Some(OTHER));
    assert_eq!(b.values.borrow().tx_offset_hz, TX_HZ);
    b.tell(|q| {
        assert_eq!(
            q.move_to_free_slot(MoveToFreeSlot),
            Err(NoFreeSlot {
                move_to_free_slot: MoveToFreeSlot
            })
        )
    });
    assert_eq!(b.values.borrow().tx_offset_hz, TX_HZ);
    let offset = |tx_offset_hz, db, decoded| FreeSlotGridOffset {
        tx_offset_hz,
        level_db: Some(db),
        decoded,
    };
    let slot = |lo_hz| FreeSlot {
        lo_hz,
        hi_hz: lo_hz + 50,
    };
    let (beside_him, loud, on_a_station, quiet) = (1450, 1800, 2000, 2200);
    b.values.borrow_mut().free_slots = Some(FreeSlotStatus {
        slots: vec![slot(beside_him), slot(loud), slot(quiet)],
        grid_offsets: vec![
            offset(beside_him, 1, false),
            offset(loud, 25, false),
            offset(on_a_station, 0, true),
            offset(quiet, 3, false),
        ],
    });
    b.tell(|q| assert_eq!(q.move_to_free_slot(MoveToFreeSlot), Ok(())));
    assert_eq!(
        b.values.borrow().tx_offset_hz,
        quiet as f64,
        "Free goes to the quietest free place clear of him, not onto the strong signal nearer by"
    );
    assert_eq!(b.text(), text);
    assert_eq!(b.rx_offset_hz() as f64, HZ);
    b.hear(to_me("-12"));
    assert_eq!(b.qso.busy_with(), None);
}
