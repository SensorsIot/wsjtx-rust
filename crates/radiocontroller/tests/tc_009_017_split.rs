//! TC-009-017: the shift of a split operation confirmed before the key, and set back after it
//! ('CL-008-13').

mod common;

use common::radio::{Does, USB_DATA, X};
use common::{Setup, World, A, DIAL_20M_FT8};
use wsjt_rust_radiocontroller::{
    ExchangeFailure, HaltCause, HamlibExchange, RadioNotReady, SplitOperation,
};
use wsjt_rust_transmit::TransmitterUse::ForMessage;

/// A Tx offset whose shift is SHIFT_HZ.
const TX_OFFSET_HZ: f64 = 2400.0;
const SHIFT_HZ: i64 = 500;
const SHIFTED_HZ: f64 = DIAL_20M_FT8 + SHIFT_HZ as f64;
const REFUSED: Does = Does::Fails(ExchangeFailure::Rejected);
/// Every exchange that keys the radio or moves where it transmits.
const COURSE: [X; 5] = [
    X::SetFrequency,
    X::SetSecondVfo,
    X::Key,
    X::Release,
    X::Close,
];

fn setup(split: SplitOperation) -> Setup {
    Setup::cat().with(|s| s.split = split).direct()
}

fn linked(split: SplitOperation) -> World {
    World::linked(setup(split))
}

fn ask(w: &mut World) {
    w.request_at(A, ForMessage, TX_OFFSET_HZ);
}

#[track_caller]
fn keyed(split: SplitOperation) -> World {
    let mut w = linked(split);
    ask(&mut w);
    w.until_keyed();
    w
}

fn dial(w: &World) -> f64 {
    w.radio.state.borrow().dial_hz
}

fn course(w: &World, mark: usize) -> Vec<X> {
    w.kinds_of(mark, &COURSE)
}

fn place(kinds: &[X], of: X) -> usize {
    let place = kinds.iter().position(|x| *x == of);
    place.unwrap_or_else(|| panic!("{of:?} in {kinds:?}"))
}

// Proves: TC-009-017-P
#[test]
fn rig_sets_and_confirms_the_second_vfo_before_the_key() {
    let mut w = linked(SplitOperation::Rig);
    let mark = w.mark();
    ask(&mut w);
    w.until_keyed();
    assert_eq!(w.approvals(mark, A), [SHIFT_HZ]);
    let kinds = w.kinds(mark);
    let key = place(&kinds, X::Key);
    let set = place(&kinds, X::SetSecondVfo);
    // The reading before the set (CL-044-09 step 1) and its readback after it (step 5).
    let read = place(&kinds, X::ReadSecondVfo);
    let readback = kinds[set..].iter().position(|x| *x == X::ReadSecondVfo);
    let readback = set + readback.unwrap_or_else(|| panic!("a readback in {kinds:?}"));
    assert!(read < set && readback < key, "{kinds:?}");
    assert!(place(&kinds, X::SetSecondVfoRadioMode) < key, "{kinds:?}");
    let radio = w.radio.state.borrow();
    assert_eq!(radio.second_vfo_hz, SHIFTED_HZ);
    assert_eq!(radio.second_radio_mode, Some(USB_DATA));
    assert_eq!(radio.dial_hz, DIAL_20M_FT8);
}

// Factor: splitChosen=noSplit
// Proves: TC-009-017-P
#[test]
fn without_a_split_the_key_goes_alone() {
    let mut w = linked(SplitOperation::NoSplit);
    let mark = w.mark();
    ask(&mut w);
    w.until_keyed();
    assert_eq!(w.approvals(mark, A), [0]);
    assert_eq!(course(&w, mark), [X::Key]);
    assert_eq!(w.count(mark, X::SetSecondVfoRadioMode), 0);
}

// Factor: splitChosen=fakeIt
// Proves: TC-009-017-P
#[test]
fn fake_it_moves_the_dial_for_the_key_and_sets_it_back_after_the_release() {
    let mut w = linked(SplitOperation::FakeIt);
    let mark = w.mark();
    ask(&mut w);
    w.until_keyed();
    assert_eq!(w.approvals(mark, A), [SHIFT_HZ]);
    assert_eq!(dial(&w), SHIFTED_HZ);
    let kinds = w.kinds_of(mark, &[X::SetFrequency, X::ReadFrequency, X::Key]);
    let shift = place(&kinds, X::SetFrequency);
    let confirmed = [X::SetFrequency, X::ReadFrequency, X::Key];
    assert_eq!(kinds[shift..shift + 3], confirmed);
    for _ in 0..30 {
        w.run_ms(100);
        let slice = w.slice(A);
        assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    }
    w.release(A, false);
    w.until("the dial set back", 2000, |w| dial(w) == DIAL_20M_FT8);
    let back = [X::SetFrequency, X::Key, X::Release, X::SetFrequency];
    assert_eq!(course(&w, mark), back);
    w.run_ms(2000);
    assert_eq!(course(&w, mark), back);
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    assert_eq!(w.not_ready(), []);
}

// Factor: shiftCourse=notConfirmed
// Proves: TC-009-017-P
#[test]
fn a_shift_the_radio_refuses_is_a_key_that_fails() {
    let mut w = linked(SplitOperation::Rig);
    w.radio.once(X::SetSecondVfo, REFUSED);
    let mark = w.mark();
    ask(&mut w);
    w.run_ms(3000);
    assert_eq!(course(&w, mark), [X::SetSecondVfo, X::Release]);
    assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed]);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
}

/// A reading of the shift before a key is not made again: the first one without an answer, or not
/// understood, ends the link, before the set and after it.
// Factor: shiftCourse=notConfirmed; from the requirement
// Proves: TC-009-017-N
#[test]
fn a_failed_reading_of_the_shift_before_a_key_ends_the_link_and_keys_nothing() {
    let not_understood = Does::Fails(ExchangeFailure::Protocol);
    let shifts = [
        (SplitOperation::Rig, X::ReadSecondVfo, X::SetSecondVfo),
        (SplitOperation::FakeIt, X::ReadFrequency, X::SetFrequency),
    ];
    for (split, read, set) in shifts {
        for does in [Does::NoAnswer, not_understood.clone()] {
            for sets in [0, 1] {
                let shown = format!("{split:?} {does:?} after {sets} sets");
                let mut w = linked(split);
                let mark = w.mark();
                ask(&mut w);
                if sets == 1 {
                    w.until("the set", 1000, |w| w.count(mark, set) == 1);
                }
                w.radio.once(read, does.clone());
                w.until("the link missing", 3000, |w| w.link_missing());
                assert_eq!(w.count(mark, set), sets, "{shown}");
                assert_eq!(w.count(mark, X::Key), 0, "{shown}");
                assert_eq!(w.logged(mark).len(), 1, "{shown}");
            }
        }
    }
}

// Factor: splitChosen=fakeIt shiftCourse=fakeItNotConfirmed
// Proves: TC-009-017-P
#[test]
fn a_dial_whose_shift_is_refused_is_read_not_set_after_the_release_of_the_halt() {
    let mut w = linked(SplitOperation::FakeIt);
    w.radio.once(X::SetFrequency, REFUSED);
    let mark = w.mark();
    ask(&mut w);
    w.run_ms(3000);
    assert_eq!(course(&w, mark), [X::SetFrequency, X::Release]);
    let kinds = w.kinds(mark);
    let release = place(&kinds, X::Release);
    let read = kinds[release..].contains(&X::ReadFrequency);
    assert!(read, "the dial read after the release: {kinds:?}");
    assert_eq!(dial(&w), DIAL_20M_FT8);
    assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed]);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
}

// Factor: splitChosen=fakeIt shiftCourse=keyDropped
// Proves: TC-009-017-P
#[test]
fn a_shift_whose_key_is_dropped_is_set_back_at_once() {
    let mut w = linked(SplitOperation::FakeIt);
    let mark = w.mark();
    ask(&mut w);
    w.until("the shift", 1000, |w| w.count(mark, X::SetFrequency) == 1);
    w.release(A, false);
    w.run_ms(2000);
    assert_eq!(course(&w, mark), [X::SetFrequency, X::SetFrequency]);
    assert_eq!(dial(&w), DIAL_20M_FT8);
    assert_eq!(w.not_ready(), []);
}

// Factor: splitChosen=fakeIt shiftCourse=releasedLater
// Proves: TC-009-017-P
#[test]
fn the_dial_is_set_back_only_after_the_release_that_is_confirmed() {
    let mut w = keyed(SplitOperation::FakeIt);
    w.radio.once(X::Release, REFUSED);
    let mark = w.mark();
    w.release(A, false);
    w.run_ms(3000);
    let back = [X::Release, X::Release, X::SetFrequency];
    assert_eq!(course(&w, mark), back);
    assert_eq!(dial(&w), DIAL_20M_FT8);
}

// Factor: splitChosen=fakeIt shiftCourse=linkMissingWhileShifted
// Proves: TC-009-017-P
#[test]
fn the_next_link_sets_back_a_dial_left_shifted() {
    let mut w = keyed(SplitOperation::FakeIt);
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.once(X::ReadMeter, port_failed);
    let mark = w.mark();
    w.waveform(A, 6000, 0);
    w.until("the link closed", 10_000, |w| w.rc.link_closed());
    assert_eq!(course(&w, mark), [X::Close]);
    assert_eq!(dial(&w), SHIFTED_HZ);
    let mark = w.mark();
    w.until("the dial set back", 10_000, |w| dial(w) == DIAL_20M_FT8);
    assert_eq!(course(&w, mark), [X::Release, X::SetFrequency]);
}

// Factor: splitChosen=fakeIt shiftCourse=shackEndsWhileKeyed
// Proves: TC-009-017-P
#[test]
fn the_shacks_end_sets_the_dial_back_without_reading_it() {
    let mut w = keyed(SplitOperation::FakeIt);
    let mark = w.mark();
    w.shack_ends();
    w.until("the link closed", 2000, |w| w.rc.link_closed());
    assert_eq!(w.kinds(mark), [X::Release, X::SetFrequency, X::Close]);
    assert_eq!(dial(&w), DIAL_20M_FT8);
    assert!(!w.radio.transmitting());
}

// Factor: shiftCourse=secondVFOCannotBeRead
// Proves: TC-009-017-P
#[test]
fn a_second_vfo_that_cannot_be_read_is_set_before_every_key() {
    let mut w = World::new(setup(SplitOperation::Rig));
    let unavailable = Does::Fails(ExchangeFailure::Unavailable);
    w.radio.always(X::ReadSecondVfo, unavailable);
    w.link();
    let mark = w.mark();
    for _ in 0..2 {
        ask(&mut w);
        w.until_keyed();
        w.release(A, false);
        w.until_released();
    }
    let once = [X::SetSecondVfo, X::Key, X::Release];
    assert_eq!(course(&w, mark), [once, once].concat());
    assert_eq!(w.not_ready(), []);
}

// Factor: setsDataRadioMode=false
// Proves: TC-009-017-P
#[test]
fn a_radio_that_cannot_set_the_data_mode_gets_the_frequency_alone() {
    let mut w = World::new(setup(SplitOperation::Rig));
    w.radio.set(|r| {
        r.capabilities.data_mode_in_ranges = false;
        r.capabilities.data_mode_in_filters = false;
    });
    w.link();
    let mark = w.mark();
    ask(&mut w);
    w.until_keyed();
    assert_eq!(w.count(mark, X::SetSecondVfoRadioMode), 0);
    assert_eq!(course(&w, mark), [X::SetSecondVfo, X::Key]);
}

// Factor: shiftCourse=notConfirmed
// Proves: TC-009-017-N
#[test]
fn a_second_vfo_not_set_as_asked_keys_nothing() {
    // A RadioMode of the second VFO refused with its width is set once more without one
    // ('CL-044-09'); only a refusal of that one too is a shift not confirmed.
    for (on, does, times) in [
        (X::SetSecondVfoRadioMode, REFUSED, 2),
        (X::SetSecondVfo, Does::TakesOnly, 1),
    ] {
        let mut w = linked(SplitOperation::Rig);
        w.radio.times(on, does, times);
        let mark = w.mark();
        ask(&mut w);
        w.run_ms(3000);
        assert_eq!(w.count(mark, X::Key), 0, "{on:?}");
        assert_eq!(w.count(mark, on), times, "{on:?}");
        let fault = [RadioNotReady::KeyNotConfirmed];
        assert_eq!(w.not_ready(), fault, "{on:?}");
    }
}

// Factor: splitChosen=fakeIt
// Proves: TC-009-017-N
#[test]
fn a_dial_that_cannot_be_set_back_is_a_fault_of_its_slice() {
    let mut w = keyed(SplitOperation::FakeIt);
    w.radio.once(X::SetFrequency, REFUSED);
    let mark = w.mark();
    w.release(A, false);
    w.until("the fault", 3000, |w| w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
}

// Factor: splitChosen=fakeIt
// Proves: TC-009-017-P
#[test]
fn a_shift_is_set_back_also_when_the_split_is_another_by_then() {
    let mut w = keyed(SplitOperation::FakeIt);
    w.change(|s| s.split = SplitOperation::NoSplit);
    let mark = w.mark();
    w.release(A, false);
    w.run_ms(3000);
    assert_eq!(dial(&w), DIAL_20M_FT8);
    let dials = w.since(mark, |_, e| match e {
        common::Event::Exchange(HamlibExchange::SetFrequency(hz), _) => Some(*hz),
        _ => None,
    });
    assert_eq!(dials, [DIAL_20M_FT8]);
}
