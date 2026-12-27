//! TC-111-016 "The Hound halted at a limit". Base run: a Hound calls the Fox, who does not answer,
//! until its calling limit. HIS is the Fox.

mod common;

use common::*;
use wsjt_rust_qso::hound_limits::{CALLING_MS, REPLY_PERIODS};

const TX3: &str = "K1ABC HB9BLA R-07";

/// A Hound that calls the Fox; its QSO starts now.
fn calling() -> Bench {
    let mut b = Bench::under(Activity::Hound);
    b.call(his_cq());
    assert_eq!(b.step(), State::Replying.step());
    b
}

/// The same, halted at its calling limit.
fn halted_at_the_calling_limit() -> Bench {
    let mut b = calling();
    b.to(b.now() + CALLING_MS);
    assert_halted_by_the_hound(&b, State::Replying);
    b
}

/// The message stays until this time after `from` and is absent from then on; the QSO stays active
/// in this state.
#[track_caller]
fn halts_after(b: &mut Bench, from: i64, limit_ms: i64, state: State) {
    b.to(from + limit_ms - 1);
    assert!(b.text().is_some(), "1 ms before the limit");
    assert!(!b.hound_limit_reached(), "1 ms before the limit");
    b.to(from + limit_ms);
    assert_halted_by_the_hound(b, state);
}

/// A Hound's limit has halted the sending in this state, and the controls are given that.
#[track_caller]
fn assert_halted_by_the_hound(b: &Bench, state: State) {
    assert_eq!(b.text(), None);
    assert!(b.hound_limit_reached());
    assert!(b.active());
    assert_eq!(b.step(), state.step());
}

/// The QSO sends Tx3 again after a limit.
#[track_caller]
fn assert_sends_tx3(b: &Bench) {
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.text().as_deref(), Some(TX3));
    assert!(!b.hound_limit_reached(), "a message to send again");
}

// Proves: TC-111-016
#[test]
fn a_hound_s_calls_halt_at_the_calling_limit() {
    let mut b = calling();
    let start = b.now();
    halts_after(&mut b, start, CALLING_MS, State::Replying);
    b.to(b.now() + MINUTE_MS);
    assert_halted_by_the_hound(&b, State::Replying);
    assert_eq!(ended(&b.take()), [false; 0]);
}

// Proves: TC-111-016
#[test]
fn tx3_halts_at_the_reply_limit_which_each_report_starts_again() {
    let mut b = calling();
    b.hear(to_me("-12"));
    b.to(b.now() + 5 * b.period_ms());
    b.hear(to_me("-10"));
    let counted = b.now();
    let limit = REPLY_PERIODS * b.period_ms();
    halts_after(&mut b, counted, limit, State::RogerSignalReport);
    b.hear(to_me("-10"));
    assert_sends_tx3(&b);
    let counted = b.now();
    halts_after(&mut b, counted, limit, State::RogerSignalReport);
}

// Proves: TC-111-016
#[test]
fn a_new_qso_runs_a_calling_limit_of_its_own() {
    let mut b = calling();
    b.to(b.now() + CALLING_MS - 2 * b.period_ms());
    b.call(his_cq());
    let start = b.now();
    halts_after(&mut b, start, CALLING_MS, State::Replying);
    b.call(his_cq());
    assert!(b.text().is_some(), "a start after the limit");
    assert!(!b.hound_limit_reached(), "a start after the limit");
}

// Factor: trigger=houndAfterStart
// Proves: TC-111-016-E
#[test]
fn the_calling_limit_runs_from_when_hound_came_into_force() {
    let mut b = Bench::in_state(State::Replying);
    b.to(b.now() + CALLING_MS + MINUTE_MS);
    assert!(b.text().is_some(), "no Hound, no limit");
    b.set_activity(Activity::Hound);
    let from = b.now();
    halts_after(&mut b, from, CALLING_MS, State::Replying);
}

// Proves: TC-111-016
#[test]
fn a_report_after_the_calling_limit_goes_on_with_tx3() {
    let mut b = halted_at_the_calling_limit();
    b.hear(to_me("-12"));
    assert_sends_tx3(&b);
}

// Proves: TC-111-016
#[test]
fn a_sending_a_limit_of_the_hound_halted_stays_halted_by_it_when_the_hound_ends() {
    let mut b = halted_at_the_calling_limit();
    b.set_activity(Activity::None);
    b.to(b.now() + MINUTE_MS);
    assert_halted_by_the_hound(&b, State::Replying);
    b.halt();
    assert!(!b.active());
    assert!(!b.hound_limit_reached(), "the QSO ended");
}

// Proves: TC-111-016
#[test]
fn a_report_after_the_calling_limit_and_the_end_of_the_hound_goes_on_with_tx3() {
    let mut b = halted_at_the_calling_limit();
    b.set_activity(Activity::None);
    b.hear(to_me("-12"));
    assert_sends_tx3(&b);
}

// Proves: TC-111-016
#[test]
fn the_same_report_after_the_reply_limit_and_the_end_of_the_hound_changes_nothing() {
    let mut b = Bench::under(Activity::Hound);
    b.call(to_me("-12"));
    let (counted, limit) = (b.now(), REPLY_PERIODS * b.period_ms());
    halts_after(&mut b, counted, limit, State::RogerSignalReport);
    b.set_activity(Activity::None);
    assert_halted_by_the_hound(&b, State::RogerSignalReport);
    b.take();
    b.hear(to_me("-12"));
    assert_halted_by_the_hound(&b, State::RogerSignalReport);
    b.to(b.now() + MINUTE_MS);
    assert_halted_by_the_hound(&b, State::RogerSignalReport);
    assert_eq!(b.take(), []);
    // A message that moves the QSO ends it.
    b.hear(to_me("RR73"));
    assert_eq!(b.step(), State::Signoff.step());
    assert!(b.text().is_some());
    assert!(!b.hound_limit_reached(), "a message to send again");
}
