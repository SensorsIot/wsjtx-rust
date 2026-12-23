//! TC-039-004 "Auto calls the most valuable station". Base run: Auto waits without a context reason,
//! no QSO has ended, and the first station of a complete list can be called.

use wsjt_rust_auto::{SettingsAttribute, WaitReason};
use wsjt_rust_qso::unlogged_qso_limits::KEPT_MINUTES;
use wsjt_rust_settings::{Activity, AutoKeys, Contest};

use crate::bench::*;

// Proves: TC-039-004-P
#[test]
fn the_first_station_of_the_list_is_called_once() {
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS), cq(OTHER)]);
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    b.list(vec![cq(OTHER)]);
    assert_eq!(b.asked(), [], "a QSO is in progress");
}

// Factor: pickList=firstInRetryPause
// Proves: TC-039-004-P
#[test]
fn a_station_in_its_retry_pause_is_passed_over() {
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS)]);
    for _ in 0..3 {
        b.round(vec![]);
    }
    assert_eq!(b.auto.retry_pauses().len(), 1);
    b.asked();
    b.list(vec![cq(HIS), cq(OTHER)]);
    assert_eq!(b.asked(), [called(OTHER)]);
}

/// HIS left by the LeaveMode, in his retry pause; his unlogged QSO is kept.
fn his_pause() -> Bench {
    his_pause_of(keys())
}

fn his_pause_of(auto_keys: AutoKeys) -> Bench {
    let mut b = Bench::new(auto_keys);
    b.list(vec![cq(HIS)]);
    for _ in 0..3 {
        b.round(vec![]);
    }
    assert_eq!(b.auto.retry_pauses().len(), 1, "inconclusive: no pause");
    b.asked();
    b
}

// Factor: pickList=firstInRetryPauseCalls
// Proves: TC-039-004-P
#[test]
fn a_station_in_its_retry_pause_that_calls_the_station_is_called() {
    let mut b = his_pause();
    let calls = to_me("FN42");
    b.list(vec![calls.clone(), cq(OTHER)]);
    assert_eq!(b.asked(), [Asked::Call(calls.message.content)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
}

/// The callsigns whose unlogged QSO the real QSO keeps.
fn kept(b: &Bench) -> Vec<String> {
    b.shack.borrow().qso.kept_callsigns()
}

/// In his pause and in keptCallsigns he sends this to the shack's callsign: Auto calls him.
fn signs_off_in_his_pause(tail: &str) {
    let mut b = his_pause();
    assert_eq!(kept(&b), [HIS], "inconclusive");
    let signs_off = to_me(tail);
    b.list(vec![signs_off.clone(), cq(OTHER)]);
    assert_eq!(b.asked(), [Asked::Call(signs_off.message.content)]);
    assert_eq!(b.other().as_deref(), Some(HIS), "{tail}");
}

// Factor: pickList=firstInRetryPauseSignsOff
// Factor: pickList=firstInRetryPauseSignsOff; his 73 too (CL-097-02), from the requirement
// Proves: TC-039-004-P
#[test]
fn a_station_in_its_retry_pause_whose_unlogged_qso_is_kept_is_called_on_its_rr73() {
    for tail in ["RR73", "73"] {
        signs_off_in_his_pause(tail);
    }
}

// Factor: pickList=firstInRetryPause; the 73 or RR73 of a station not kept does not call (CL-097-02)
// Proves: TC-039-004-N
#[test]
fn a_station_in_its_retry_pause_and_not_kept_is_passed_over_with_a_73_to_the_station() {
    // His pause is longer than the time his unlogged QSO is kept.
    let retry_minutes = KEPT_MINUTES + 10;
    for tail in ["73", "RR73"] {
        let mut b = his_pause_of(AutoKeys {
            retry_minutes,
            ..keys()
        });
        let start = b.next_start() + (KEPT_MINUTES + 1) * MINUTES;
        b.list_of(start, vec![to_me(tail), cq(OTHER)], AS_EVER);
        assert_eq!(b.asked(), [called(OTHER)], "{tail}");
        assert_eq!(b.auto.retry_pauses().len(), 1, "inconclusive: his pause");
        assert_eq!(kept(&b), [""; 0], "inconclusive: not kept");
    }
}

/// A QSO of Auto with HIS that his next 73 completes.
fn near_completion() -> Bench {
    let mut b = Bench::new(keys());
    b.list(vec![to_me("R-12")]);
    assert_eq!(b.asked(), [Asked::Call("HB9BLA K1ABC R-12".into())]);
    b
}

const THE_LIST_FIRST: How = How {
    before_the_qso: true,
    ..AS_EVER
};

// Factor: pickList=firstOfEndedQSO, pickBefore=completionAfterList
// Proves: TC-039-004-P
#[test]
fn the_station_just_worked_is_left_out_at_the_first_pick_only() {
    let mut b = near_completion();
    b.round_as(vec![to_me("73"), cq(OTHER)], THE_LIST_FIRST);
    assert_eq!(b.ends(), [true]);
    assert_eq!(b.asked(), [called(OTHER)]);
    b.operator_halts();
    b.list(vec![cq(HIS), cq(OTHER)]);
    assert_eq!(b.asked(), [called(HIS)], "a later list");
}

// Factor: pickList=sameCallsignTwice
// Proves: TC-039-004-P
#[test]
fn of_two_results_of_one_callsign_the_first_counts() {
    let again = || heard(standard("CQ DX", HIS, "FN42"));
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS), again(), cq(OTHER)]);
    assert_eq!(b.asked(), [called(HIS)]);
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS).unranked(), again(), cq(OTHER)]);
    assert_eq!(b.asked(), [called(OTHER)], "his first result has no rank");
}

// Factor: pickList=noneCallable
// Proves: TC-039-004-N
#[test]
fn a_list_without_a_rank_calls_nobody() {
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS).unranked(), cq(OTHER).unranked()]);
    b.list(vec![]);
    assert_eq!(b.asked(), []);
    assert_eq!(b.auto.wait_reason(), None);
}

// Factor: pickList=firstStartsNothing
// Proves: TC-039-004-P
#[test]
fn a_station_whose_call_starts_nothing_leaves_its_place_to_the_next_at_the_same_list() {
    let mut b = Bench::new(keys());
    let multi = heard(fox(THIRD, "DL1ABC", HIS, -8));
    let text = multi.message.content.clone();
    b.list(vec![multi, cq(OTHER), cq(THIRD)]);
    assert_eq!(b.asked(), [Asked::Call(text), called(OTHER)]);
    assert_eq!(b.other().as_deref(), Some(OTHER));
}

// Factor: pickList=incompleteList
// Proves: TC-039-004-N
#[test]
fn an_incomplete_list_decides_nothing() {
    let incomplete = How {
        complete: false,
        ..AS_EVER
    };
    let mut b = Bench::new(AutoKeys {
        cq_wait_periods: 1,
        ..cq_keys()
    });
    let start = b.next_start();
    b.list_of(start, vec![cq(HIS)], incomplete);
    let start = b.next_start();
    b.list_of(start, vec![], incomplete);
    assert_eq!(b.asked(), [], "no call and no CQ");
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    for _ in 0..4 {
        b.round_as(vec![cq(OTHER)], incomplete);
    }
    assert_eq!(b.asked(), [], "no leaving");
    assert_eq!(b.remaining(), 3, "no unanswered call");
}

// Factor: pickBefore=completionBeforeList
// Proves: TC-039-004-P
#[test]
fn after_a_completion_before_its_list_that_list_picks_the_next() {
    let mut b = near_completion();
    b.round(vec![cq(OTHER), to_me("73")]);
    assert_eq!(b.ends(), [true]);
    assert_eq!(b.asked(), [called(OTHER)]);
}

// Factor: pickBefore=completionAfterList
// Proves: TC-039-004-P
#[test]
fn after_a_completion_after_its_list_the_end_picks_the_next_from_it() {
    let mut b = near_completion();
    b.round_as(vec![cq(OTHER), to_me("73")], THE_LIST_FIRST);
    assert_eq!(b.ends(), [true]);
    assert_eq!(b.asked(), [called(OTHER)]);
}

// Factor: pickBefore=completionByOwnTransmission
// Proves: TC-039-004-P
#[test]
fn after_a_completion_by_an_own_transmission_the_next_list_picks() {
    let mut b = Bench::new(keys());
    b.list(vec![to_me("RR73"), cq(OTHER)]);
    b.asked();
    b.transmit();
    assert_eq!(b.ends(), [true]);
    assert_eq!(b.asked(), [], "no list brings this completion");
    b.list(vec![cq(HIS), cq(THIRD)]);
    assert_eq!(b.asked(), [called(THIRD)], "the station worked is left out");
}

// Factor: pickBefore=endByAnotherBefore
// Proves: TC-039-004-P
#[test]
fn after_an_end_by_the_operator_auto_stays_on_and_leaves_that_station_out_once() {
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS)]);
    b.operator_halts();
    assert_eq!(b.ends(), [false]);
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.auto.retry_pauses(), []);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), []);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

/// The contest of the table whose activity is this one, or the first one with this activity.
fn with_activity(activity: Activity) -> Contest {
    let mut contest = contest(CONTEST, keys());
    contest.contest_special_activity = activity;
    contest
}

/// Nobody is called, for this reason.
#[track_caller]
fn waits_for(b: &mut Bench, reason: WaitReason) {
    assert_eq!(b.auto.wait_reason(), Some(reason));
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), []);
    assert_eq!(b.auto.wait_reason(), Some(reason));
}

/// No reason is left, and the next list is picked from.
#[track_caller]
fn calls_again(b: &mut Bench) {
    assert_eq!(b.auto.wait_reason(), None);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: contextReason=noReceive
// Proves: TC-039-004-N
#[test]
fn nobody_is_called_while_receive_is_not_ready() {
    let mut b = Bench::with(keys(), |_| {}, |v| v.receive_ready = false, |_| {});
    waits_for(&mut b, WaitReason::NoReceive);
    b.set_receive_ready(true);
    calls_again(&mut b);
}

// Factor: contextReason=callsignNotStandard
// Proves: TC-039-004-N
#[test]
fn nobody_is_called_without_a_standard_callsign_or_without_a_grid_locator() {
    for callsign in ["PJ4/HB9BLA", ""] {
        let mut b = Bench::with(keys(), |_| {}, |v| v.callsign = callsign.into(), |_| {});
        waits_for(&mut b, WaitReason::CallsignOrGridUnusable);
        b.settings(SettingsAttribute::Callsign, |v| v.callsign = OWN.into());
        calls_again(&mut b);
    }
    let mut b = Bench::with(keys(), |_| {}, |v| v.grid_locator = String::new(), |_| {});
    waits_for(&mut b, WaitReason::CallsignOrGridUnusable);
}

// Factor: contextReason=callsignNotStandard
// Proves: TC-039-004-P
#[test]
fn a_standard_callsign_with_p_or_r_is_standard() {
    for callsign in ["HB9BLA/P", "HB9BLA/R"] {
        let mut b = Bench::with(keys(), |_| {}, |v| v.callsign = callsign.into(), |_| {});
        assert_eq!(b.auto.wait_reason(), None, "{callsign}");
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), [called(HIS)], "{callsign}");
    }
}

// Factor: contextReason=gridTooShort
// Proves: TC-039-004-N
#[test]
fn nobody_is_called_under_eu_vhf_with_a_grid_locator_of_four_characters() {
    let mut b = Bench::with(
        keys(),
        |s| s.values.activity = Activity::EuVhf,
        |v| {
            v.contest = Some(with_activity(Activity::EuVhf));
            v.grid_locator = "JN47".into();
        },
        |_| {},
    );
    waits_for(&mut b, WaitReason::CallsignOrGridUnusable);
    b.settings(SettingsAttribute::GridLocator, |v| {
        v.grid_locator = "JN47PN".into();
    });
    calls_again(&mut b);
}

// Factor: contextReason=activitySet
// Proves: TC-039-004-N
#[test]
fn nobody_is_called_under_an_activity_without_a_contest() {
    let mut b = Bench::with(
        keys(),
        |s| s.values.activity = Activity::WwDigi,
        |_| {},
        |_| {},
    );
    waits_for(&mut b, WaitReason::ActivitySet);
    b.set_activity(Activity::None);
    calls_again(&mut b);
}

// Factor: contextReason=offBand
// Proves: TC-039-004-N
#[test]
fn nobody_is_called_from_a_list_off_the_band_to_one_on_it() {
    let off_band = How {
        off_band: true,
        ..AS_EVER
    };
    let mut b = Bench::new(keys());
    let start = b.next_start();
    b.list_of(start, vec![cq(HIS)], off_band);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::OffBand));
    assert_eq!(b.asked(), []);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.auto.wait_reason(), None);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: contextReason=noReceive; every two neighbouring reasons at once, from the requirement
// Proves: TC-039-004-P
#[test]
fn of_two_reasons_the_first_is_named() {
    let mut b = Bench::with(
        keys(),
        |s| s.values.activity = Activity::FieldDay,
        |v| {
            v.receive_ready = false;
            v.callsign = String::new();
        },
        |_| {},
    );
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoReceive));
    b.set_receive_ready(true);
    let reason = WaitReason::CallsignOrGridUnusable;
    assert_eq!(b.auto.wait_reason(), Some(reason), "with activitySet");
    b.settings(SettingsAttribute::Callsign, |v| v.callsign = OWN.into());
    let off_band = How {
        off_band: true,
        ..AS_EVER
    };
    let start = b.next_start();
    b.list_of(start, vec![cq(HIS)], off_band);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::ActivitySet));
    // Under a contest of Field Day offBand and noQSOExchange are left.
    let mut b = Bench::under(contest("arrl_field_day", keys()));
    let start = b.next_start();
    b.list_of(start, vec![cq(HIS)], off_band);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::OffBand));
    b.list(vec![cq(HIS)]);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoQsoExchange));
    assert_eq!(b.asked(), []);
}
