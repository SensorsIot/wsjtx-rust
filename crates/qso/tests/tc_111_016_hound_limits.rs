//! TC-111-016 "The Hound halted at a limit". Base run: a Hound calls the Fox, who does not answer,
//! until its calling limit. HIS is the Fox.

mod common;

use common::*;
use wsjt_rust_qso::hound_limits::{CALLING_MS, REPLY_PERIODS};
use wsjt_rust_settings::SettingChange;

/// A Hound that calls the Fox; its QSO starts now.
fn calling() -> Bench {
    let mut b = Bench::under(Activity::Hound);
    b.call(his_cq());
    assert_eq!(b.step(), State::Replying.step());
    b
}

/// The message stays until this time after `from` and is absent from then on; the QSO stays active
/// in this state.
#[track_caller]
fn halts_after(b: &mut Bench, from: i64, limit_ms: i64, state: State) {
    b.to(from + limit_ms - 1);
    assert!(b.text().is_some(), "1 ms before the limit");
    b.to(from + limit_ms);
    assert_eq!(b.text(), None, "at the limit");
    assert!(b.active());
    assert_eq!(b.step(), state.step());
}

// Proves: TC-111-016-E
#[test]
fn a_hound_s_calls_halt_at_the_calling_limit() {
    let mut b = calling();
    let start = b.now();
    halts_after(&mut b, start, CALLING_MS, State::Replying);
    b.to(b.now() + MINUTE_MS);
    assert_eq!(b.text(), None);
    assert_eq!(ended(&b.take()), [false; 0]);
}

// Factor: trigger=replyLimit
// Proves: TC-111-016-E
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
    assert!(b.text().is_some(), "a report after the limit");
    let counted = b.now();
    halts_after(&mut b, counted, limit, State::RogerSignalReport);
}

// Factor: trigger=startDuringWait
// Proves: TC-111-016-E
#[test]
fn a_new_qso_runs_a_calling_limit_of_its_own() {
    let mut b = calling();
    b.to(b.now() + CALLING_MS - 2 * b.period_ms());
    b.halt();
    b.call(his_cq());
    let start = b.now();
    halts_after(&mut b, start, CALLING_MS, State::Replying);
    b.halt();
    b.call(his_cq());
    assert!(b.text().is_some(), "a start after the limit");
}

// Factor: trigger=repetitionLimit
// Proves: TC-111-016-P
#[test]
fn at_the_repetition_limit_of_tx3_the_hound_waits_in_replying_for_the_next_report() {
    let mut b = Bench::with(|s| {
        s.values.activity = Activity::Hound;
        s.settings.push(SettingChange::RepetitionLimit(2));
    });
    b.call(to_me("-12"));
    b.transmit();
    b.transmit();
    assert_eq!(b.text(), None);
    assert_eq!(b.step(), State::Replying.step());
    assert!(b.active());
    b.to(b.now() + MINUTE_MS);
    assert_eq!(b.text(), None, "no Tx1 either");
    b.hear(to_me("-12"));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(
        b.text().as_deref(),
        Some("K1ABC HB9BLA R-07"),
        "the same Tx3"
    );
    b.transmit();
    let last = b.qso.dialogue().last().expect("Tx3").clone();
    assert!(last.transmitted);
    assert_eq!(last.count, 1);
    assert!(b.text().is_some(), "a count of 1");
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

// Factor: trigger=reportAfterCallingLimit
// Proves: TC-111-016-P
#[test]
fn a_report_after_the_calling_limit_goes_on_with_tx3() {
    let mut b = calling();
    b.to(b.now() + CALLING_MS);
    assert_eq!(b.text(), None);
    b.hear(to_me("-12"));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
}
