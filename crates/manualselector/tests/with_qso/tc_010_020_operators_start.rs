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
    b.choose(cq(HIS));
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.waiting(), None);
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
fn a_second_press_of_cq_during_the_cq_changes_nothing() {
    let mut b = Bench::new();
    b.cq_button();
    let text = b.shack.borrow().text();
    b.cq_button();
    assert!(b.active());
    assert_eq!(b.shack.borrow().text(), text);
    assert_eq!(b.waiting(), None);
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

// Factor: qsoAtChoice=notActive; the station's slice not live, from the requirement
// Proves: TC-010-020-N
#[test]
fn a_start_given_on_while_the_slice_is_not_live_is_gone() {
    let mut b = Bench::new();
    let slice_live = |b: &Bench, live| b.shack.borrow().values.borrow_mut().slice_live = live;
    slice_live(&b, false);
    b.choose(cq(HIS));
    assert!(!b.active());
    assert_eq!(b.waiting(), None);
    b.asked();
    slice_live(&b, true);
    b.halt_cause(None);
    b.shack.borrow_mut().run();
    assert_eq!(b.asked(), []);
    assert!(!b.active());
}
