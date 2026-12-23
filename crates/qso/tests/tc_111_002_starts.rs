//! TC-111-002 "Starts". Base run: a CallStation while no QSO is active and the slice is live.

mod common;

use common::*;
use wsjt_rust_settings::SettingChange;

// Proves: TC-111-002-P
#[test]
fn a_call_starts_sending() {
    let mut b = Bench::new();
    b.assert_not_started();
    b.call(his_cq());
    let tx1 = "K1ABC HB9BLA JN47";
    assert_eq!(b.text().as_deref(), Some(tx1));
    assert!(b.active());
    assert!(b.take().contains(&message_call(tx1, Some(HIS))));
}

// Factor: trigger=byStartCQ
// Proves: TC-111-002-P
#[test]
fn a_start_cq_starts_calling_cq() {
    let mut b = Bench::new();
    b.start_cq();
    assert_eq!(b.text().as_deref(), Some("CQ HB9BLA JN47"));
    assert!(b.active());
    assert_eq!(b.other(), None);
    assert_eq!(b.take(), [message_call("CQ HB9BLA JN47", None)]);
}

// Factor: trigger=notAStart
// Proves: TC-111-002-N
#[test]
fn no_message_no_setting_no_activity_and_no_halt_starts_anything() {
    let mut b = Bench::new();
    b.hear(to_me("FN42"));
    b.hear(to_me("-12"));
    b.hear(his_cq());
    b.save(SettingChange::CallFirst(false));
    b.save(SettingChange::CallFirst(true));
    b.save(SettingChange::RepetitionLimit(3));
    b.set_activity(Activity::WwDigi);
    b.set_activity(Activity::Hound);
    b.set_activity(Activity::None);
    b.set_auto(true);
    b.set_auto(false);
    b.halt();
    b.assert_not_started();
    let given = b.take();
    assert!(
        !given.iter().any(|c| matches!(c, Call::Message(Some(_), _))),
        "{given:?}"
    );
}

// Factor: before=inProgress
// Proves: TC-111-002-N
#[test]
fn a_start_during_a_qso_changes_nothing() {
    let mut b = Bench::in_state(State::SignalReport);
    let text = b.text();
    b.call(standard("CQ", OTHER, "EN37"));
    b.start_cq();
    assert_eq!(b.take(), []);
    assert_eq!((b.text(), b.other().as_deref()), (text, Some(HIS)));
}

// Factor: before=inCalling
// Proves: TC-111-002-P
#[test]
fn a_call_during_a_cq_starts_the_qso_in_its_place_and_ends_nothing() {
    let mut b = Bench::in_state(State::Calling);
    b.start_cq();
    assert_eq!(b.take(), [], "a second StartCQ");
    b.call(his_cq());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
    assert_eq!(ended(&b.take()), [false; 0]);
}

// Factor: sliceLive=false
// Proves: TC-111-002-N
#[test]
fn no_start_is_taken_while_the_slice_is_not_live_and_none_waits() {
    let mut b = Bench::with(|s| s.values.slice_live = false);
    b.call(his_cq());
    b.assert_not_started();
    b.start_cq();
    b.assert_not_started();
    b.values.borrow_mut().slice_live = true;
    b.to(b.now() + MINUTE_MS);
    b.assert_not_started();
    assert_eq!(b.take(), []);
    b.start_cq();
    assert!(b.active(), "a start after it is taken");
}

// Factor: trigger=byStartCQ; each condition under which no CQ can be sent, from the requirement
// Proves: TC-111-002-N
#[test]
fn a_cq_needs_a_callsign_a_grid_locator_and_the_exchange_and_no_hound() {
    type Change = fn(&mut Start);
    let cases: [(&str, Change); 6] = [
        ("no callsign", |s| {
            s.settings.remove(0);
        }),
        ("no grid locator", |s| {
            s.settings.remove(1);
        }),
        ("no Field Day exchange", |s| {
            s.values.activity = Activity::FieldDay;
        }),
        ("no RTTY exchange", |s| s.values.activity = Activity::Rtty),
        ("the Hound", |s| s.values.activity = Activity::Hound),
        ("a grid locator of 4 characters under euVHF", |s| {
            s.values.activity = Activity::EuVhf;
            s.settings[1] = SettingChange::GridLocator("JN47".into());
        }),
    ];
    for (why, change) in cases {
        let mut b = Bench::with(change);
        b.start_cq();
        assert_eq!(b.text(), None, "{why}");
        assert!(!b.active(), "{why}");
    }
}

// Factor: trigger=byStartCQ; the grid locator under euVHF, from the requirement
// Proves: TC-111-002-P
#[test]
fn under_eu_vhf_a_cq_starts_with_a_grid_locator_of_6_characters() {
    let mut b = Bench::with(|s| s.values.activity = Activity::EuVhf);
    b.start_cq();
    assert!(b.active());
    assert!(b.text().is_some());
}
