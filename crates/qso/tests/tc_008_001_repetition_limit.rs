//! TC-008-001 "The repetition limit and its reset". Base run: a QSO whose message goes unanswered
//! reaches the repetition limit while Auto is off.

mod common;

use common::*;
use wstx_settings::SettingChange;

const LIMIT: i64 = 3;

fn limited(s: &mut Start) {
    s.settings.push(SettingChange::RepetitionLimit(LIMIT));
}

/// The message goes on the air up to the limit; it is present until the last of these starts.
#[track_caller]
fn reaches_the_limit(b: &mut Bench) {
    let text = b.text();
    for count in 1..=LIMIT {
        assert_eq!(b.text(), text, "before transmission {count}");
        b.transmit();
    }
    assert_eq!(b.text(), None, "from the start of transmission {LIMIT}");
}

// Proves: TC-008-001-P
#[test]
fn the_transmission_after_the_limit_is_never_sent_and_the_qso_stays_active() {
    let mut b = Bench::in_state_with(State::Replying, limited);
    reaches_the_limit(&mut b);
    let dialogue = b.qso.dialogue().to_vec();
    assert_eq!(dialogue.last().expect("Tx1").count, LIMIT as u32);
    b.to(b.now() + 5 * MINUTE_MS);
    assert_eq!(b.text(), None);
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
        assert!(b.text().is_some());
        b.save(SettingChange::RepetitionLimit(lowered));
        assert_eq!(b.text(), None, "a limit of {lowered} at a count of 2");
        assert!(b.active());
    }
}

// Factor: trigger=limitLoweredWhileWaiting; a limit above the count, and one raised after the halt; from the requirement
// Proves: TC-008-001-N
#[test]
fn a_limit_above_the_count_halts_nothing_and_a_raised_one_begins_nothing() {
    let mut b = Bench::in_state_with(State::Replying, |s| {
        s.settings.push(SettingChange::RepetitionLimit(4));
    });
    b.transmit();
    b.transmit();
    b.save(SettingChange::RepetitionLimit(3));
    assert!(b.text().is_some(), "a limit of 3 at a count of 2");
    b.transmit();
    assert_eq!(b.text(), None);
    b.save(SettingChange::RepetitionLimit(9));
    assert_eq!(b.text(), None, "no setting begins a new count");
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
    // His RR73 gives Tx5, which is not sent; his report gives the same Tx3 again.
    b.hear(to_me("RR73"));
    b.hear(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    b.transmit();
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
    b.transmit();
    assert_eq!(b.text(), None);
    b.hear(to_me("-12"));
    assert_eq!(b.text(), None, "the same message stays halted");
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
    b.call(his_cq());
    reaches_the_limit(&mut b);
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
        }
    }
}
