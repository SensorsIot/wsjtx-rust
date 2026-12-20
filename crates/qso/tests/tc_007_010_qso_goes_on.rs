//! TC-007-010 "The QSO goes on". Base run: a QSO in rogers whose Tx4 is RRR, without an activity,
//! its message present, counts the other station's 73.

mod common;

use common::*;
use wstx_bandpicture::DecodedMessage;
use wstx_settings::SettingChange;

#[track_caller]
fn assert_completed(b: &mut Bench) {
    let calls = b.take();
    assert_eq!(completed(&calls).len(), 1, "{calls:?}");
    assert_eq!(ended(&calls), [true]);
    assert_eq!(b.text(), None);
    assert!(!b.active());
}

/// The QSO is in this state and has ended nothing.
#[track_caller]
fn assert_in(b: &mut Bench, state: State, why: &str) {
    let calls = b.take();
    assert_eq!(b.step(), state.step(), "{why}");
    assert!(b.active(), "{why}");
    assert_eq!(completed(&calls), [], "{why}");
    assert_eq!(ended(&calls), [false; 0], "{why}");
}

// Proves: TC-007-010-P
#[test]
fn his_73_in_rogers_completes_the_qso() {
    let mut b = Bench::in_state(State::Rogers);
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// Factor: trigger=started
// Proves: TC-007-010-N
#[test]
fn the_start_of_tx4_rrr_completes_nothing() {
    let mut b = Bench::in_state(State::Rogers);
    b.transmit();
    assert_in(&mut b, State::Rogers, "RRR");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RRR"));
}

// Factor: trigger=started; Tx4 RR73 and Tx5, from the requirement
// Proves: TC-007-010-P
#[test]
fn the_start_of_tx4_rr73_or_of_tx5_completes_the_qso() {
    for (mode, state) in [(Ft4, State::Rogers), (Ft8, State::Signoff)] {
        let mut b = Bench::in_state_with(state, |s| s.values.mode = mode);
        b.transmit();
        assert_completed(&mut b);
    }
}

/// His messages, by how 'CL-010-02' classes them.
const HIS_TAILS: [&str; 6] = ["FN42", "-12", "R-12", "RR73", "73", ""];

/// The state after his message, or None when it completes the QSO. An entry equal to the state
/// before: the message changes nothing.
fn after(state: State, tail: &str) -> Option<State> {
    use State::*;
    Some(match (state, tail) {
        (Rogers, "73") => return None,
        (RogerSignalReport, "73") => Signoff,
        (_, "73") | (_, "") => state,
        (_, "FN42") => SignalReport,
        (_, "-12") => RogerSignalReport,
        (_, "R-12") => Rogers,
        (_, "RR73") => Signoff,
        _ => panic!("no such message: {tail}"),
    })
}

/// The QSO in this state hears his message.
fn one_message(state: State, tail: &str) {
    let mut b = Bench::in_state(state);
    let text = b.text();
    b.hear(to_me(tail));
    let why = format!("{state:?} {tail}");
    match after(state, tail) {
        None => assert_completed(&mut b),
        Some(next) => {
            assert_in(&mut b, next, &why);
            let expected = match next {
                State::SignalReport => "K1ABC HB9BLA -07",
                State::RogerSignalReport => "K1ABC HB9BLA R-07",
                State::Rogers => "K1ABC HB9BLA RRR",
                State::Signoff => "K1ABC HB9BLA 73",
                _ => "K1ABC HB9BLA JN47",
            };
            assert_eq!(b.text().as_deref(), Some(expected), "{why}");
            if next == state {
                assert_eq!(b.text(), text, "{why}");
            }
        }
    }
}

// Factor: qsoState=inReplying
// Proves: TC-007-010-N
#[test]
fn his_73_in_replying_changes_nothing() {
    one_message(State::Replying, "73");
}

// Factor: qsoState=inSignalReport
// Proves: TC-007-010-N
#[test]
fn his_73_in_signal_report_changes_nothing() {
    one_message(State::SignalReport, "73");
}

// Factor: qsoState=inRogerSignalReport
// Proves: TC-007-010-P
#[test]
fn his_73_in_roger_signal_report_gives_tx5() {
    one_message(State::RogerSignalReport, "73");
}

// Factor: qsoState=inSignoff
// Proves: TC-007-010-N
#[test]
fn his_73_in_signoff_changes_nothing() {
    one_message(State::Signoff, "73");
}

// Factor: messageKind=grid
// Proves: TC-007-010-P
#[test]
fn his_grid_in_rogers_steps_back_to_tx2() {
    one_message(State::Rogers, "FN42");
}

// Factor: messageKind=report
// Proves: TC-007-010-P
#[test]
fn his_report_in_rogers_steps_back_to_tx3() {
    one_message(State::Rogers, "-12");
}

// Factor: messageKind=rogerReport
// Proves: TC-007-010-N
#[test]
fn his_r_and_report_in_rogers_leaves_tx4() {
    one_message(State::Rogers, "R-12");
}

// Factor: messageKind=roger
// Proves: TC-007-010-P
#[test]
fn his_rr73_in_rogers_gives_tx5() {
    one_message(State::Rogers, "RR73");
}

// Factor: messageKind=other
// Proves: TC-007-010-N
#[test]
fn his_message_without_exchange_in_rogers_changes_nothing() {
    one_message(State::Rogers, "");
}

// Factor: qsoState=inReplying, messageKind=grid; every other pair of state and message, from the requirement
// Proves: TC-007-010-P
#[test]
fn every_state_goes_on_with_every_message_as_the_life_says() {
    for state in State::WITH_A_STATION {
        for tail in HIS_TAILS {
            one_message(state, tail);
        }
    }
}

// Factor: tx4=rr73
// Proves: TC-007-010-P
#[test]
fn his_73_in_rogers_completes_an_ft4_qso_too() {
    let mut b = Bench::in_state_with(State::Rogers, |s| s.values.mode = Ft4);
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// Factor: messageBefore=absentAtLimit, qsoState=inReplying, messageKind=report
// Proves: TC-007-010-P
#[test]
fn his_report_after_the_repetition_limit_goes_on_and_sends_again() {
    let limit = |s: &mut Start| s.settings.push(SettingChange::RepetitionLimit(1));
    let mut b = Bench::in_state_with(State::Replying, limit);
    b.transmit();
    assert_eq!(b.text(), None, "the limit is reached");
    b.hear(to_me("-12"));
    assert_in(&mut b, State::RogerSignalReport, "a counted message");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
}

// Factor: counted=notCounted
// Proves: TC-007-010-N
#[test]
fn a_message_of_another_to_another_or_of_the_own_parity_changes_nothing() {
    let mut b = Bench::in_state(State::Rogers);
    let before = b.qso.dialogue().to_vec();
    b.hear(standard(OWN, OTHER, "73"));
    b.hear(standard(OTHER, HIS, "73"));
    let period = b.next_period(Odd);
    b.hear_of(to_me("73"), period);
    assert_in(&mut b, State::Rogers, "not counted");
    assert_eq!(b.qso.dialogue(), before);
}

// Factor: counted=notCounted, qsoState=inSignalReport, messageKind=rogerReport; the same message twice, from the requirement
// Proves: TC-007-010-N
#[test]
fn a_message_decoded_twice_in_a_period_counts_once() {
    let mut b = Bench::in_state(State::SignalReport);
    let period = b.next_period(Even);
    b.hear_of(to_me("R-12"), period);
    b.hear_now(to_me("-12"), period);
    assert_in(&mut b, State::RogerSignalReport, "two messages");
    b.hear_now(to_me("R-12"), period);
    assert_in(&mut b, State::RogerSignalReport, "the first one again");
    let last = b.qso.dialogue().last().expect("his messages").clone();
    assert_eq!((last.text.as_str(), last.count), ("HB9BLA K1ABC -12", 1));
}

// Factor: counted=fromOtherStation; his callsign as a hash filled in, from the requirement
// Proves: TC-007-010-P
#[test]
fn a_message_with_his_hash_filled_in_counts() {
    let mut b = Bench::in_state(State::Rogers);
    b.hear(standard(OWN, "<K1ABC>", "73"));
    assert_completed(&mut b);
    let mut b = Bench::in_state(State::Rogers);
    b.hear(nonstandard("<HB9BLA> K1ABC 73"));
    assert_completed(&mut b);
}

/// His 73 completes a QSO in rogers under this activity, reached by `his` with R.
fn his_73_under(activity: Activity, exchange: Option<&str>, his: DecodedMessage) -> Bench {
    let mut b = Bench::with(|s| {
        s.values.activity = activity;
        s.values.qso_exchange = exchange.map(String::from);
    });
    b.call(his);
    assert_in(&mut b, State::Rogers, "his R and exchange");
    b
}

// Factor: activity=gridQSOExchange
// Proves: TC-007-010-P
#[test]
fn his_73_completes_a_qso_whose_exchange_is_the_grid_locator() {
    let mut b = his_73_under(Activity::WwDigi, None, to_me("R FN42"));
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// Factor: activity=qsoExchangeFamily
// Proves: TC-007-010-P
#[test]
fn his_73_completes_a_field_day_qso() {
    let his = field_day(OWN, HIS, true, "3A EMA");
    let mut b = his_73_under(Activity::FieldDay, Some("1D DX"), his);
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// Factor: activity=euVHF
// Proves: TC-007-010-P
#[test]
fn his_73_completes_an_eu_vhf_qso() {
    let his = eu_vhf(OWN, HIS, true, 57, 13, "FN42AX");
    let mut b = his_73_under(Activity::EuVhf, None, his);
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// Factor: activity=euVHFOtherHash
// Proves: TC-007-010-N
#[test]
fn an_eu_vhf_message_with_another_hash_does_not_count() {
    let his = eu_vhf(OWN, HIS, true, 57, 13, "FN42AX");
    let mut b = his_73_under(Activity::EuVhf, None, his);
    for other in [
        eu_vhf(OTHER, HIS, false, 57, 13, "FN42AX"),
        eu_vhf(OWN, OTHER, false, 57, 13, "FN42AX"),
        eu_vhf(OWN, "...", false, 57, 13, "FN42AX"),
    ] {
        let text = other.content.clone();
        b.hear(other);
        assert_in(&mut b, State::Rogers, &text);
    }
}

/// A QSO of this activity with Tx2, and what his exchange without and with R makes of it.
fn classed(activity: Activity, exchange: Option<&str>, his: impl Fn(bool) -> DecodedMessage) {
    let mut b = Bench::with(|s| {
        s.values.activity = activity;
        s.values.qso_exchange = exchange.map(String::from);
    });
    b.call(standard("CQ", HIS, "FN42"));
    if b.step() == 1 {
        b.hear(to_me("FN42"));
    }
    assert_eq!(b.step(), 2, "{activity:?}");
    b.hear(his(false));
    let why = format!("{activity:?}");
    assert_in(&mut b, State::RogerSignalReport, &why);
    b.hear(his(true));
    assert_in(&mut b, State::Rogers, &why);
}

// Factor: activity=gridQSOExchange, qsoState=inSignalReport, messageKind=report; his exchange without and with R, from the requirement
// Factor: activity=qsoExchangeFamily, qsoState=inSignalReport, messageKind=report; from the requirement
// Factor: activity=euVHF, qsoState=inSignalReport, messageKind=report; from the requirement
// Proves: TC-007-010-P
#[test]
fn his_exchange_of_the_activity_counts_as_a_report_and_with_r_as_r_and_report() {
    for activity in [Activity::NaVhf, Activity::WwDigi, Activity::ArrlDigi] {
        classed(activity, None, |ack| match ack {
            false => to_me("FN42"),
            true => to_me("R FN42"),
        });
    }
    classed(Activity::FieldDay, Some("1D DX"), |ack| {
        field_day(OWN, HIS, ack, "3A EMA")
    });
    classed(Activity::Rtty, Some("DX"), |ack| {
        rtty(OWN, HIS, ack, 579, "0013")
    });
    classed(Activity::EuVhf, None, |ack| {
        eu_vhf(OWN, HIS, ack, 57, 13, "FN42AX")
    });
}

// Factor: activity=qsoExchangeFamily, qsoState=inSignalReport, messageKind=report; an exchange of another activity, from the requirement
// Proves: TC-007-010-N
#[test]
fn an_exchange_of_another_activity_counts_as_no_message() {
    let field = || field_day(OWN, HIS, false, "3A EMA");
    let roundup = || rtty(OWN, HIS, false, 579, "MA");
    let vhf = || eu_vhf(OWN, HIS, false, 57, 13, "FN42AX");
    let cases: [(Activity, Option<&str>, [DecodedMessage; 2]); 4] = [
        (Activity::FieldDay, Some("1D DX"), [roundup(), vhf()]),
        (Activity::Rtty, Some("DX"), [field(), vhf()]),
        (Activity::EuVhf, None, [field(), roundup()]),
        (Activity::WwDigi, None, [field(), vhf()]),
    ];
    for (activity, exchange, foreign) in cases {
        let mut b = Bench::with(|s| {
            s.values.activity = activity;
            s.values.qso_exchange = exchange.map(String::from);
        });
        b.call(his_cq());
        let (step, dialogue) = (b.step(), b.qso.dialogue().to_vec());
        for message in foreign {
            b.hear(message);
            assert_eq!(b.step(), step, "{activity:?}");
            assert_eq!(b.qso.dialogue(), dialogue, "{activity:?}");
        }
    }
    let mut b = Bench::in_state(State::SignalReport);
    for message in [field(), roundup(), vhf()] {
        b.hear(message);
        assert_in(&mut b, State::SignalReport, "without an activity");
    }
}

// Factor: trigger=started, qsoState=inSignoff; a transmission of the QSO before, from the requirement
// Proves: TC-007-010-N
#[test]
fn a_late_start_of_the_previous_qso_s_message_completes_no_new_qso() {
    let mut b = Bench::in_state(State::Signoff);
    let late = b.text().expect("Tx5");
    let period = b.next_period(Odd);
    b.halt();
    b.call(standard(OWN, OTHER, "RR73"));
    b.take();
    b.transmit_of(&late, period);
    assert_in(&mut b, State::Signoff, "the late start");
    assert_eq!(b.text().as_deref(), Some("W9XYZ HB9BLA 73"));
}

// Factor: trigger=otherStationMessage, messageKind=report; a report beyond the range, from the requirement
// Proves: TC-007-010-E
#[test]
fn his_report_is_kept_within_the_range() {
    for (given, kept) in [(231, 49), (50, 49), (49, 49), (-50, -50)] {
        let mut b = Bench::in_state(State::SignalReport);
        b.hear(to_me(&format!("{given:+03}")));
        assert_eq!(b.qso.qso_exchange_rcvd(), Some(&report(kept)), "{given}");
    }
}
