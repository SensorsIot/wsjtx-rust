//! TC-010-020 "The operator's start given on, held or asked back". Base run: the operator
//! double-clicks a station in Band Activity while no QSO is active.
//!
//! A start is held only while a QSO with a station is in progress, so the runs of heldEnd choose in
//! one.

use wsjt_rust_radiocontroller::HaltCause;

use crate::bench::*;

// Proves: TC-010-020-P
#[test]
fn a_double_click_while_no_qso_is_active_calls_the_station_at_once() {
    let mut b = Bench::new();
    assert_eq!(b.held_refused(), None);
    b.choose(cq(HIS));
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.waiting(), None);
    assert_eq!(b.held_refused(), None);
}

// Factor: operatorChoice=doubleClickRxFrequency
// Proves: TC-010-020-P
#[test]
fn a_double_click_in_rx_frequency_does_the_same() {
    let mut b = Bench::new();
    b.choose_in(RxFrequency, cq(HIS), false, false);
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.waiting(), None);
}

// Factor: operatorChoice=cqButton
// Proves: TC-010-020-P
#[test]
fn the_cq_button_starts_the_cq_at_once() {
    let mut b = Bench::new();
    b.cq_button();
    assert_eq!(b.asked(), [Asked::StartCq]);
    assert!(b.active());
    assert_eq!(b.other(), None);
    assert_eq!(b.waiting(), None);
}

// Factor: qsoAtChoice=callingCQ
// Proves: TC-010-020-P
#[test]
fn a_station_chosen_during_the_cq_is_called_at_once_in_its_place() {
    let mut b = Bench::new();
    b.cq_button();
    b.asked();
    b.choose(cq(HIS));
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.waiting(), None);
}

// Factor: operatorChoice=cqButton, qsoAtChoice=callingCQ; from the requirement
// Proves: TC-010-020-N
#[test]
fn a_second_press_of_cq_during_the_cq_changes_nothing_and_is_not_refused() {
    let mut b = Bench::new();
    b.cq_button();
    let text = b.shack.borrow().text();
    b.asked();
    b.cq_button();
    let asked = b.asked();
    let is_refusal = |a: &Asked| matches!(a, Asked::CqRefused(_) | Asked::Refused(..));
    assert!(!asked.iter().any(is_refusal), "{asked:?}");
    assert!(b.active());
    assert_eq!(b.shack.borrow().text(), text);
    assert_eq!(b.waiting(), None);
}

// Factor: operatorChoice=cqButton, qsoAtChoice=callingCQHalted
// Proves: TC-010-020-P
#[test]
fn a_press_of_cq_at_a_cq_the_repetition_limit_has_halted_starts_it_again_at_once() {
    let mut b = Bench::with_a_halted_cq();
    b.cq_button();
    assert_eq!(b.asked(), [Asked::StartCq]);
    assert_eq!((b.waiting(), b.held_refused()), (None, None));
    let shack = b.shack.borrow();
    assert_eq!(shack.text().as_deref(), Some("CQ HB9BLA JN47"));
    assert!(!shack.limit_reached());
    assert_eq!(shack.other(), None);
}

// Factor: operatorChoice=cqButton, qsoAtChoice=callingCQHalted, outcome=refused; from the requirement
// Proves: TC-010-020-N
#[test]
fn a_press_of_cq_the_qso_refuses_at_a_halted_cq_is_answered_at_the_controls() {
    let mut b = Bench::with_a_halted_cq();
    b.shack.borrow_mut().set_activity(Activity::Rtty);
    b.cq_button();
    let answer = Asked::CqRefused(StartRefusal::NoQsoExchange);
    assert_eq!(b.asked(), [Asked::StartCq, answer]);
    b.assert_cq_halted();
    assert_eq!((b.waiting(), b.held_refused()), (None, None));
}

// Factor: qsoAtChoice=withStation
// Proves: TC-010-020-P
#[test]
fn a_station_chosen_during_a_qso_waits_for_its_end() {
    let mut b = Bench::in_a_qso();
    b.choose(cq(OTHER));
    assert_eq!(b.asked(), []);
    assert_eq!(b.other().as_deref(), Some(HIS), "the QSO goes on");
    assert_eq!(b.waiting(), held(Some(OTHER)));
    b.completes();
    assert_eq!(b.asked(), [called(OTHER)]);
    assert_eq!(b.other().as_deref(), Some(OTHER));
    assert_eq!(b.waiting(), None);
}

// Factor: operatorChoice=cqButton, qsoAtChoice=withStation; from the requirement
// Proves: TC-010-020-P
#[test]
fn a_cq_asked_for_during_a_qso_waits_for_its_end() {
    let mut b = Bench::in_a_qso();
    b.cq_button();
    assert_eq!(b.asked(), []);
    assert_eq!(b.waiting(), held(None));
    b.completes();
    assert_eq!(b.asked(), [Asked::StartCq]);
    assert!(b.active());
    assert_eq!(b.waiting(), None);
}

// Factor: heldEnd=endHalted
// Proves: TC-010-020-P
#[test]
fn the_start_held_is_given_on_also_when_the_qso_is_halted() {
    let mut b = Bench::in_a_qso();
    b.choose(cq(OTHER));
    b.operator_halts();
    assert_eq!(b.asked(), [called(OTHER)]);
    assert_eq!(b.waiting(), None);
}

// Factor: heldEnd=emergencyHalt
// Proves: TC-010-020-P
#[test]
fn an_emergency_halt_drops_the_start_held() {
    for cause in [
        HaltCause::OperatorAsked,
        HaltCause::RadioDiffers,
        HaltCause::RadioError,
        HaltCause::SwrFault,
    ] {
        let mut b = Bench::in_a_qso();
        b.choose(cq(OTHER));
        b.halt_cause(Some(cause));
        assert_eq!(b.waiting(), None, "{cause:?}");
        b.operator_halts();
        b.halt_cause(None);
        assert_eq!(b.asked(), [], "{cause:?}");
        assert_eq!(b.held_refused(), None, "{cause:?}: no reason is given");
        assert!(!b.active());
    }
}

// Factor: heldEnd=emergencyHalt; its end, from the requirement
// Proves: TC-010-020-N
#[test]
fn the_end_of_an_emergency_halt_drops_no_start() {
    let mut b = Bench::in_a_qso();
    b.choose(cq(OTHER));
    b.halt_cause(None);
    assert_eq!(b.waiting(), held(Some(OTHER)));
}

// Factor: heldEnd=laterChoiceFirst
// Proves: TC-010-020-P
#[test]
fn of_several_starts_the_last_is_held() {
    let mut b = Bench::in_a_qso();
    b.choose(cq(OTHER));
    b.cq_button();
    assert_eq!(b.waiting(), held(None));
    b.choose_in(RxFrequency, cq(THIRD), false, false);
    assert_eq!(b.waiting(), held(Some(THIRD)));
    b.completes();
    assert_eq!(b.asked(), [called(THIRD)]);
    b.operator_halts();
    assert_eq!(b.asked(), [], "the others are gone");
}

// Factor: directedCQ=notForStation
// Proves: TC-010-020-P
#[test]
fn a_cq_not_for_the_station_is_asked_back_over_the_port_it_came_by() {
    for list in [BandActivity, RxFrequency] {
        let mut b = Bench::new();
        let chosen = b.choose_in(list, cq(HIS), true, false);
        assert_eq!(b.asked(), [Asked::NotForStation(list, Box::new(chosen))]);
        assert!(!b.active());
        assert_eq!(b.waiting(), None);
    }
}

// Factor: directedCQ=notForStation, qsoAtChoice=withStation; from the requirement
// Proves: TC-010-020-N
#[test]
fn a_cq_not_for_the_station_is_not_held_and_leaves_the_start_held() {
    let mut b = Bench::in_a_qso();
    b.choose(cq(OTHER));
    let chosen = b.choose_in(BandActivity, cq(THIRD), true, false);
    let back = Asked::NotForStation(BandActivity, Box::new(chosen));
    assert_eq!(b.asked(), [back]);
    assert_eq!(b.waiting(), held(Some(OTHER)));
}

// Factor: directedCQ=notForStationConfirmed
// Proves: TC-010-020-P
#[test]
fn a_cq_not_for_the_station_is_given_on_once_the_operator_confirms() {
    let mut b = Bench::new();
    b.choose_in(BandActivity, cq(HIS), true, true);
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
}

// Factor: outcome=refused
// Proves: TC-010-020-N
#[test]
fn a_double_click_the_qso_refuses_is_answered_once_with_the_reason_and_is_gone() {
    let mut b = Bench::new();
    b.slice_live(false);
    b.choose(cq(HIS));
    let answer = Asked::Refused(BandActivity, StartRefusal::SliceNotLive);
    assert_eq!(b.asked(), [called(HIS), answer]);
    assert!(!b.active());
    assert_eq!((b.waiting(), b.held_refused()), (None, None));
    b.slice_live(true);
    b.halt_cause(None);
    b.shack.borrow_mut().run();
    assert_eq!(b.asked(), []);
    assert!(!b.active());
}

/// The manual selector of a station under rtty without its QSO exchange.
fn without_exchange() -> Bench {
    Bench::with(|s| s.values.activity = Activity::Rtty)
}

// Factor: outcome=refused, operatorChoice=cqButton
// Proves: TC-010-020-N
#[test]
fn a_cq_the_qso_refuses_is_answered_once_with_the_reason_at_the_controls() {
    let mut b = without_exchange();
    b.cq_button();
    let answer = Asked::CqRefused(StartRefusal::NoQsoExchange);
    assert_eq!(b.asked(), [Asked::StartCq, answer]);
    assert!(!b.active());
    assert_eq!((b.waiting(), b.held_refused()), (None, None));
}

// Factor: outcome=refused, operatorChoice=doubleClickRxFrequency; from the requirement
// Proves: TC-010-020-N
#[test]
fn a_double_click_in_rx_frequency_that_is_refused_is_answered_there() {
    let mut b = without_exchange();
    b.choose_in(RxFrequency, cq(HIS), false, false);
    let answer = Asked::Refused(RxFrequency, StartRefusal::NoQsoExchange);
    assert_eq!(b.asked(), [called(HIS), answer]);
    assert!(!b.active());
}

// Factor: outcome=refused, qsoAtChoice=callingCQ; from the requirement
// Proves: TC-010-020-N
#[test]
fn a_double_click_refused_during_the_cq_is_answered_and_the_cq_goes_on() {
    let mut b = Bench::new();
    b.cq_button();
    let text = b.shack.borrow().text();
    b.asked();
    b.choose(free_text("TNX BOB 73"));
    let answer = Asked::Refused(BandActivity, StartRefusal::StationNotCallable);
    assert_eq!(b.asked().last(), Some(&answer));
    assert!(b.active());
    assert_eq!(b.shack.borrow().text(), text);
}

/// A QSO with HIS in progress, and this choice held; then the slice is not live and the QSO ends.
fn held_and_refused(choose: impl FnOnce(&mut Bench), end: fn(&mut Bench)) -> Bench {
    let mut b = Bench::in_a_qso();
    choose(&mut b);
    assert!(b.waiting().is_some());
    assert_eq!(b.held_refused(), None, "held, not refused");
    assert_eq!(b.asked(), [], "a start held is not answered");
    b.slice_live(false);
    end(&mut b);
    b
}

// Factor: outcome=heldRefused, qsoAtChoice=withStation
// Proves: TC-010-020-P
#[test]
fn a_call_held_and_refused_shows_its_callsign_and_the_reason_and_is_gone() {
    for end in [Bench::completes, Bench::operator_halts] {
        let mut b = held_and_refused(|b| b.choose(cq(OTHER)), end);
        // It answers no choice: only heldStartRefused tells of it.
        assert_eq!(b.asked(), [called(OTHER)]);
        assert_eq!(b.waiting(), None);
        let gone = refused(Some(OTHER), StartRefusal::SliceNotLive);
        assert_eq!(b.held_refused(), gone);
        b.slice_live(true);
        b.halt_cause(Some(HaltCause::OperatorAsked));
        b.halt_cause(None);
        b.shack.borrow_mut().run();
        assert_eq!(b.held_refused(), gone, "until the next choice");
        assert!(!b.active());
        assert_eq!(b.asked(), []);
    }
}

// Factor: outcome=heldRefused, qsoAtChoice=withStation, operatorChoice=cqButton; from the requirement
// Proves: TC-010-020-P
#[test]
fn a_cq_held_and_refused_shows_the_reason_without_a_callsign() {
    let mut b = held_and_refused(Bench::cq_button, Bench::completes);
    assert_eq!(b.asked(), [Asked::StartCq]);
    assert_eq!(b.waiting(), None);
    assert_eq!(b.held_refused(), refused(None, StartRefusal::SliceNotLive));
}

/// Whatever becomes of the next choice: it begins, is refused itself or is asked back.
// Factor: outcome=heldRefusedThenChoice, qsoAtChoice=withStation
// Proves: TC-010-020-P
#[test]
fn the_next_choice_ends_the_held_start_refused() {
    type Next = fn(&mut Bench);
    let nexts: [(&str, bool, Next); 5] = [
        ("a call begins", true, |b| b.choose(cq(THIRD))),
        ("a CQ begins", true, |b| b.cq_button()),
        ("a call is refused", false, |b| b.choose(cq(THIRD))),
        ("a CQ is refused", false, |b| b.cq_button()),
        ("a call is asked back", true, |b| {
            b.choose_in(RxFrequency, cq(THIRD), true, false);
        }),
    ];
    for (what, slice_live, next) in nexts {
        let mut b = held_and_refused(|b| b.choose(cq(OTHER)), Bench::completes);
        assert!(b.held_refused().is_some(), "{what}");
        b.slice_live(slice_live);
        next(&mut b);
        assert_eq!(b.held_refused(), None, "{what}");
        assert_eq!(b.waiting(), None, "{what}");
    }
}

// Factor: outcome=namesNoStation, qsoAtChoice=withStation
// Proves: TC-010-020-N
#[test]
fn a_message_that_names_no_station_is_refused_during_a_qso_and_leaves_the_start_held() {
    for list in [BandActivity, RxFrequency] {
        let mut b = Bench::in_a_qso();
        let answer = Asked::Refused(list, StartRefusal::StationNotCallable);
        b.choose_in(list, free_text("TNX BOB 73"), false, false);
        assert_eq!(b.asked(), std::slice::from_ref(&answer), "none held");
        assert_eq!(b.waiting(), None);
        b.choose(cq(OTHER));
        b.choose_in(list, free_text("TNX BOB 73"), false, false);
        assert_eq!(b.asked(), [answer]);
        assert_eq!(b.waiting(), held(Some(OTHER)));
        assert_eq!(b.held_refused(), None);
        assert_eq!(b.other().as_deref(), Some(HIS), "the QSO goes on");
        b.completes();
        assert_eq!(b.asked(), [called(OTHER)]);
    }
}
