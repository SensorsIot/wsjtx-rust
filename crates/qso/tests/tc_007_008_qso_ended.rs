//! TC-007-008 "A QSO ended". Base run: HaltQSO while no QSO is active and no message is present.

mod common;

use common::*;
use wsjt_rust_settings::SettingChange;

// Proves: TC-007-008-N
#[test]
fn a_halt_without_a_qso_changes_nothing() {
    let mut b = Bench::new();
    b.halt();
    assert_eq!(b.take(), []);
    b.assert_not_started();
}

/// HaltQSO ends this QSO, unlogged; the next start is taken and has nothing of it.
fn halted(mut b: Bench, why: &str) {
    let parity = b.values.borrow().own_parity;
    let had_message = b.text().is_some();
    b.take();
    b.halt();
    let end = Call::Ended { was_logged: false };
    match had_message {
        true => assert_eq!(b.take(), [NO_MESSAGE, end], "{why}"),
        // Without a message transmit may still be told that the other station is gone.
        false => assert_eq!(ended(&b.take()), [false], "{why}"),
    }
    b.assert_not_started();
    assert_eq!(b.qso.dialogue(), []);
    assert_eq!(b.qso.qso_exchange_rcvd(), None);
    assert_eq!(b.qso.qso_exchange_sent(), None);
    assert_eq!(b.qso.busy_with(), None);
    assert_eq!(b.values.borrow().own_parity, parity, "the station keeps it");
    assert_eq!(b.said.kept.borrow().len(), 0, "no QSO is logged");
    b.call(standard("CQ", OTHER, "EN37"));
    assert_eq!(b.text().as_deref(), Some("W9XYZ HB9BLA JN47"), "{why}");
}

// Factor: qsoState=inProgress
// Proves: TC-007-008-P
#[test]
fn a_halt_ends_a_qso_in_every_state_unlogged_and_the_next_start_is_taken() {
    for state in State::WITH_A_STATION {
        let mut b = Bench::in_state(state);
        b.hear(standard(OTHER, HIS, "-12"));
        halted(b, &format!("{state:?}"));
    }
}

// Factor: qsoState=inCalling
// Proves: TC-007-008-P
#[test]
fn a_halt_ends_a_cq_unlogged() {
    halted(Bench::in_state(State::Calling), "a CQ");
}

// Factor: transmission=messagePresent
// Factor: transmission=messagePresent, qsoState=inProgress; with the message halted at the repetition limit too, from the requirement
// Proves: TC-007-008-P
#[test]
fn a_halt_ends_a_qso_with_and_without_a_message_to_send() {
    let limit = |s: &mut Start| s.settings.push(SettingChange::RepetitionLimit(1));
    let b = Bench::in_state_with(State::Replying, limit);
    assert!(b.text().is_some());
    halted(b, "its message present");
    let mut b = Bench::in_state_with(State::Replying, limit);
    b.transmit();
    assert_eq!(b.text(), None);
    halted(b, "its message absent");
}

// Factor: trigger=haltByAuto
// Factor: trigger=haltByAuto, qsoState=inProgress; from the requirement
// Proves: TC-007-008-P
#[test]
fn auto_s_halt_ends_a_qso_and_changes_nothing_without_one() {
    let mut b = Bench::with(|s| s.values.auto_on = true);
    b.halt();
    assert_eq!(b.take(), []);
    halted(
        Bench::in_state_with(State::SignalReport, |s| s.values.auto_on = true),
        "under Auto",
    );
}

/// Everything but a halt and what completes the QSO.
fn every_input_but_a_halt(b: &mut Bench) {
    b.hear(standard(OTHER, HIS, "-12"));
    b.hear(standard(OTHER, HIS, "RR73"));
    b.hear(his_cq());
    b.hear(standard(OWN, OTHER, "-03"));
    b.set_auto(true);
    b.set_auto(false);
    b.set_activity(Activity::WwDigi);
    b.set_activity(Activity::None);
    b.set_qso_exchange(Some("1D DX"));
    b.save(SettingChange::RepetitionLimit(1));
    b.save(SettingChange::HoldTx(true));
    b.save(SettingChange::CallFirst(false));
    b.settings.select_contest("ft8_activity");
    b.values.borrow_mut().slice_live = false;
    b.run();
    b.to(b.now() + 10 * MINUTE_MS);
}

// Factor: trigger=noEnd
// Factor: trigger=noEnd, qsoState=inProgress; from the requirement
// Proves: TC-007-008-N
#[test]
fn nothing_but_a_halt_or_its_completion_ends_a_qso() {
    let mut b = Bench::new();
    every_input_but_a_halt(&mut b);
    assert_eq!(ended(&b.take()), [false; 0], "no QSO is active");
    for state in State::WITH_A_STATION {
        let mut b = Bench::in_state(state);
        every_input_but_a_halt(&mut b);
        assert_eq!(ended(&b.take()), [false; 0], "{state:?}");
        assert!(b.active());
        assert_eq!(b.other().as_deref(), Some(HIS));
        assert_eq!(b.step(), state.step(), "{state:?}");
    }
    let mut b = Bench::in_state_with(State::Calling, |s| {
        s.settings[2] = SettingChange::CallFirst(false);
    });
    every_input_but_a_halt(&mut b);
    assert_eq!(ended(&b.take()), [false; 0], "a CQ");
    assert!(b.active());
}

// Factor: trigger=otherCommand
// Factor: trigger=otherCommand, qsoState=inProgress; from the requirement
// Proves: TC-007-008-N
#[test]
fn a_start_ends_no_qso() {
    let mut b = Bench::new();
    b.start_cq();
    assert_eq!(ended(&b.take()), [false; 0]);
    for state in State::WITH_A_STATION {
        let mut b = Bench::in_state(state);
        b.start_cq();
        b.call(standard("CQ", OTHER, "EN37"));
        assert_eq!(b.take(), [], "{state:?}");
        assert_eq!(b.other().as_deref(), Some(HIS));
    }
}

// Factor: trigger=halt, qsoState=inProgress; the end of a completed QSO, from the requirement
// Proves: TC-007-008-P
#[test]
fn a_completed_qso_ends_logged_after_its_completed_qso_and_the_next_start_is_taken() {
    let mut b = Bench::in_state(State::Rogers);
    b.transmit();
    assert_eq!(b.step(), State::Rogers.step(), "inconclusive: Tx4 RRR sent");
    b.take();
    b.hear(to_me("73"));
    let calls = b.take();
    let at = |of: fn(&Call) -> bool| calls.iter().position(of).expect("it is given");
    let completed = at(|c| matches!(c, Call::Completed(_)));
    assert!(completed < at(|c| *c == Call::Ended { was_logged: true }));
    assert!(calls.contains(&NO_MESSAGE));
    b.assert_not_started();
    assert_eq!(b.qso.dialogue(), []);
    b.halt();
    assert_eq!(b.take(), [], "nothing is left to halt");
    b.start_cq();
    assert_eq!(b.text().as_deref(), Some("CQ HB9BLA JN47"));
}
