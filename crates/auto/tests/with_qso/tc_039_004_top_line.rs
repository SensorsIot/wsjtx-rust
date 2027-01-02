//! Auto acts on the first ranked row after the QSO has judged the period.

use wsjt_rust_auto::{SettingsAttribute, StationAttribute, WaitReason};
use wsjt_rust_settings::{Activity, AutoKeys, Contest};

use crate::bench::*;

// Auto must work the OtherStation the operator sees in the top line, whether it calls us, calls CQ
// or is about to be free, and not the next one in the list.
// Proves: TC-039-004
#[test]
fn the_station_in_the_top_line_is_called_once_if_it_calls_us_calls_cq_or_ends_its_qso() {
    let ends = heard(standard(THIRD, HIS, "RR73")).of_class(RankingClass::Finishing);
    for top in [to_me("FN42"), cq(HIS), ends] {
        let text = top.message.content.clone();
        let mut b = Bench::new(keys());
        b.list(vec![top, cq(OTHER)]);
        assert_eq!(b.asked(), [Asked::Call(text.clone())]);
        assert_eq!(b.other().as_deref(), Some(HIS), "{text}");
        b.list(vec![cq(OTHER)]);
        assert_eq!(b.asked(), [], "a QSO is in progress: {text}");
    }
}

// With nobody to call, Auto must call CQ where the operator wants that and else leave the band quiet;
// it must never call one who waits, was worked, is not suitable or is ignored, though he tops the list.
// Proves: TC-039-004
#[test]
fn with_nobody_of_the_first_three_classes_auto_calls_cq_if_set_and_else_nobody() {
    use RankingClass::{Confirmed, Ignored, NotSuitable, Wait, WorkedBefore};
    for class in [Wait, WorkedBefore, Confirmed, NotSuitable, Ignored] {
        let listed = || vec![cq(HIS).of_class(class), cq(OTHER).of_class(class)];
        let mut quiet = Bench::new(keys());
        let mut calls_cq = Bench::new(cq_keys());
        for _ in 0..cq_keys().cq_wait_periods {
            assert_eq!(calls_cq.asked(), [], "the wait before a CQ: {class:?}");
            quiet.list(listed());
            calls_cq.list(listed());
        }
        assert_eq!(quiet.asked(), [], "{class:?}");
        assert_eq!(quiet.auto.wait_reason(), None);
        assert_eq!(calls_cq.asked(), [Asked::StartCq], "{class:?}");
    }
}

// A refused call must cost only this opportunity and never send a call to the second OtherStation.
// Proves: TC-039-004
#[test]
fn a_call_that_begins_nothing_leaves_the_second_uncalled_and_the_next_list_is_taken() {
    // The RTTY Roundup serial limit (crates/qso/src/messages.rs, RTTY_HIGHEST_SERIAL).
    const HIGHEST_SERIAL: i64 = 7999;
    let mut b = Bench::with(
        keys(),
        |s| {
            s.values.activity = Activity::Rtty;
            s.values.qso_exchange = Some("DX".into());
        },
        |v| v.contest = Some(with_activity(Activity::Rtty)),
        |q| q.serial_sent(HIGHEST_SERIAL),
    );
    assert_eq!(b.auto.wait_reason(), None, "inconclusive");
    b.list(vec![cq(HIS), cq(OTHER)]);
    assert_eq!(b.asked(), [called(HIS)]);
    assert!(!b.active(), "inconclusive: the call begins nothing");
    b.list(vec![cq(OTHER), cq(HIS)]);
    assert_eq!(b.asked(), [called(OTHER)]);
}

// An incomplete period must neither start a transmission nor cost an OtherStation a reply.
// Proves: TC-039-004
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

// Reordering a period already seen must not trigger an extra call.
// Proves: TC-039-004
#[test]
fn a_list_given_again_at_no_end_of_a_qso_starts_nothing() {
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS).not_called(), cq(OTHER).not_called()]);
    b.list_again(vec![cq(OTHER), cq(HIS)]);
    assert_eq!(b.asked(), []);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)], "the list of the next period");
}

/// A QSO of Auto as the Hound with the Fox HIS, whose RR73 completes it ('CL-024-04').
fn near_completion() -> Bench {
    let mut b = Bench::under(with_activity(Activity::Hound));
    assert_eq!(b.auto.wait_reason(), None, "inconclusive");
    b.list(vec![to_me("-12")]);
    assert_eq!(b.asked(), [Asked::Call("HB9BLA K1ABC -12".into())]);
    b
}

// Auto must use the completing period so the next OtherStation need not call again.
// Proves: TC-039-004
#[test]
fn after_a_completion_before_its_list_that_list_picks_the_next() {
    let mut b = near_completion();
    b.round(vec![cq(OTHER), to_me("RR73")]);
    assert_eq!(b.ends(), [true]);
    assert_eq!(b.asked(), [called(OTHER)]);
}

// When a QSO ends after its list, Auto must use the new order to avoid calling the wrong
// OtherStation.
// Proves: TC-039-004
#[test]
fn after_a_completion_after_its_list_the_top_line_of_that_list_given_again_is_called() {
    let list_first = How {
        before_the_qso: true,
        ..AS_EVER
    };
    let mut b = near_completion();
    b.round_as(vec![to_me("RR73"), cq(OTHER), cq(THIRD)], list_first);
    assert_eq!(b.ends(), [true]);
    assert_eq!(b.asked(), [], "the list as it was is taken no more");
    b.list_again(vec![cq(THIRD), cq(OTHER), to_me("RR73").not_called()]);
    assert_eq!(b.asked(), [called(THIRD)]);
}

// After our signoff Auto must wait for fresh messages before calling again.
// Proves: TC-039-004
#[test]
fn after_a_completion_by_an_own_transmission_the_next_list_picks() {
    let mut b = Bench::new(keys());
    b.list(vec![to_me("R-12"), cq(OTHER)]);
    b.asked();
    b.transmit();
    assert_eq!(b.ends(), [true]);
    b.list_again(vec![cq(OTHER), to_me("R-12").not_called()]);
    assert_eq!(b.asked(), [], "no list brings this completion");
    b.list(vec![cq(THIRD)]);
    assert_eq!(b.asked(), [called(THIRD)]);
}

// Halt QSO must leave Auto ready for the next period without restarting from an old row.
// Proves: TC-039-004
#[test]
fn after_an_end_by_the_operator_auto_stays_on_and_takes_the_next_list() {
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS), cq(OTHER)]);
    assert_eq!(b.asked(), [called(HIS)]);
    b.operator_halts();
    assert_eq!(b.ends(), [false]);
    b.list_again(vec![cq(OTHER), cq(HIS).not_called()]);
    assert_eq!(b.asked(), []);
    b.list(vec![cq(OTHER)]);
    assert_eq!(b.asked(), [called(OTHER)]);
}

/// The contest without a special activity, given this one.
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

// Auto must wait for receive to recover so the OwnStation can hear an answer.
// Proves: TC-039-004
#[test]
fn nobody_is_called_while_receive_is_not_ready() {
    let mut b = Bench::with(keys(), |_| {}, |v| v.receive_ready = false, |_| {});
    waits_for(&mut b, WaitReason::NoReceive);
    b.set_receive_ready(true);
    calls_again(&mut b);
}

// Auto must wait for a usable callsign and grid so the OwnStation can send its own details.
// Proves: TC-039-004
#[test]
fn nobody_is_called_without_a_standard_callsign_or_without_a_grid_locator() {
    for callsign in ["PJ4/HB9BLA", ""] {
        let mut b = Bench::with(keys(), |_| {}, |v| v.callsign = callsign.into(), |_| {});
        waits_for(&mut b, WaitReason::CallsignOrGridUnusable);
    }
    let mut b = Bench::with(keys(), |_| {}, |v| v.grid_locator = String::new(), |_| {});
    waits_for(&mut b, WaitReason::CallsignOrGridUnusable);
    b.settings(SettingsAttribute::GridLocator, |v| {
        v.grid_locator = shack::OWN_GRID.into();
    });
    calls_again(&mut b);
}

// Portable and rover operators must still be able to call under their standard callsigns.
// Proves: TC-039-004
#[test]
fn a_standard_callsign_with_p_or_r_is_standard() {
    for callsign in ["HB9BLA/P", "HB9BLA/R"] {
        let mut b = Bench::with(keys(), |_| {}, |v| v.callsign = callsign.into(), |_| {});
        assert_eq!(b.auto.wait_reason(), None, "{callsign}");
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), [called(HIS)], "{callsign}");
    }
}

// Auto must wait for the longer EU VHF grid so the OwnStation can send its exchange.
// Proves: TC-039-004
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

// Auto must wait when a special activity has no contest to supply its rules.
// Proves: TC-039-004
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

/// The list comes on a band that does not count for the contest.
const OFF_BAND: How = How {
    off_band: true,
    ..AS_EVER
};

/// OTHER calls the shack.
fn caller() -> Heard {
    heard(standard(OWN, OTHER, "FN42"))
}

/// Auto's call to `caller`.
fn answered() -> Asked {
    Asked::Call(caller().message.content)
}

// The bands of a contest say where a QSO counts: elsewhere Auto must call nobody by itself, but who
// answers its CQ must not wait in vain.
// Proves: TC-039-004
#[test]
fn off_the_bands_nobody_is_called_but_who_calls_during_a_cq_and_on_them_the_top_line_again() {
    let calls_cq = AutoKeys {
        cq_wait_periods: 1,
        ..cq_keys()
    };
    let mut b = Bench::under(contest(CONTEST, calls_cq));
    let start = b.next_start();
    b.list_of(start, vec![cq(HIS)], OFF_BAND);
    assert_eq!(b.asked(), [], "neither a call nor a CQ");
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq], "on a band of the contest");
    b.round_as(vec![cq(HIS)], OFF_BAND);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::OffBand));
    assert_eq!(b.asked(), [], "during the CQ");
    b.round_as(vec![caller(), cq(HIS)], OFF_BAND);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::OffBand));
    assert_eq!(b.asked(), [answered()], "who answers the CQ");

    let mut b = Bench::under(contest(CONTEST, keys()));
    let start = b.next_start();
    b.list_of(start, vec![cq(HIS)], OFF_BAND);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::OffBand));
    assert_eq!(b.asked(), []);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.auto.wait_reason(), None);
    assert_eq!(b.asked(), [called(HIS)]);
}

// The operator must see the first reason blocking a call as each obstacle clears. Without the contest
// exchange nobody can be answered, a caller neither, and off the bands that must be the reason shown:
// the band alone would hold back no caller.
// Proves: TC-039-004
#[test]
fn of_two_reasons_the_first_is_named() {
    let mut b = Bench::with(
        keys(),
        |s| s.values.activity = Activity::FieldDay,
        |v| {
            v.receive_ready = false;
            v.grid_locator = String::new();
        },
        |_| {},
    );
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoReceive));
    b.set_receive_ready(true);
    let reason = WaitReason::CallsignOrGridUnusable;
    assert_eq!(b.auto.wait_reason(), Some(reason), "with activitySet");
    b.settings(SettingsAttribute::GridLocator, |v| {
        v.grid_locator = shack::OWN_GRID.into();
    });
    b.list(vec![cq(HIS)]);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::ActivitySet));
    // Under a contest of Field Day noQSOExchange and offBand are left.
    let mut b = Bench::under(contest("arrl_field_day", keys()));
    for how in [OFF_BAND, AS_EVER] {
        let start = b.next_start();
        b.list_of(start, vec![caller(), cq(HIS)], how);
        assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoQsoExchange));
        assert_eq!(b.asked(), [], "the caller neither: {how:?}");
    }
    b.shack.borrow().values.borrow_mut().qso_exchange = Some("1A CT".into());
    b.auto.station_changed(StationAttribute::QsoExchange);
    assert_eq!(b.auto.wait_reason(), None);
    let start = b.next_start();
    b.list_of(start, vec![cq(HIS)], OFF_BAND);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::OffBand));
    assert_eq!(b.asked(), []);
}
