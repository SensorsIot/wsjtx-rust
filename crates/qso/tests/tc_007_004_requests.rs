//! TC-007-004 "Requests and their ends". Base run: a QSO completes while its message has not changed.

mod common;

use common::*;
use wsjt_rust_settings::SettingChange;

// Proves: TC-007-004-P
#[test]
fn the_message_is_present_until_the_qso_completes() {
    let mut b = Bench::in_state(State::Signoff);
    let tx5 = Some("K1ABC HB9BLA 73".to_string());
    assert_eq!(b.text(), tx5);
    let period = b.next_period(Odd);
    b.to(period);
    assert_eq!(b.text(), tx5, "until its transmission starts");
    assert_eq!(b.take(), []);
    b.transmit();
    assert_eq!(b.text(), None);
    let calls = b.take();
    let given = calls.iter().filter(|c| matches!(c, Call::Message(..)));
    assert_eq!(given.collect::<Vec<_>>(), [&NO_MESSAGE]);
}

// Factor: sendingEnd=halt
// Proves: TC-007-004-P
#[test]
fn a_halt_takes_the_message_away() {
    let mut b = Bench::in_state(State::RogerSignalReport);
    assert!(b.text().is_some());
    b.halt();
    assert_eq!(b.text(), None);
    assert_eq!(b.take()[0], NO_MESSAGE);
}

// Factor: requestChange=changed
// Proves: TC-007-004-P
#[test]
fn a_changed_message_is_given_transmit_once_with_its_state() {
    let mut b = Bench::in_state(State::RogerSignalReport);
    b.hear(to_me("RR73"));
    let tx5 = "K1ABC HB9BLA 73";
    assert_eq!(b.take(), [message_call(tx5, Some(HIS))]);
    b.to(b.now() + 1_000);
    assert_eq!(b.take(), []);
    b.transmit();
    assert_eq!(completed(&b.take()).len(), 1);
    assert_eq!(b.text(), None);
}

// Factor: requestChange=changedAfterLimit, sendingEnd=halt
// Proves: TC-007-004-N
#[test]
fn a_sending_halted_at_the_limit_stays_halted_when_the_hound_ends_and_auto_goes_on() {
    let mut b = Bench::with(|s| {
        s.values.activity = Activity::Hound;
        s.settings.push(SettingChange::RepetitionLimit(1));
    });
    b.call(his_cq());
    b.transmit();
    assert_eq!(b.text(), None, "the limit is reached");
    assert!(b.active());
    assert!(b.limit_reached());
    b.take();
    b.set_activity(Activity::None);
    assert_eq!(b.text(), None, "the Hound ends");
    assert!(b.limit_reached(), "the Hound ends");
    b.set_auto(true);
    b.to(b.now() + MINUTE_MS);
    assert_eq!(b.text(), None, "under Auto");
    assert!(b.limit_reached(), "under Auto");
    assert!(b.active());
    b.halt();
    assert!(!b.limit_reached(), "it ends with the QSO");
    let calls = b.take();
    assert_eq!(ended(&calls), [false]);
    let messages = |c: &&Call| matches!(c, Call::Message(Some(_), _));
    assert_eq!(calls.iter().filter(messages).count(), 0);
}

// Factor: requestChange=changedAfterLimit, sendingEnd=halt; another activity gives the message another text, from the requirement
// Proves: TC-007-004-N
#[test]
fn a_message_made_anew_after_the_limit_is_not_sent_and_leaves_the_limit_reached() {
    let anew = Some("K1ABC HB9BLA JN47".to_string());
    let mut sending = Bench::in_state(State::SignalReport);
    assert_ne!(sending.text(), anew);
    sending.set_activity(Activity::NaVhf);
    assert_eq!(sending.text(), anew, "a QSO that sends changes its message");
    let limit = |s: &mut Start| s.settings.push(SettingChange::RepetitionLimit(1));
    let mut b = Bench::in_state_with(State::SignalReport, limit);
    b.transmit();
    assert!(b.limit_reached());
    b.set_activity(Activity::NaVhf);
    b.to(b.now() + MINUTE_MS);
    assert_eq!(b.text(), None);
    assert!(b.limit_reached());
    assert!(b.active());
}

// Factor: requestChange=changedAfterLimit, sendingEnd=halt; each way to begin again, from the requirement
// Proves: TC-007-004-P
#[test]
fn a_sending_halted_at_the_limit_begins_again_by_a_counted_message_or_a_new_start() {
    let limit = |s: &mut Start| s.settings.push(SettingChange::RepetitionLimit(1));
    let mut b = Bench::in_state_with(State::Replying, limit);
    b.transmit();
    assert_eq!(b.text(), None);
    b.hear(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    b.transmit();
    assert_eq!(b.text(), None);
    b.halt();
    b.call(his_cq());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
}
