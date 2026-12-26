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
/// in this state, and its repetition limit is not reached.
#[track_caller]
fn halts_after(b: &mut Bench, from: i64, limit_ms: i64, state: State) {
    b.to(from + limit_ms - 1);
    assert!(b.text().is_some(), "1 ms before the limit");
    assert!(!b.hound_limit_reached(), "1 ms before the limit");
    b.to(from + limit_ms);
    assert_halted_by_the_hound(b, state);
}

/// A Hound's limit has halted the sending in this state, and the controls are given that; the
/// repetition limit is not reached.
#[track_caller]
fn assert_halted_by_the_hound(b: &Bench, state: State) {
    assert_eq!(b.text(), None);
    assert_eq!(b.count(), None);
    assert!(b.hound_limit_reached());
    assert!(!b.limit_reached());
    assert!(b.active());
    assert_eq!(b.step(), state.step());
}

/// A Hound with this repetition limit has sent its Tx3 twice, with Auto on or off, and its reply
/// limit has halted it.
fn halted_at_the_reply_limit(repetition_limit: i64, auto_on: bool) -> Bench {
    let mut b = Bench::with(|s| {
        s.values.activity = Activity::Hound;
        s.values.auto_on = auto_on;
        s.settings
            .push(SettingChange::RepetitionLimit(repetition_limit));
    });
    b.call(to_me("-12"));
    let counted = b.now();
    b.transmit();
    b.transmit();
    let limit = REPLY_PERIODS * b.period_ms();
    halts_after(&mut b, counted, limit, State::RogerSignalReport);
    b
}

// Proves: TC-111-016-E
#[test]
fn a_hound_s_calls_halt_at_the_calling_limit() {
    let mut b = calling();
    let start = b.now();
    halts_after(&mut b, start, CALLING_MS, State::Replying);
    b.to(b.now() + MINUTE_MS);
    assert_halted_by_the_hound(&b, State::Replying);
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
    assert!(!b.hound_limit_reached(), "a report after the limit");
    let counted = b.now();
    halts_after(&mut b, counted, limit, State::RogerSignalReport);
}

// Factor: trigger=replyLimit; the count of the Tx3 of the Fox's next signal report, from the requirement
// Proves: TC-111-016-P
#[test]
fn a_report_after_the_reply_limit_begins_a_new_count_of_the_same_tx3() {
    let mut b = halted_at_the_reply_limit(3, false);
    b.hear(to_me("-12"));
    let tx3 = Some("K1ABC HB9BLA R-07".to_string());
    assert_eq!(
        b.qso
            .dialogue()
            .iter()
            .rfind(|e| e.transmitted)
            .map(|e| e.count),
        Some(2),
        "the same Tx3 was sent twice"
    );
    assert_eq!((b.text(), b.count()), (tx3.clone(), Some((0, 3))));
    b.transmit();
    assert_eq!((b.text(), b.count()), (tx3, Some((1, 3))));
}

// Factor: trigger=replyLimit; the repetition limit then lowered to the count and under it, from the requirement
// Proves: TC-111-016-N
#[test]
fn a_repetition_limit_lowered_after_the_reply_limit_is_not_reached() {
    for lowered in [2, 1] {
        let mut b = halted_at_the_reply_limit(3, false);
        b.save(SettingChange::RepetitionLimit(lowered));
        assert_halted_by_the_hound(&b, State::RogerSignalReport);
    }
}

// Factor: trigger=replyLimit; Auto then goes off with the count at the limit and above it, from the requirement
// Proves: TC-111-016-N
#[test]
fn auto_off_after_the_reply_limit_does_not_reach_the_repetition_limit() {
    for repetition_limit in [2, 1] {
        let mut b = halted_at_the_reply_limit(repetition_limit, true);
        b.set_auto(false);
        assert_halted_by_the_hound(&b, State::RogerSignalReport);
    }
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
    assert!(!b.hound_limit_reached(), "the QSO ended");
    b.call(his_cq());
    assert!(b.text().is_some(), "a start after the limit");
    assert!(!b.hound_limit_reached(), "a start after the limit");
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
    assert!(!b.limit_reached(), "a count of 1");
    b.transmit();
    assert_eq!(b.text(), None);
    assert!(b.limit_reached());
    assert_eq!(b.step(), State::Replying.step());
    assert!(b.active());
    b.to(b.now() + MINUTE_MS);
    assert_eq!(b.text(), None, "no Tx1 either");
    assert!(b.limit_reached());
    assert!(!b.hound_limit_reached(), "not the Hound's limit");
    b.hear(to_me("-12"));
    assert_eq!(b.count(), Some((0, 2)), "a new count");
    assert!(!b.limit_reached());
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

// Factor: trigger=repetitionLimit; the calling limit passes after it, from the requirement
// Proves: TC-111-016-N
#[test]
fn a_calling_limit_that_passes_after_the_repetition_limit_leaves_it_reached() {
    // Halted with Tx1, and with Tx3, after which the Hound waits in replying.
    for start in [his_cq(), to_me("-12")] {
        let mut b = Bench::with(|s| {
            s.values.activity = Activity::Hound;
            s.settings.push(SettingChange::RepetitionLimit(1));
        });
        let text = start.content.clone();
        b.call(start);
        let started = b.now();
        b.transmit();
        assert!(b.limit_reached(), "{text}");
        b.to(started + CALLING_MS + MINUTE_MS);
        assert!(b.limit_reached(), "{text}: after the calling limit");
        assert!(!b.hound_limit_reached(), "{text}: the first is the cause");
        assert_eq!((b.text(), b.step()), (None, State::Replying.step()));
        assert!(b.active());
    }
}

// Factor: trigger=houndAfterStart; the sending halted by the repetition limit before, from the requirement
// Proves: TC-111-016-N
#[test]
fn a_hound_that_comes_into_force_after_the_repetition_limit_reaches_no_limit_of_its_own() {
    let mut b = Bench::in_state_with(State::Replying, |s| {
        s.settings.push(SettingChange::RepetitionLimit(1));
    });
    b.transmit();
    assert!(b.limit_reached());
    b.set_activity(Activity::Hound);
    b.to(b.now() + CALLING_MS + MINUTE_MS);
    assert_eq!(b.text(), None);
    assert!(b.limit_reached(), "the limit that halted first");
    assert!(!b.hound_limit_reached());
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
    assert_halted_by_the_hound(&b, State::Replying);
    b.hear(to_me("-12"));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.count(), Some((0, b.repetition_limit())));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    assert!(!b.hound_limit_reached(), "a message to send again");
}

// Factor: trigger=houndEndsAfterLimit
// Proves: TC-111-016-P
#[test]
fn a_sending_a_limit_of_the_hound_halted_stays_halted_by_it_when_the_hound_ends() {
    let mut b = calling();
    b.to(b.now() + CALLING_MS);
    assert_halted_by_the_hound(&b, State::Replying);
    b.set_activity(Activity::None);
    b.to(b.now() + MINUTE_MS);
    assert_eq!(b.text(), None);
    assert!(b.hound_limit_reached());
    b.halt();
    assert!(!b.active());
    assert!(!b.hound_limit_reached(), "the QSO ended");
}

// Factor: trigger=houndEndsAfterReplyLimit
// Proves: TC-111-016-N
#[test]
fn the_same_report_after_the_reply_limit_and_the_end_of_the_hound_changes_nothing() {
    let mut b = halted_at_the_reply_limit(3, false);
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

// Factor: trigger=houndEndsAfterRepetitionLimit
// Proves: TC-111-016-P
#[test]
fn a_report_after_the_repetition_limit_and_the_end_of_the_hound_goes_on_with_tx3() {
    let mut b = Bench::with(|s| {
        s.values.activity = Activity::Hound;
        s.settings.push(SettingChange::RepetitionLimit(2));
    });
    b.call(to_me("-12"));
    b.transmit();
    b.transmit();
    b.set_activity(Activity::None);
    assert_eq!((b.text(), b.step()), (None, State::Replying.step()));
    assert!(b.limit_reached(), "the limit stays the cause");
    b.take();
    b.hear(to_me("-12"));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    assert_eq!(b.count(), Some((0, 2)), "a new count");
    assert!(!b.limit_reached() && !b.hound_limit_reached());
    assert_eq!(ended(&b.take()), [false; 0]);
}
