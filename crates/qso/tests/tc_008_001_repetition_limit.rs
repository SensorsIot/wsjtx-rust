//! TC-008-001 "The repetition limit and its reset". Base run: a QSO whose message goes unanswered
//! reaches the repetition limit while Auto is off.

mod common;

use common::*;
use wsjt_rust_settings::SettingChange;

const LIMIT: i64 = 3;

fn limited(s: &mut Start) {
    s.settings.push(SettingChange::RepetitionLimit(LIMIT));
}

/// The message, not sent yet, goes on the air up to the limit; it is present with its count until
/// the last of these starts, at which the limit is reached.
#[track_caller]
fn reaches_the_limit(b: &mut Bench) {
    let text = b.text();
    for sent in 0..LIMIT {
        assert_eq!(b.text(), text, "after {sent} transmissions");
        assert_eq!(b.count(), Some((sent as u32, LIMIT)));
        assert!(!b.limit_reached(), "after {sent} transmissions");
        b.transmit();
    }
    assert_limit_reached(b);
}

/// The repetition limit has halted the sending: no message, no count.
#[track_caller]
fn assert_limit_reached(b: &Bench) {
    assert_eq!(b.text(), None);
    assert_eq!(b.count(), None);
    assert!(b.limit_reached());
}

// Proves: TC-008-001-P
#[test]
fn the_transmission_after_the_limit_is_never_sent_and_the_qso_stays_active() {
    let mut b = Bench::in_state_with(State::Replying, limited);
    reaches_the_limit(&mut b);
    let dialogue = b.qso.dialogue().to_vec();
    assert_eq!(dialogue.last().expect("Tx1").count, LIMIT as u32);
    b.to(b.now() + 5 * MINUTE_MS);
    assert_limit_reached(&b);
    assert!(b.active());
    assert_eq!((b.step(), b.other().as_deref()), (1, Some(HIS)));
    assert_eq!(b.qso.dialogue(), dialogue);
    let calls = b.take();
    assert_eq!(ended(&calls), [false; 0]);
    let taken_away = |c: &&Call| matches!(c, Call::Message(None, _));
    assert_eq!(calls.iter().filter(taken_away).count(), 1, "{calls:?}");
}

// Factor: trigger=limitLoweredWhileWaiting
// Proves: TC-008-001-P
#[test]
fn a_limit_lowered_to_or_under_the_count_halts_at_once() {
    for lowered in [1, 2] {
        let mut b = Bench::in_state_with(State::Replying, limited);
        b.transmit();
        b.transmit();
        assert_eq!(b.count(), Some((2, LIMIT)));
        assert!(!b.limit_reached());
        b.save(SettingChange::RepetitionLimit(lowered));
        assert_eq!(b.text(), None, "a limit of {lowered} at a count of 2");
        assert_limit_reached(&b);
        assert!(b.active());
    }
}

// Factor: trigger=limitLoweredWhileWaiting; a limit changed above the count, from the requirement
// Proves: TC-008-001-E
#[test]
fn a_limit_changed_above_the_count_shows_at_once_and_halts_nothing() {
    let mut b = Bench::in_state_with(State::Replying, limited);
    b.transmit();
    b.transmit();
    let text = b.text();
    for changed in [9, LIMIT] {
        b.save(SettingChange::RepetitionLimit(changed));
        assert_eq!(b.count(), Some((2, changed)), "without a transmission");
        assert_eq!(b.text(), text, "a limit of {changed} at a count of 2");
        assert!(!b.limit_reached());
    }
    b.transmit();
    assert_limit_reached(&b);
}

// Factor: trigger=limitRaisedAfterHalt
// Proves: TC-008-001-N
#[test]
fn a_limit_raised_after_the_halt_begins_nothing_and_stays_reached() {
    let mut b = Bench::in_state_with(State::Replying, limited);
    reaches_the_limit(&mut b);
    b.save(SettingChange::RepetitionLimit(9));
    assert_limit_reached(&b);
    b.to(b.now() + MINUTE_MS);
    assert_limit_reached(&b);
    assert!(b.active());
}

/// A QSO under Auto whose message has gone on the air this often, more often than the limit
/// allows without Auto where the count is above it.
fn sent_under_auto(transmissions: i64) -> Bench {
    let mut b = Bench::in_state_with(State::Replying, |s| {
        limited(s);
        s.values.auto_on = true;
    });
    for _ in 0..transmissions {
        b.transmit();
    }
    assert!(b.text().is_some(), "Auto has no limit");
    b
}

// Factor: trigger=limitReached; Auto goes off with the count at the limit and above it, from the requirement
// Proves: TC-008-001-E
#[test]
fn auto_off_with_the_count_at_or_above_the_limit_reaches_it_at_once() {
    for transmissions in [LIMIT, LIMIT + 1] {
        let mut b = sent_under_auto(transmissions);
        assert!(!b.limit_reached(), "under Auto");
        b.set_auto(false);
        assert_limit_reached(&b);
        assert!(b.active(), "a count of {transmissions}");
    }
}

// Factor: trigger=limitReached; Auto goes on and off with the count under the limit, from the requirement
// Proves: TC-008-001-E
#[test]
fn the_count_under_the_limit_goes_with_auto_on_and_comes_back_with_auto_off() {
    let mut b = Bench::in_state_with(State::Replying, limited);
    b.transmit();
    let text = b.text();
    assert_eq!(b.count(), Some((1, LIMIT)));
    b.set_auto(true);
    assert_eq!((b.text(), b.count()), (text.clone(), None), "Auto on");
    b.transmit();
    b.set_auto(false);
    assert_eq!((b.text(), b.count()), (text, Some((2, LIMIT))), "Auto off");
    assert!(!b.limit_reached(), "one under the limit");
}

// Factor: trigger=newCount
// Proves: TC-008-001-P
#[test]
fn a_new_message_begins_a_new_count_and_a_new_entry() {
    let mut b = Bench::in_state_with(State::Replying, limited);
    reaches_the_limit(&mut b);
    b.hear(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    reaches_the_limit(&mut b);
    let own = b.qso.dialogue().iter().filter(|e| e.transmitted);
    let counts: Vec<u32> = own.map(|e| e.count).collect();
    assert_eq!(counts, [LIMIT as u32, LIMIT as u32]);
}

// Factor: trigger=newCount; a message that comes back, from the requirement
// Proves: TC-008-001-P
#[test]
fn a_message_sent_again_after_another_one_counts_from_one() {
    let mut b = Bench::in_state_with(State::RogerSignalReport, limited);
    b.transmit();
    b.transmit();
    assert_eq!(b.count(), Some((2, LIMIT)));
    // His RR73 gives Tx5, which is not sent; his report gives the same Tx3 again.
    b.hear(to_me("RR73"));
    assert_eq!(b.count(), Some((0, LIMIT)), "Tx5");
    b.hear(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    assert_eq!(b.count(), Some((0, LIMIT)), "Tx3 again");
    b.transmit();
    assert_eq!(b.count(), Some((1, LIMIT)));
    let last = b.qso.dialogue().last().expect("Tx3").clone();
    assert!(last.transmitted);
    assert_eq!(last.count, 1);
    b.transmit();
    assert!(b.text().is_some(), "a count of 2");
}

// Factor: trigger=newCount; a counted message that leaves the message as it is, from the requirement
// Proves: TC-008-001-N
#[test]
fn a_message_of_his_that_changes_nothing_begins_no_new_count() {
    let mut b = Bench::in_state_with(State::RogerSignalReport, limited);
    b.transmit();
    b.transmit();
    b.hear(to_me("-12"));
    assert!(b.text().is_some());
    assert_eq!(b.count(), Some((2, LIMIT)), "the count goes on");
    b.transmit();
    assert_eq!(b.text(), None);
    b.hear(to_me("-12"));
    assert_eq!(b.text(), None, "the same message stays halted");
    assert_limit_reached(&b);
}

// Factor: trigger=startFindingOff
// Factor: trigger=startFindingOff, whose=callingCQ; a call during the halted CQ, from the requirement
// Proves: TC-008-001-P
#[test]
fn a_start_after_the_limit_sends_with_a_count_of_its_own() {
    let mut b = Bench::in_state_with(State::Calling, limited);
    reaches_the_limit(&mut b);
    b.call(his_cq());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
    reaches_the_limit(&mut b);
    b.halt();
    assert!(!b.limit_reached(), "it ends with the QSO");
    b.call(his_cq());
    reaches_the_limit(&mut b);
}

/// The limit is reached in this state; then his message is counted.
fn heard_after_the_limit(state: State, call_first: bool, tail: &str) -> Bench {
    let mut b = Bench::in_state_with(state, |s| {
        limited(s);
        s.settings.push(SettingChange::CallFirst(call_first));
    });
    reaches_the_limit(&mut b);
    assert!(b.active());
    b.take();
    b.hear(to_me(tail));
    b
}

/// After the limit in this state his message lets the QSO go on in `next` with this text, which
/// is present until a limit of its own.
#[track_caller]
fn goes_on(state: State, tail: &str, next: State, text: &str) {
    let mut b = heard_after_the_limit(state, true, tail);
    assert_eq!(b.step(), next.step(), "{tail}");
    assert_eq!(b.text().as_deref(), Some(text), "{tail}");
    assert_eq!(ended(&b.take()), [false; 0], "{tail}");
    reaches_the_limit(&mut b);
}

// Factor: afterLimit=gridInReplying
// Proves: TC-008-001-P
#[test]
fn after_the_limit_his_grid_locator_lets_the_qso_go_on_with_tx2() {
    let text = "K1ABC HB9BLA -07";
    goes_on(State::Replying, "FN42", State::SignalReport, text);
}

// Factor: afterLimit=reportInReplying
// Proves: TC-008-001-P
#[test]
fn after_the_limit_his_report_lets_the_qso_go_on_with_tx3() {
    let text = "K1ABC HB9BLA R-07";
    goes_on(State::Replying, "-12", State::RogerSignalReport, text);
}

// Factor: afterLimit=reportInReplying, callFirst=off
// Proves: TC-008-001-P
#[test]
fn after_the_limit_the_qso_goes_on_with_call_1st_off_too() {
    let mut b = heard_after_the_limit(State::Replying, false, "-12");
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    assert_eq!(b.count(), Some((0, LIMIT)));
    assert!(!b.limit_reached());
    assert_eq!(ended(&b.take()), [false; 0]);
}

// Factor: afterLimit=rogerReportInSignalReport
// Proves: TC-008-001-P
#[test]
fn after_the_limit_his_r_and_report_lets_the_qso_go_on_with_tx4() {
    let text = "K1ABC HB9BLA RRR";
    goes_on(State::SignalReport, "R-12", State::Rogers, text);
}

/// After the limit in rogerSignalReport his message gives Tx5, whose start logs the QSO.
fn signs_off_after_the_limit(tail: &str) {
    let mut b = heard_after_the_limit(State::RogerSignalReport, true, tail);
    assert_eq!(b.step(), State::Signoff.step(), "{tail}");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"), "{tail}");
    assert_eq!(b.count(), Some((0, LIMIT)), "{tail}");
    assert!(!b.limit_reached(), "{tail}");
    assert_eq!(completed(&b.take()), [], "{tail}: before Tx5");
    b.transmit();
    let calls = b.take();
    assert_eq!(completed(&calls).len(), 1, "{tail}");
    assert_eq!(ended(&calls), [true], "{tail}");
}

// Factor: afterLimit=rrrInRogerSignalReport
// Proves: TC-008-001-P
#[test]
fn after_the_limit_his_rrr_gives_tx5_and_the_qso_is_logged() {
    signs_off_after_the_limit("RRR");
}

// Factor: afterLimit=rr73InRogerSignalReport
// Proves: TC-008-001-P
#[test]
fn after_the_limit_his_rr73_gives_tx5_and_the_qso_is_logged() {
    signs_off_after_the_limit("RR73");
}

// Factor: afterLimit=seventyThreeInRogerSignalReport
// Proves: TC-008-001-P
#[test]
fn after_the_limit_his_73_gives_tx5_and_the_qso_is_logged() {
    signs_off_after_the_limit("73");
}

// Factor: afterLimit=seventyThreeInRogers
// Proves: TC-008-001-P
#[test]
fn after_the_limit_with_tx4_his_73_completes_the_qso_and_nothing_is_sent() {
    let mut b = heard_after_the_limit(State::Rogers, true, "73");
    assert_eq!(b.text(), None);
    assert!(!b.active());
    assert!(!b.limit_reached(), "it ends with the QSO");
    let calls = b.take();
    assert_eq!(completed(&calls).len(), 1, "{calls:?}");
    assert_eq!(ended(&calls), [true]);
    let present = |c: &&Call| matches!(c, Call::Message(Some(_), _));
    assert_eq!(calls.iter().filter(present).count(), 0, "{calls:?}");
}

// Factor: whose=callingCQ
// Proves: TC-008-001-P
#[test]
fn a_cq_halts_at_the_limit_and_stays_active() {
    let mut b = Bench::in_state_with(State::Calling, limited);
    reaches_the_limit(&mut b);
    assert!(b.active());
    assert_eq!(ended(&b.take()), [false; 0]);
    b.hear(to_me("FN42"));
    assert_eq!(b.text(), None, "Call 1st answers only from a CQ that sends");
    assert_eq!(b.other(), None);
    assert_limit_reached(&b);
}

// Factor: underAuto=true
// Proves: TC-008-001-N
#[test]
fn no_limit_halts_a_qso_or_a_cq_under_auto() {
    for state in [State::Replying, State::Calling] {
        let mut b = Bench::in_state_with(state, |s| {
            limited(s);
            s.values.auto_on = true;
        });
        let text = b.text();
        for _ in 0..2 * LIMIT {
            b.transmit();
            assert_eq!(b.text(), text, "{state:?}");
            assert_eq!(b.count(), None, "{state:?}");
            assert!(!b.limit_reached(), "{state:?}");
        }
    }
}
