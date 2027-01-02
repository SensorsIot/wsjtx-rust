//! TC-007-010 "The QSO goes on, by the same course in every OperatingMode".

mod common;

use common::*;
use wsjt_rust_bandpicture::{DecodedMessage, FreeTextFields, MessageFamily, PayloadFields};
use wsjt_rust_qso::hound_limits::CALLING_MS;
use wsjt_rust_qso::{LogHandover, QSOEndCause, QSOFinished};
use wsjt_rust_ranking::RankingResultKind;
use wsjt_rust_settings::OperatingModeProperties;

/// An OperatingMode the program does not have. Each value is one that neither FT8 nor FT4 has, but
/// for the two that are only true or false.
static INVENTED: OperatingModeProperties = OperatingModeProperties {
    period_ms: 30_000,
    nominal_start_ms: 1000,
    bandwidth_hz: 15.6,
    signal_width_hz: 20,
    lowest_slot_offset_hz: 400,
    highest_slot_offset_hz: 2000,
    mode_field: "JT9",
    submode_field: Some("JT9-1"),
    has_hound: false,
    thanks_with_next_message: false,
};

/// A QSO played step by step, with what the QSO gave its neighbours in each step.
struct Course {
    b: Bench,
    steps: Vec<(String, Vec<Call>)>,
}

impl Course {
    fn step(&mut self, what: String) {
        let given = self.b.take();
        self.steps.push((what, given));
    }

    /// The operator double-clicks his CQ.
    fn calls_him(&mut self) {
        self.b.call(his_cq());
        self.step("his CQ is called".into());
    }

    fn calls_cq(&mut self) {
        self.b.start_cq();
        self.step("the CQ is started".into());
    }

    /// This message is the one to send, and its transmission starts.
    #[track_caller]
    fn sends(&mut self, text: &str) {
        let mode = self.b.values.borrow().operating_mode().name();
        assert_eq!(self.b.text().as_deref(), Some(text), "to be sent in {mode}");
        self.b.transmit();
        self.step(format!("the start of {text:?}"));
    }

    fn hears(&mut self, tail: &str) {
        self.b.hear(to_me(tail));
        self.step(format!("his {tail:?}"));
    }

    /// He answers the CQ and stands on top of the list of his period.
    fn hears_his_answer(&mut self, tail: &str) {
        let period = self.b.next_period(Even);
        self.b.to(period + self.b.period_ms());
        let answer = self.b.hear_now(to_me(tail), period);
        let mut ranked = listed(&answer, T0 + period);
        ranked.rank = Some(1);
        ranked.result_kind = Some(RankingResultKind::CallsOwnCallsign);
        self.b.list(period, true, vec![ranked]);
        self.step(format!("his answer {tail:?} to the CQ"));
    }
}

/// What was given, without what may differ between two OperatingModes: the times, the Tx offset and
/// the frequency by it, and the mode and the submode in the log.
fn without_what_may_differ(steps: Vec<(String, Vec<Call>)>) -> Vec<(String, Vec<Call>)> {
    let comparable = |call| match call {
        Call::SetTxOffset(_) => Call::SetTxOffset(0.0),
        Call::Ended(mut end) => {
            end.period_start_ms = end.period_start_ms.map(|_| 0);
            Call::Ended(end)
        }
        Call::Completed(mut qso) => {
            for field in [
                &mut qso.qso_date,
                &mut qso.time_on,
                &mut qso.qso_date_off,
                &mut qso.time_off,
                &mut qso.mode,
            ] {
                field.clear();
            }
            qso.submode = None;
            qso.freq = qso.freq.map(|_| String::new());
            Call::Completed(qso)
        }
        other => other,
    };
    let steps = steps.into_iter();
    steps
        .map(|(what, given)| (what, given.into_iter().map(comparable).collect()))
        .collect()
}

/// Plays a course, whose last step ends the QSO and whose step `completing` completes it, with the
/// entry of FT8, of FT4 and of the invented OperatingMode.
#[track_caller]
fn is_the_same_in_every_operating_mode(completing: &str, play: fn(&mut Course)) {
    let mut in_ft8 = None;
    for (mode, invented_mode, mode_field, submode_field) in [
        (Ft8, None, "FT8", None),
        (Ft4, None, "MFSK", Some("FT4")),
        (Ft8, Some(&INVENTED), "JT9", Some("JT9-1")),
    ] {
        let mut b = Bench::with(|s| {
            s.values.mode = mode;
            s.values.invented_mode = invented_mode;
        });
        b.take();
        let mut course = Course {
            b,
            steps: Vec::new(),
        };
        play(&mut course);

        let why = format!("mode {mode_field}, submode {submode_field:?}");
        let logged: Vec<_> = course
            .steps
            .iter()
            .flat_map(|(what, given)| completed(given).into_iter().map(move |r| (what, r)))
            .collect();
        let [(what, record)] = &logged[..] else {
            panic!("{why}: logged once, not {logged:?}");
        };
        assert_eq!(*what, completing, "{why}: logged as it is complete");
        let last = course.steps.last().expect("the steps of the course");
        assert_eq!(record.call, HIS, "{why}");
        assert_eq!(record.mode, mode_field, "the mode in the log");
        assert_eq!(
            record.submode.as_deref(),
            submode_field,
            "the submode in the log"
        );
        assert_eq!(ended(&last.1), [true], "{why}");
        course.b.assert_not_started();

        let steps = without_what_may_differ(course.steps);
        let in_ft8 = in_ft8.get_or_insert_with(|| steps.clone());
        assert_eq!(&steps, in_ft8, "{why}: the course differs from that in FT8");
    }
}

// An OtherStation called must be worked and logged alike whatever the OperatingMode, or a QSO would
// stay incomplete in one mode or go to the logs and to LoTW with a wrong mode.
// Proves: TC-007-010
#[test]
fn a_station_called_is_worked_by_the_same_course_in_every_operating_mode() {
    is_the_same_in_every_operating_mode("his \"RR73\"", |course| {
        course.calls_him();
        course.sends("K1ABC HB9BLA JN47");
        course.hears("-12");
        course.sends("K1ABC HB9BLA R-07");
        course.hears("RR73");
        course.sends("K1ABC HB9BLA 73");
    });
}

// Who answers our CQ must be worked and logged alike whatever the OperatingMode, or his call would
// be lost in one mode or go to the logs and to LoTW with a wrong mode.
// Proves: TC-007-010
#[test]
fn who_answers_a_cq_is_worked_by_the_same_course_in_every_operating_mode() {
    let completing = "the start of \"K1ABC HB9BLA RR73\"";
    is_the_same_in_every_operating_mode(completing, |course| {
        course.calls_cq();
        course.sends("CQ HB9BLA JN47");
        course.hears_his_answer("FN42");
        course.sends("K1ABC HB9BLA -07");
        course.hears("R-12");
        course.sends("K1ABC HB9BLA RR73");
    });
}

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

/// The QSO is logged once, and its 73 is still to be sent.
#[track_caller]
fn assert_logged_and_owes_the_73(b: &mut Bench, why: &str) {
    let calls = b.take();
    assert_eq!(completed(&calls).len(), 1, "{why}: {calls:?}");
    assert_eq!(ended(&calls), [false; 0], "{why}");
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"), "{why}");
    assert_eq!(b.step(), State::Signoff.step(), "{why}");
}

/// Our 73 goes out: the QSO ends as a logged one and gives no second record.
#[track_caller]
fn the_73_ends_it(b: &mut Bench) {
    b.transmit();
    let calls = b.take();
    assert_eq!(completed(&calls), [], "{calls:?}");
    assert_eq!(ended(&calls), [true]);
    b.assert_not_started();
}

// An OtherStation may confirm with RRR. The QSO must be in the log at once, or a halt before our 73
// loses it, and he must get our 73.
// Proves: TC-007-010
#[test]
fn his_rrr_completes_the_qso_at_once_and_tx5_ends_it() {
    for mode in [Ft8, Ft4] {
        let mut b = Bench::in_state_with(State::RogerSignalReport, |s| s.values.mode = mode);
        b.transmit();
        b.hear(to_me("RRR"));
        assert_logged_and_owes_the_73(&mut b, "his RRR");
        the_73_ends_it(&mut b);
    }
}

/// The QSO that has sent its R and report hears these of his messages in one period, in this order.
fn same_period(tails: [&str; 2]) {
    let mut b = Bench::in_state(State::RogerSignalReport);
    b.transmit();
    b.take();
    let period = b.next_period(Even);
    b.hear_all(period, tails.map(to_me).to_vec());
    let why = format!("{tails:?} in one period");
    assert_logged_and_owes_the_73(&mut b, &why);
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

// A plain report after the log entry begins a new QSO: it asks for our R and report, and the logged
// QSO must not be logged again for it.
// Proves: TC-007-010
#[test]
fn his_report_in_his_next_period_after_his_rrr_gets_r_and_report_and_no_second_record() {
    let mut b = Bench::in_state(State::RogerSignalReport);
    b.transmit();
    let period = b.next_period(Even);
    b.hear_of(to_me("RRR"), period);
    assert_logged_and_owes_the_73(&mut b, "his RRR");
    b.hear_of(to_me("-12"), period + 2 * b.period_ms());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    assert_eq!(completed(&b.take()), []);
}

// Starting our RR73 must log the QSO without waiting for another reply; our 73 after his RR73 must
// end the one that is in the log already.
// Proves: TC-007-010
#[test]
fn the_start_of_tx4_completes_the_qso_and_that_of_tx5_ends_the_logged_one() {
    for mode in [Ft8, Ft4] {
        let mut b = Bench::in_state_with(State::Rogers, |s| s.values.mode = mode);
        b.transmit();
        assert_completed(&mut b);
        let mut b = Bench::in_state_with(State::Signoff, |s| s.values.mode = mode);
        the_73_ends_it(&mut b);
    }
}

/// His messages, by how 'CL-010-02' classes them.
const HIS_TAILS: [&str; 6] = ["FN42", "-12", "R-12", "RR73", "73", ""];

/// What his message makes of the QSO in this state, whose message has gone out but for the RR73:
/// what is sent then, None where it ends, and whether it completes the QSO ('CL-010-02',
/// 'CL-011-04', 'CL-085-02').
fn after(state: State, tail: &str) -> (Option<&'static str>, bool) {
    use State::*;
    let has_both_reports = matches!(state, RogerSignalReport | Rogers);
    match (state, tail) {
        (_, "73") => (None, has_both_reports),
        // His report was never received, so he gets ours again.
        (Replying | SignalReport, "RR73") => (Some("-07"), false),
        (_, "RR73") => (Some("73"), has_both_reports),
        (_, "FN42") => (Some("-07"), false),
        (_, "-12") => (Some("R-07"), false),
        (_, "R-12") => (Some("RR73"), false),
        (Replying, "") => (Some("JN47"), false),
        (SignalReport, "") => (Some("-07"), false),
        (RogerSignalReport, "") => (Some("R-07"), false),
        (Rogers, "") => (Some("RR73"), false),
        (Signoff, "") => (Some("73"), false),
        _ => panic!("no such message: {tail}"),
    }
}

/// The QSO in this state hears his message alone in his period: before the RR73 and the 73 have
/// gone out, whose start ends it, else after its own message.
fn one_message(state: State, tail: &str) {
    for mode in [Ft8, Ft4] {
        let mut b = Bench::in_state_with(state, |s| s.values.mode = mode);
        if !matches!(state, State::Rogers | State::Signoff) {
            b.transmit();
            b.take();
        }
        b.hear(to_me(tail));
        let why = format!("{mode:?} {state:?} {tail}");
        let (said, completes) = after(state, tail);
        let expected = said.map(|said| format!("K1ABC HB9BLA {said}"));
        assert_eq!(b.text(), expected, "{why}");
        let calls = b.take();
        let records = completed(&calls).len();
        assert_eq!(records, usize::from(completes), "{why}");
        if said.is_none() {
            let is_logged = completes || state == State::Signoff;
            assert_eq!(ended(&calls), [is_logged], "{why}");
            assert!(!b.active(), "{why}");
        }
    }
}

// His 73 before both have the reports says that he has gone. Calling him on would hold the
// transmitter for nobody, and the QSO must not reach the log.
// Proves: TC-007-010
#[test]
fn his_73_before_both_have_the_reports_ends_the_qso_unlogged_as_signed_off() {
    for state in [State::Replying, State::SignalReport] {
        let mut b = Bench::in_state(state);
        b.transmit();
        b.hear(to_me("73"));
        b.assert_not_started();
        assert_eq!(
            *b.finished.borrow(),
            [QSOFinished {
                other_callsign: Some(HIS.into()),
                end_cause: QSOEndCause::SignedOff,
                leave_reason: None,
                log_handover: Some(LogHandover::NotCompleted),
            }]
        );
        assert!(b.log.borrow().records().is_empty());
    }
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
    for (away_hz, counts) in [(25.0, true), (26.0, false)] {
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
        if counts {
            assert_completed(&mut b);
        } else {
            assert_in(&mut b, State::RogerSignalReport, &why);
            assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"), "{why}");
            assert_eq!(b.qso.dialogue(), before, "{why}");
        }
    }
}

// A repeated locator asks for our report again so the OtherStation can finish.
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

// Repeating an acknowledged report must keep our RR73 ready, which has not gone out yet.
// Proves: TC-007-010
#[test]
fn his_r_and_report_in_rogers_leaves_tx4() {
    one_message(State::Rogers, "R-12");
}

// His RR73 before our own has gone out must give the OtherStation a final 73.
// Proves: TC-007-010
#[test]
fn his_rr73_in_rogers_gives_tx5() {
    one_message(State::Rogers, "RR73");
}

// A message without a QSO exchange must not displace the RR73 we still owe.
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

// His 73 after our RR73 must not create a second record.
// Proves: TC-007-010
#[test]
fn the_tx4_completes_before_his_73_which_then_starts_nothing() {
    for mode in [Ft8, Ft4] {
        let mut b = Bench::in_state_with(State::Rogers, |s| s.values.mode = mode);
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RR73"), "{mode:?}");
        b.transmit();
        assert_completed(&mut b);
        b.hear(to_me("73"));
        let calls = b.take();
        assert_eq!(completed(&calls), [], "{mode:?}: {calls:?}");
        assert_eq!(ended(&calls), [false; 0], "{mode:?}");
        b.assert_not_started();
    }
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

// A message for another OtherStation or in our own period must not finish our QSO.
// Proves: TC-007-010
#[test]
fn a_message_of_another_to_another_or_of_the_own_parity_changes_nothing() {
    // In rogers his 73 to the shack would change the message to send.
    let mut b = Bench::in_state(State::Rogers);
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
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RR73"));
    let last = b.qso.dialogue().last().expect("his messages").clone();
    assert_eq!((last.text.as_str(), last.count), ("HB9BLA K1ABC -12", 1));
}

// A resolved hash must let the right OtherStation finish even when its full callsign is missing.
// Proves: TC-007-010
#[test]
fn a_message_with_his_hash_filled_in_counts() {
    for his_73 in [
        standard(OWN, "<K1ABC>", "73"),
        nonstandard("<HB9BLA> K1ABC 73"),
    ] {
        let mut b = Bench::in_state(State::RogerSignalReport);
        b.transmit();
        b.hear(his_73);
        assert_completed(&mut b);
    }
}

/// A QSO in rogers under this activity, reached by `his` with R.
fn in_rogers_under(activity: Activity, exchange: Option<&str>, his: DecodedMessage) -> Bench {
    let mut b = Bench::with(|s| {
        s.values.activity = activity;
        s.values.qso_exchange = exchange.map(String::from);
    });
    b.call(his);
    assert_in(&mut b, State::Rogers, "his R and exchange");
    b
}

// Our RR73 after a grid exchange must log the QSO even though no SignalReport was due.
// Proves: TC-007-010
#[test]
fn the_tx4_completes_a_qso_whose_exchange_is_the_grid_locator() {
    let mut b = in_rogers_under(Activity::WwDigi, None, to_me("R FN42"));
    b.transmit();
    assert_completed(&mut b);
}

// An OtherStation in Field Day must be able to finish after exchanging class and section.
// Proves: TC-007-010
#[test]
fn the_tx4_completes_a_field_day_qso() {
    let his = field_day(OWN, HIS, true, "3A EMA");
    let mut b = in_rogers_under(Activity::FieldDay, Some("1D DX"), his);
    b.transmit();
    assert_completed(&mut b);
}

// An OtherStation in EU VHF must be able to finish after exchanging serials and locators.
// Proves: TC-007-010
#[test]
fn the_tx4_completes_an_eu_vhf_qso() {
    let his = eu_vhf(OWN, HIS, true, 57, 13, "FN42AX");
    let mut b = in_rogers_under(Activity::EuVhf, None, his);
    b.transmit();
    assert_completed(&mut b);
}

// An unknown or unrelated EU VHF hash must not change the reply to the OtherStation.
// Proves: TC-007-010
#[test]
fn an_eu_vhf_message_with_another_hash_does_not_count() {
    let his = eu_vhf(OWN, HIS, true, 57, 13, "FN42AX");
    let mut b = in_rogers_under(Activity::EuVhf, None, his);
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

// A delayed transmission notice must not log the OtherStation we just started calling.
// Proves: TC-007-010
#[test]
fn a_late_start_of_the_previous_qso_s_message_completes_no_new_qso() {
    let mut b = Bench::in_state(State::Signoff);
    let late = b.text().expect("Tx5");
    let period = b.next_period(Odd);
    b.halt();
    b.call(standard(OWN, OTHER, "R-12"));
    b.take();
    b.transmit_of(&late, period);
    assert_in(&mut b, State::Rogers, "the late start");
    assert_eq!(b.text().as_deref(), Some("W9XYZ HB9BLA RR73"));
}

// An outlying decoded report must stay within the range the QSO can use.
// Proves: TC-007-010
#[test]
fn his_report_is_kept_within_the_range() {
    for (given, kept) in [(231, 49), (50, 49), (49, 49), (-50, -50)] {
        let mut b = Bench::in_state(State::SignalReport);
        b.hear(to_me(&format!("{given:+03}")));
        b.transmit();
        b.hear(to_me("RR73"));
        let records = completed(&b.take());
        let logged: Vec<_> = records.iter().map(|r| r.rst_rcvd.as_deref()).collect();
        let kept = format!("{kept:+03}");
        assert_eq!(logged, [Some(kept.as_str())], "{given}");
    }
}
