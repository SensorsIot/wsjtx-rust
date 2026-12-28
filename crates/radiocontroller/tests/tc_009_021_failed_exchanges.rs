//! TC-009-021: which failed exchanges leave the radio link and which end it ('CL-008-06', 'CL-008-17').

mod common;

use common::radio::{Does, X};
use common::{Setup, World, A, STEP_MS};
use wsjt_rust_radiocontroller::{cat_link, link_times, ExchangeFailure, RadioNotReady};
use wsjt_rust_transmit::TransmitterUse;

const FAILED_READINGS: usize = cat_link::FAILED_READINGS as usize;

#[track_caller]
fn until_missing(w: &mut World) {
    w.until("the link missing", 10_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
}

// Mixed CAT failures must still expose a dead link so the shack stops relying on stale
// readings.
// Proves: TC-009-021
#[test]
fn failed_readings_of_different_ends_count_in_one_row() {
    let mut w = World::linked(Setup::cat());
    for failure in [ExchangeFailure::Rejected, ExchangeFailure::Protocol] {
        w.radio.once(X::ReadFrequency, Does::Fails(failure));
    }
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    let mark = w.mark();
    until_missing(&mut w);
    assert_eq!(w.count(mark, X::ReadFrequency), FAILED_READINGS);
    assert_eq!(w.halt_causes(mark), []);
}

/// The link was there all the time since the mark, and no fault began.
#[track_caller]
fn stayed(w: &World, mark: usize) {
    assert_eq!(w.kinds_of(mark, &[X::Close, X::Open]), []);
    assert_eq!(w.rc.retry_after_ms(), None);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
}

// An answered poll must break the run of failures so isolated losses do not disconnect a
// working radio.
// Proves: TC-009-021
#[test]
fn an_answered_reading_begins_the_row_of_failed_ones_anew() {
    let mut w = World::linked(Setup::cat());
    let fail = FAILED_READINGS - 1;
    w.radio.times(X::ReadFrequency, Does::NoAnswer, fail);
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(5));
    w.radio.times(X::ReadFrequency, Does::NoAnswer, fail);
    let mark = w.mark();
    w.run_ms(10_000);
    let ends = w.ends_of(mark, X::ReadFrequency);
    let failed: Vec<bool> = ends.iter().map(|(_, end)| end.is_err()).collect();
    assert_eq!(failed[..6], [true, true, false, true, true, false]);
    stayed(&w, mark);
}

// A failed port must be closed promptly so the shack can reconnect to the radio.
// Proves: TC-009-021
#[test]
fn a_port_that_fails_under_a_poll_ends_the_link_and_is_closed() {
    let mut w = World::linked(Setup::cat());
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.once(X::ReadFrequency, port_failed);
    let mark = w.mark();
    until_missing(&mut w);
    let first = link_times::FIRST_RETRY_SECONDS * 1000;
    assert_eq!(w.rc.retry_after_ms(), Some(first));
    w.until("the close", 1000, |w| w.rc.link_closed());
    assert_eq!(w.kinds(mark).last(), Some(&X::Close));
    assert_eq!(
        w.count(mark, X::ReadFrequency),
        1,
        "no exchange is repeated"
    );
    assert_eq!(w.halt_causes(mark), []);
}

/// The link has gone missing without a fault.
#[track_caller]
fn missing_without_a_fault(w: &World, mark: usize) {
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// An unanswered dial change must stop the link because the radio may have changed frequency.
// Proves: TC-009-021
#[test]
fn a_set_command_that_gets_no_answer_ends_the_link_at_its_first_failure() {
    let not_understood = Does::Fails(ExchangeFailure::Protocol);
    for does in [Does::NoAnswer, not_understood] {
        let mut w = World::linked(Setup::cat());
        w.radio.once(X::SetFrequency, does.clone());
        let mark = w.mark();
        w.choose_band(A, "40m");
        w.until("the link missing", 3000, |w| w.link_missing());
        assert_eq!(w.count(mark, X::SetFrequency), 1, "{does:?}");
        assert_eq!(w.logged(mark).len(), 1, "{does:?}");
        missing_without_a_fault(&w, mark);
    }
}

/// Runs until the call of this exchange, which hangs, has ended its exchange, and gives when.
#[track_caller]
fn until_its_end(w: &mut World, mark: usize, of: X) -> i64 {
    w.until("the end of the exchange", 40_000, |w| {
        !w.ends_of(mark, of).is_empty()
    });
    w.ends_of(mark, of)[0].0
}

// A stuck Hamlib call must make the radio unavailable before the shack sends another
// command.
// Proves: TC-009-021
#[test]
fn a_call_that_never_returns_ends_the_link_its_longest_time_after_the_exchange() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadFrequency, Does::CallHangs);
    let mark = w.mark();
    until_its_end(&mut w, mark, X::ReadFrequency);
    let held = w.mark();
    w.run_ms(link_times::CONNECT_MAX_MS - 2 * STEP_MS);
    assert_eq!(w.not_ready(), []);
    w.run_ms(4 * STEP_MS);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    w.run_ms(2 * link_times::CONNECT_MAX_MS);
    assert_eq!(w.exchanges(held), [], "the call runs on");
    assert_eq!(w.halt_causes(mark), []);
    w.radio.call_returns();
    w.run_ms(2 * STEP_MS);
    assert_eq!(w.kinds(held), [X::Close], "at once when the call returned");
}

// Missed meter readings alone must leave an ordinary Tune available to the operator.
// Proves: TC-009-021
#[test]
fn readings_that_fail_one_after_the_other_leave_the_link_and_the_tone() {
    let mut w = World::linked(Setup::cat().direct());
    w.tone_for(A, TransmitterUse::ForTune);
    w.radio.always(X::ReadMeter, Does::NoAnswer);
    let mark = w.mark();
    let more = cat_link::FAILED_READINGS as usize + 1;
    w.until("the failed readings", 20_000, |w| {
        w.ends_of(mark, X::ReadMeter).len() == more
    });
    w.run_ms(1000);
    assert!(w.ends_of(mark, X::ReadMeter).iter().all(|e| e.1.is_err()));
    assert_eq!(w.count(mark, X::Close), 0);
    assert_eq!(w.not_ready(), []);
    assert!(w.radio.transmitting());
}
