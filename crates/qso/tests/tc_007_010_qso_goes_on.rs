//! TC-007-010 "The QSO goes on".

mod common;

use common::*;
use wsjt_rust_bandpicture::{DecodedMessage, FreeTextFields, MessageFamily, PayloadFields};
use wsjt_rust_qso::hound_limits::CALLING_MS;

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

/// A QSO in rogers whose Tx4 has gone on the air.
#[track_caller]
fn rogers_after_tx4(b: &mut Bench) {
    assert_eq!(b.step(), State::Rogers.step(), "inconclusive: in rogers");
    assert_eq!(
        b.text().as_deref(),
        Some("K1ABC HB9BLA RRR"),
        "inconclusive"
    );
    b.transmit();
    assert_in(b, State::Rogers, "Tx4 RRR sent");
}

/// The same, started in rogers.
fn in_rogers_after_tx4() -> Bench {
    let mut b = Bench::in_state(State::Rogers);
    rogers_after_tx4(&mut b);
    b
}

// A 73 after our RRR must finish the QSO so the operator gets one log entry.
// Proves: TC-007-010
#[test]
fn his_73_in_rogers_completes_the_qso() {
    let mut b = in_rogers_after_tx4();
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// If our RRR has not gone out, we owe the other station a 73 before logging.
// Proves: TC-007-010
#[test]
fn his_73_in_rogers_before_the_tx4_went_on_the_air_gives_tx5_and_its_start_completes() {
    let mut b = Bench::in_state(State::Rogers);
    b.hear(to_me("73"));
    assert_in(&mut b, State::Signoff, "his 73 before the Tx4");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"));
    b.transmit();
    assert_completed(&mut b);
}

// A new station must get its own signoff even if we sent RRR to the last station.
// Proves: TC-007-010
#[test]
fn a_tx4_of_the_qso_before_does_not_count_for_the_next_one() {
    let mut b = in_rogers_after_tx4();
    b.hear(to_me("73"));
    assert_completed(&mut b);
    b.call(standard(OWN, OTHER, "R-12"));
    assert_in(&mut b, State::Rogers, "a new QSO in rogers");
    b.hear(standard(OWN, OTHER, "73"));
    assert_in(&mut b, State::Signoff, "his 73 before this QSO's Tx4");
    assert_eq!(b.text().as_deref(), Some("W9XYZ HB9BLA 73"));
}

// Repeating a report must not erase the RRR that earned the other station's 73.
// Proves: TC-007-010
#[test]
fn a_tx4_sent_before_a_step_back_still_counts_when_rogers_comes_again() {
    let mut b = in_rogers_after_tx4();
    b.hear(to_me("-12"));
    assert_in(&mut b, State::RogerSignalReport, "his report steps back");
    b.transmit();
    b.hear(to_me("R-12"));
    assert_in(&mut b, State::Rogers, "his R and report");
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

/// The QSO in rogerSignalReport hears these of his messages in one period, in this order.
fn same_period(tails: [&str; 2]) {
    let mut b = Bench::in_state(State::RogerSignalReport);
    let period = b.next_period(Even);
    b.hear_all(period, tails.map(to_me).to_vec());
    let why = format!("{tails:?} in one period");
    assert_in(&mut b, State::Signoff, &why);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"), "{why}");
    let counted: Vec<_> = b.qso.dialogue().iter().map(|e| e.text.clone()).collect();
    for tail in tails {
        let text = format!("{OWN} {HIS} {tail}");
        assert!(counted.contains(&text), "{why}: {text} counted");
    }
}

// A report decoded after RRR in one period must not take back the signoff we owe.
// Proves: TC-007-010
#[test]
fn his_rrr_then_his_report_in_one_period_go_to_signoff() {
    same_period(["RRR", "-12"]);
}

// A late RRR in the same period must take us past the report to our signoff.
// Proves: TC-007-010
#[test]
fn his_report_then_his_rrr_in_one_period_go_to_signoff() {
    same_period(["-12", "RRR"]);
}

// A report repeated in a later period asks for another reply before we sign off.
// Proves: TC-007-010
#[test]
fn his_report_in_his_next_period_after_his_rrr_steps_back() {
    let mut b = Bench::in_state(State::RogerSignalReport);
    let period = b.next_period(Even);
    b.hear_of(to_me("RRR"), period);
    b.hear_of(to_me("-12"), period + 2 * b.period_ms());
    assert_in(
        &mut b,
        State::RogerSignalReport,
        "his report in a later period",
    );
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
}

// Starting RRR alone must leave time for the other station to acknowledge it.
// Proves: TC-007-010
#[test]
fn the_start_of_tx4_rrr_completes_nothing() {
    let mut b = Bench::in_state(State::Rogers);
    b.transmit();
    assert_in(&mut b, State::Rogers, "RRR");
    assert!(b.qso.end_pending(), "it waits for his 73");
}

// Starting our final RR73 or 73 must log the QSO without waiting for another reply.
// Proves: TC-007-010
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

/// The QSO in this state, in rogers after its Tx4 went on the air, hears his message alone in his
/// period. After the Tx4 a message that leaves the step brings the RRR back with the list of his
/// period ('CL-010-03').
fn one_message(state: State, tail: &str) {
    let mut b = Bench::in_state(state);
    let text = b.text();
    if state == State::Rogers {
        rogers_after_tx4(&mut b);
    }
    b.hear(to_me(tail));
    let why = format!("{state:?} {tail}");
    if state == State::Rogers && after(state, tail) == Some(state) {
        assert_eq!(b.text(), None, "{why}: the list of his period is not there");
        let his_period = b.now() - b.period_ms();
        b.list(his_period, true, Vec::new());
    }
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

// A stray 73 while we are still calling must not cut the call short.
// Proves: TC-007-010
#[test]
fn his_73_in_replying_changes_nothing() {
    one_message(State::Replying, "73");
}

// A 73 before we have exchanged reports must not skip the other station's report.
// Proves: TC-007-010
#[test]
fn his_73_in_signal_report_changes_nothing() {
    one_message(State::SignalReport, "73");
}

// Once we have his report, a 73 must let us sign off instead of repeating Tx3.
// Proves: TC-007-010
#[test]
fn his_73_in_roger_signal_report_gives_tx5() {
    one_message(State::RogerSignalReport, "73");
}

/// A free text, which names no callsign, at this frequency.
fn free_text(text: &str, frequency_hz: f64) -> DecodedMessage {
    DecodedMessage {
        content: text.into(),
        frequency_hz,
        family: Some(MessageFamily::FreeText),
        fields: Some(PayloadFields::FreeText(FreeTextFields {
            value: text.into(),
        })),
        ..to_me("73")
    }
}

// A nearby free text can end the exchange, so a 73 beyond the tolerance must leave it alone.
// Proves: TC-007-010
#[test]
fn a_73_in_free_text_counts_at_25_hz_from_the_tx_offset_and_not_at_26_hz() {
    for (away_hz, next, text) in [
        (25.0, State::Signoff, "K1ABC HB9BLA 73"),
        (26.0, State::RogerSignalReport, "K1ABC HB9BLA R-07"),
    ] {
        let why = format!("a 73 in free text {away_hz} Hz from the Tx offset");
        let mut b = Bench::in_state(State::RogerSignalReport);
        b.transmit();
        assert_in(&mut b, State::RogerSignalReport, "R and report sent");
        let before = b.qso.dialogue().to_vec();
        let hz = b.values.borrow().tx_offset_hz + away_hz;
        assert!(
            (hz - b.rx_offset_hz() as f64).abs() > 100.0,
            "inconclusive: {hz} Hz is not far from the Rx offset"
        );
        b.hear(free_text("TNX BOB 73", hz));
        assert_in(&mut b, next, &why);
        assert_eq!(b.text().as_deref(), Some(text), "{why}");
        if next == State::RogerSignalReport {
            assert_eq!(b.qso.dialogue(), before, "{why}");
        }
    }
}

// A second 73 must leave our own signoff ready to send.
// Proves: TC-007-010
#[test]
fn his_73_in_signoff_changes_nothing() {
    one_message(State::Signoff, "73");
}

// A repeated locator asks for our report again so the other station can finish.
// Proves: TC-007-010
#[test]
fn his_grid_in_rogers_steps_back_to_tx2() {
    one_message(State::Rogers, "FN42");
}

// A repeated report asks for our acknowledged report again before we sign off.
// Proves: TC-007-010
#[test]
fn his_report_in_rogers_steps_back_to_tx3() {
    one_message(State::Rogers, "-12");
}

// Repeating an acknowledged report must keep our RRR ready for a station that missed it.
// Proves: TC-007-010
#[test]
fn his_r_and_report_in_rogers_leaves_tx4() {
    one_message(State::Rogers, "R-12");
}

// An RR73 while we send RRR must give the other station a final 73.
// Proves: TC-007-010
#[test]
fn his_rr73_in_rogers_gives_tx5() {
    one_message(State::Rogers, "RR73");
}

// A message without a QSO exchange must not displace the RRR we still owe.
// Proves: TC-007-010
#[test]
fn his_message_without_exchange_in_rogers_changes_nothing() {
    one_message(State::Rogers, "");
}

// Each reply must fit the current step so a repeat cannot skip a needed message or log too soon.
// Proves: TC-007-010
#[test]
fn each_message_gets_the_reply_due_at_each_step() {
    for state in State::WITH_A_STATION {
        for tail in HIS_TAILS {
            one_message(state, tail);
        }
    }
}

// A late 73 after our FT4 RR73 must not create a second record.
// Proves: TC-007-010
#[test]
fn in_ft4_the_tx4_rr73_completes_before_his_73_which_then_starts_nothing() {
    let mut b = Bench::in_state_with(State::Rogers, |s| s.values.mode = Ft4);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RR73"));
    b.transmit();
    assert_completed(&mut b);
    b.hear(to_me("73"));
    let calls = b.take();
    assert_eq!(completed(&calls), [], "{calls:?}");
    assert_eq!(ended(&calls), [false; 0]);
    b.assert_not_started();
}

// An early 73 in FT4 still needs an answer if our RR73 never went out.
// Proves: TC-007-010
#[test]
fn in_ft4_his_73_before_the_tx4_rr73_went_on_the_air_gives_tx5() {
    let mut b = Bench::in_state_with(State::Rogers, |s| s.values.mode = Ft4);
    b.hear(to_me("73"));
    assert_in(&mut b, State::Signoff, "his 73 before the Tx4");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"));
}

// A Fox answering a silent Hound must still get the report it needs to finish.
// Proves: TC-007-010
#[test]
fn the_fox_s_report_after_the_hound_s_calling_limit_goes_on_and_sends_again() {
    let hound = |s: &mut Start| s.values.activity = Activity::Hound;
    let mut b = Bench::in_state_with(State::Replying, hound);
    b.to(b.now() + CALLING_MS);
    assert_eq!(b.text(), None, "the limit is reached");
    b.hear(to_me("-12"));
    assert_in(&mut b, State::RogerSignalReport, "a counted message");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
}

// A message for another station or in our own period must not finish our QSO.
// Proves: TC-007-010
#[test]
fn a_message_of_another_to_another_or_of_the_own_parity_changes_nothing() {
    let mut b = in_rogers_after_tx4();
    let before = b.qso.dialogue().to_vec();
    b.hear(standard(OWN, OTHER, "73"));
    b.hear(standard(OTHER, HIS, "73"));
    let period = b.next_period(Odd);
    b.hear_of(to_me("73"), period);
    assert_in(&mut b, State::Rogers, "not counted");
    assert_eq!(b.qso.dialogue(), before);
}

// A second decode of one message must not undo a later report or inflate the dialogue.
// Proves: TC-007-010
#[test]
fn a_message_decoded_twice_in_a_period_counts_once() {
    // His R and report gives rogers, his report rogerSignalReport, both from signalReport: the
    // furthest, rogers, counts; the same R and report again counts nothing.
    let mut b = Bench::in_state(State::SignalReport);
    let period = b.next_period(Even);
    let messages = vec![to_me("R-12"), to_me("-12"), to_me("R-12")];
    b.hear_all(period, messages);
    assert_in(
        &mut b,
        State::Rogers,
        "three messages, two of them the same",
    );
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RRR"));
    let last = b.qso.dialogue().last().expect("his messages").clone();
    assert_eq!((last.text.as_str(), last.count), ("HB9BLA K1ABC -12", 1));
}

// A resolved hash must let the right station finish even when its full callsign is missing.
// Proves: TC-007-010
#[test]
fn a_message_with_his_hash_filled_in_counts() {
    let mut b = in_rogers_after_tx4();
    b.hear(standard(OWN, "<K1ABC>", "73"));
    assert_completed(&mut b);
    let mut b = in_rogers_after_tx4();
    b.hear(nonstandard("<HB9BLA> K1ABC 73"));
    assert_completed(&mut b);
}

/// A QSO in rogers under this activity, reached by `his` with R, whose Tx4 has gone on the air.
fn his_73_under(activity: Activity, exchange: Option<&str>, his: DecodedMessage) -> Bench {
    let mut b = Bench::with(|s| {
        s.values.activity = activity;
        s.values.qso_exchange = exchange.map(String::from);
    });
    b.call(his);
    assert_in(&mut b, State::Rogers, "his R and exchange");
    b.transmit();
    assert_in(&mut b, State::Rogers, "Tx4 sent");
    b
}

// A 73 after a grid exchange must log the QSO even though no signal report was due.
// Proves: TC-007-010
#[test]
fn his_73_completes_a_qso_whose_exchange_is_the_grid_locator() {
    let mut b = his_73_under(Activity::WwDigi, None, to_me("R FN42"));
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// A Field Day station must be able to finish after exchanging class and section.
// Proves: TC-007-010
#[test]
fn his_73_completes_a_field_day_qso() {
    let his = field_day(OWN, HIS, true, "3A EMA");
    let mut b = his_73_under(Activity::FieldDay, Some("1D DX"), his);
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// An EU VHF station must be able to finish after exchanging serials and locators.
// Proves: TC-007-010
#[test]
fn his_73_completes_an_eu_vhf_qso() {
    let his = eu_vhf(OWN, HIS, true, 57, 13, "FN42AX");
    let mut b = his_73_under(Activity::EuVhf, None, his);
    b.hear(to_me("73"));
    assert_completed(&mut b);
}

// An unknown or unrelated EU VHF hash must not change the reply to our station.
// Proves: TC-007-010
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

// Each contest needs its own QSO exchange acknowledged at the right step to earn credit.
// Proves: TC-007-010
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

// A message for another contest must not move our QSO past its own exchange.
// Proves: TC-007-010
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

// A delayed transmission notice must not log the station we just started calling.
// Proves: TC-007-010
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

// An outlying decoded report must stay within the range the QSO can use.
// Proves: TC-007-010
#[test]
fn his_report_is_kept_within_the_range() {
    for (given, kept) in [(231, 49), (50, 49), (49, 49), (-50, -50)] {
        let mut b = Bench::in_state(State::SignalReport);
        b.hear(to_me(&format!("{given:+03}")));
        assert_eq!(b.qso.qso_exchange_rcvd(), Some(&report(kept)), "{given}");
    }
}
