//! TC-010-056 'The Rx offset follows the station, and Tx=Rx does the same by hand and with Auto': its
//! courses, on the assembled program with TestFakes at the OutsideThings and the test's clock. Each
//! course runs once by hand and once with Auto on. The frequency is that of the sound the radio is
//! given, over its dial.

use wsjt_rust_qso::free_slot_choice_limits::CLEARANCE_HZ;
use wsjt_rust_qso::MoveToRxOffset;
use wsjt_rust_receive::SetRxOffset;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, OperatingMode, SettingChange};
use wsjt_rust_ui::{ActAnswer, StationAct, StationValue, StationValueName};

use crate::common::course::{Course, Other};
use crate::common::program::{
    period_ms, taken, RadioSetup, Start, TestProgram, DIAL_20M_FT4, DIAL_20M_FT8, STEP_MS,
};
use crate::common::TestFolder;

const FT8_SIGNAL_HZ: i64 = OperatingMode::Ft8.properties().signal_width_hz;
const FT4_SIGNAL_HZ: i64 = OperatingMode::Ft4.properties().signal_width_hz;

/// Who starts the QSOs and the CQs of a course.
#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    Hand,
    Auto,
}

/// The operator's Tx offset at first, clear of every station heard.
const OPERATORS_HZ: f64 = 2000.0;

/// A course with Hold Tx, so that the first call goes out at OPERATORS_HZ. Auto moves after every
/// unanswered call.
#[track_caller]
fn started(folder: &TestFolder, mode: OperatingMode) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    let course = Course::start(&start, mode);
    let answer = course.program.save(vec![SettingChange::HoldTx(true)]);
    assert!(taken(&answer), "Hold Tx: {answer:?}");
    sets_tx_offset(&course, OPERATORS_HZ);
    course.program.strategy_changed(A, |strategy| {
        let keys = &mut strategy.auto_keys;
        keys.leave_calls = Some(10);
        keys.move_every_psk_heard = 1;
        keys.move_every_psk_not_heard = 1;
        keys.move_every_no_psk_spots = 1;
    });
    course
}

#[track_caller]
fn sets_tx_offset(course: &Course, hz: f64) {
    let answer = course.program.set_tx_offset(A, hz);
    assert!(taken(&answer), "the Tx offset: {answer:?}");
}

/// The operator double-clicks the message; Auto starts on it by itself.
#[track_caller]
fn starts_on(course: &mut Course, by: By, content: &str) {
    if by == By::Hand {
        course.double_clicks(content);
    }
}

/// The operator presses Tx=Rx. Auto, the Rx offset, the other station and the message to send stay.
#[track_caller]
fn presses_tx_equals_rx(course: &Course) {
    let shown = |p: &TestProgram| {
        (
            p.auto_on(A),
            p.station_value(A, StationValueName::RxOffset),
            p.other_callsign(A),
            p.message_to_send(A),
        )
    };
    let before = shown(&course.program);
    let act = StationAct::MoveToRxOffset(MoveToRxOffset);
    let answer = course.program.station_act(A, act);
    assert_eq!(answer, ActAnswer::Given, "Tx=Rx is taken");
    course.run(3 * STEP_MS);
    assert_eq!(
        shown(&course.program),
        before,
        "Tx=Rx changes neither Auto nor the Rx offset nor the QSO"
    );
}

/// The page shows this Rx offset as soon as what was just decoded is taken.
#[track_caller]
fn rx_offset_is(course: &Course, hz: f64, why: &str) {
    course.run(3 * STEP_MS);
    let shown = course.program.station_value(A, StationValueName::RxOffset);
    assert_eq!(shown, Some(StationValue::RxOffset(hz as i64)), "{why}");
}

/// The Tx offset the page shows.
#[track_caller]
fn tx_offset_hz(course: &Course) -> f64 {
    match course.program.station_value(A, StationValueName::TxOffset) {
        Some(StationValue::TxOffset(hz)) => hz,
        other => panic!("the Tx offset on the page: {other:?}"),
    }
}

/// The mean frequency of the last transmission over the dial, which went out in an odd period.
#[track_caller]
fn went_out_hz(course: &Course) -> f64 {
    let program = &course.program;
    let mode = program.operating_mode(A).expect("the OperatingMode");
    let dial_hz = match mode {
        OperatingMode::Ft8 => DIAL_20M_FT8,
        OperatingMode::Ft4 => DIAL_20M_FT4,
    };
    let sent = program.sent_items(A).pop().expect("a message sent");
    let period = sent.period_start_ms.div_euclid(period_ms(mode));
    assert_eq!(period.rem_euclid(2), 1, "the parity stays: {sent:?}");
    let keying = program.cat.keyings().pop().expect("keyed");
    let tone = program.audio.tones().pop().expect("a tone");
    keying.dial_hz + tone.hz() - dial_hz
}

/// The last transmission went out at this Tx offset: the mean of a signal lies above its lowest tone
/// by less than its width.
#[track_caller]
fn went_out_at(course: &Course, tx_offset_hz: f64, why: &str) {
    let width_hz = match course.program.operating_mode(A) {
        Some(OperatingMode::Ft4) => FT4_SIGNAL_HZ,
        _ => FT8_SIGNAL_HZ,
    };
    let hz = went_out_hz(course);
    assert!(
        (0.0..width_hz as f64).contains(&(hz - tx_offset_hz)),
        "{why}: expected at {tx_offset_hz} Hz, went out around {hz} Hz"
    );
}

/// The last FT4 transmission left the station heard there its place, as every start does.
#[track_caller]
fn went_out_clear_of(course: &Course, his_hz: f64) {
    let hz = went_out_hz(course);
    // The lowest tone lies at least this far from his, and the mean by less than a width above it.
    let clear_hz = (CLEARANCE_HZ + FT4_SIGNAL_HZ) as f64;
    let covers = his_hz - clear_hz + FT4_SIGNAL_HZ as f64..his_hz + clear_hz;
    assert!(
        !covers.contains(&hz),
        "at the start of the next station the program chooses the Tx offset again, clear of him at \
         {his_hz} Hz; it went out around {hz} Hz"
    );
}

/// The Tx offset stays where the operator put it with Tx=Rx, before and after the answer, to the end
/// of the QSO; the next station gets one chosen for him.
#[track_caller]
fn pressed_in_a_call_and_after_an_answer(by: By) {
    const HIM: Other = Other::new("W9XYZ", "EN37", 1200.0);
    /// On the same frequency, so that an offset still kept would cover him.
    const NEXT: Other = Other::new("N5KO", "EM12", 1200.0);
    const KEPT: &str = "Tx=Rx holds until the next station is started";

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4);
    if by == By::Auto {
        course.sets_auto(true);
    }

    let cq = HIM.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    starts_on(&mut course, by, &cq.text);
    let report = course.report_for(&cq.text);
    let call = "W9XYZ K1ABC FN42";
    course.begins(call);
    course.run(1000);
    presses_tx_equals_rx(&course);
    course.transmission_ends();
    went_out_at(
        &course,
        OPERATORS_HZ,
        "a signal on the air stays where it is",
    );
    // Unanswered, and his own signal lies on the Tx offset: Auto would move for either.
    for _ in 0..2 {
        course.hears_all(std::slice::from_ref(&cq));
        course.sends(call);
        went_out_at(&course, HIM.hz, KEPT);
    }
    // He repeats his report: no progress, and Auto would move off his signal.
    for _ in 0..2 {
        course.hears_all(&[HIM.says("-10")]);
        course.sends(&format!("W9XYZ K1ABC R{report}"));
        went_out_at(&course, HIM.hz, KEPT);
    }
    course.logs(HIM.callsign);
    course.hears_all(&[HIM.says("RR73")]);
    course.sends("W9XYZ K1ABC 73");
    went_out_at(&course, HIM.hz, KEPT);

    let cq = NEXT.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    starts_on(&mut course, by, &cq.text);
    let report = course.report_for(&cq.text);
    let call = "N5KO K1ABC FN42";
    course.sends(call);
    went_out_clear_of(&course, NEXT.hz);
    let first_hz = went_out_hz(&course);
    course.hears_all(std::slice::from_ref(&cq));
    course.sends(call);
    went_out_clear_of(&course, NEXT.hz);
    // The same message again has the same sound, moved by as much as the Tx offset.
    let moved_hz = (went_out_hz(&course) - first_hz).abs();
    match by {
        By::Hand => assert!(moved_hz < 1.0, "by hand nothing moves it: {moved_hz} Hz"),
        By::Auto => assert!(
            moved_hz > FT4_SIGNAL_HZ as f64 - 1.0,
            "Auto moves again after an unanswered call: {moved_hz} Hz"
        ),
    }

    course.hears_all(&[NEXT.says("-10")]);
    presses_tx_equals_rx(&course);
    for _ in 0..2 {
        course.sends(&format!("N5KO K1ABC R{report}"));
        went_out_at(&course, NEXT.hz, "pressed after his answer");
        course.hears_all(&[NEXT.says("-10")]);
    }
    course.sends(&format!("N5KO K1ABC R{report}"));
    course.logs(NEXT.callsign);
    course.hears_all(&[NEXT.says("RR73")]);
    course.sends("N5KO K1ABC 73");
    went_out_at(&course, NEXT.hz, "pressed after his answer");
    assert_eq!(course.program.auto_on(A), by == By::Auto, "Auto stays");
    course.ends();
}

/// Else the transmitter leaves the frequency the operator chose, or jumps on the air, and the QSO is
/// lost; or the next station is covered by our own signal.
// Proves: TC-010-056
#[test]
fn by_hand_tx_equals_rx_holds_to_the_end_of_the_qso_and_the_next_station_gets_a_new_tx_offset() {
    pressed_in_a_call_and_after_an_answer(By::Hand);
}

/// The same with Auto, which else moves off the frequency the operator chose, or never moves again.
// Proves: TC-010-056
#[test]
fn with_auto_tx_equals_rx_holds_to_the_end_of_the_qso_and_auto_moves_again_at_the_next_station() {
    pressed_in_a_call_and_after_an_answer(By::Auto);
}

/// The station answers elsewhere than he called CQ, and moves again with a repeat: the Rx offset goes
/// with his messages to the shack and with no other, and the Tx offset moves by Tx=Rx alone.
#[track_caller]
fn answered_on_other_frequencies(by: By, mode: OperatingMode) {
    const HIM: Other = Other::new("W9XYZ", "EN37", 1601.0);
    const ANSWERS: Other = Other { hz: 1121.0, ..HIM };
    const REPEATS: Other = Other { hz: 1740.0, ..HIM };
    const TO_ANOTHER: Other = Other { hz: 1400.0, ..HIM };
    /// His 73 to us needs no answer, so that Auto stays with the station.
    const SAYS_73_TO_US: Other = Other::new("JA1ABC", "PM95", 800.0);
    const TX_STAYS: &str = "the Tx offset does not follow the station";

    let folder = TestFolder::new();
    let mut course = started(&folder, mode);
    if by == By::Auto {
        course.sets_auto(true);
    }
    let cq = HIM.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    starts_on(&mut course, by, &cq.text);
    let answer = format!("W9XYZ K1ABC R{}", course.report_for(&cq.text));
    course.sends("W9XYZ K1ABC FN42");
    rx_offset_is(&course, HIM.hz, "where he was called");
    let tx_hz = tx_offset_hz(&course);
    assert!(
        (tx_hz - ANSWERS.hz).abs() > 100.0,
        "inconclusive: the Tx offset is already where he answers, {tx_hz} Hz"
    );

    course.hears_all(&[ANSWERS.says("-10")]);
    rx_offset_is(&course, ANSWERS.hz, "the Rx offset goes where he answers");
    assert_eq!(tx_offset_hz(&course), tx_hz, "{TX_STAYS}");
    presses_tx_equals_rx(&course);
    course.sends(&answer);
    went_out_at(&course, ANSWERS.hz, "Tx=Rx sends where he answered");

    // Nothing from him to us in this period, so that no message of his hides a wrong move.
    let not_for_the_offset = [TO_ANOTHER.sends("N5KO W9XYZ -07"), SAYS_73_TO_US.says("73")];
    course.hears_all(&not_for_the_offset);
    let why = "neither his message to another nor another's to us moves the Rx offset";
    rx_offset_is(&course, ANSWERS.hz, why);
    course.sends(&answer);
    rx_offset_is(&course, ANSWERS.hz, why);

    course.hears_all(&[REPEATS.says("-10")]);
    rx_offset_is(&course, REPEATS.hz, "the Rx offset goes with his repeat");
    course.sends(&answer);
    assert_eq!(tx_offset_hz(&course), ANSWERS.hz, "{TX_STAYS}");
    went_out_at(&course, ANSWERS.hz, TX_STAYS);

    course.logs(HIM.callsign);
    course.hears_all(&[REPEATS.says("RR73")]);
    course.sends("W9XYZ K1ABC 73");
    course.ends();
}

/// Else the Rx sign stands away from the station, and Tx=Rx sends there or on another station's
/// signal.
// Proves: TC-010-056
#[test]
fn by_hand_in_ft8_the_rx_offset_goes_with_the_stations_messages_to_us_and_the_tx_offset_stays() {
    answered_on_other_frequencies(By::Hand, OperatingMode::Ft8);
}

/// The same with Auto, where nobody watches the frequencies.
// Proves: TC-010-056
#[test]
fn with_auto_in_ft4_the_rx_offset_goes_with_the_stations_messages_to_us_and_the_tx_offset_stays() {
    answered_on_other_frequencies(By::Auto, OperatingMode::Ft4);
}

/// The CQ stays where the operator put it with Tx=Rx until a station is started.
#[track_caller]
fn pressed_during_a_cq(by: By) {
    const RX_HZ: f64 = 900.0;
    /// His CQ is for Europe, on the Tx offset: Auto's CQ would move off it.
    const NOT_FOR_US: Other = Other::new("JA1ABC", "PM95", RX_HZ);
    /// Answers on our own frequency.
    const ANSWERS: Other = Other::new("W9XYZ", "EN37", RX_HZ);
    const CQ: &str = "CQ K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4);
    course.program.strategy_changed(A, |strategy| {
        strategy.auto_keys.cq_when_idle = true;
        strategy.auto_keys.cq_wait_periods = 4;
    });
    let set = SetRxOffset {
        frequency_hz: RX_HZ,
    };
    let answer = course.program.station_act(A, StationAct::SetRxOffset(set));
    assert!(taken(&answer), "the Rx offset: {answer:?}");
    match by {
        By::Hand => course.starts_cq(),
        By::Auto => {
            course.sets_auto(true);
            let within = 10 * period_ms(OperatingMode::Ft4);
            course.run_until("Auto's CQ", within, |p| {
                p.message_to_send(A).as_deref() == Some(CQ)
            });
        }
    }
    course.sends(CQ);
    let before_hz = went_out_hz(&course);
    assert!(
        (before_hz - RX_HZ).abs() > 2.0 * FT4_SIGNAL_HZ as f64,
        "inconclusive: the CQ is at the Rx offset without Tx=Rx, around {before_hz} Hz"
    );
    presses_tx_equals_rx(&course);
    for _ in 0..2 {
        course.hears_all(&[NOT_FOR_US.cq("EU ")]);
        course.sends(CQ);
        went_out_at(&course, RX_HZ, "the CQ stays where Tx=Rx put it");
    }

    // He is called by itself, by hand as with Auto.
    let calls = ANSWERS.calls();
    course.hears_all(std::slice::from_ref(&calls));
    let report = course.report_for(&calls.text);
    course.sends(&format!("W9XYZ K1ABC {report}"));
    went_out_clear_of(&course, ANSWERS.hz);
    course.hears_all(&[ANSWERS.says("R-10")]);
    course.logs(ANSWERS.callsign);
    course.sends("W9XYZ K1ABC RR73");
    if by == By::Auto {
        assert!(course.program.auto_on(A), "Auto stays on");
        course.sets_auto(false);
    }
    course.ends();
}

/// Else the CQ leaves the frequency the operator chose for it.
// Proves: TC-010-056
#[test]
fn a_cq_by_hand_stays_where_tx_equals_rx_put_it_until_a_station_is_started() {
    pressed_during_a_cq(By::Hand);
}

/// The same for Auto's CQ, which else moves off another station's signal.
// Proves: TC-010-056
#[test]
fn a_cq_of_auto_stays_where_tx_equals_rx_put_it_until_a_station_is_started() {
    pressed_during_a_cq(By::Auto);
}

/// The operator's later choice counts: else it is undone, or Auto stands still for good.
// Proves: TC-010-056
#[test]
fn a_tx_offset_set_after_tx_equals_rx_holds_by_hand_and_auto_switched_on_then_chooses_again() {
    const HIM: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const SET_LATER_HZ: f64 = 1700.0;
    /// On the operator's later offset, and his CQ is for Europe.
    const ON_IT: Other = Other::new("JA1ABC", "PM95", SET_LATER_HZ);
    const CALL: &str = "W9XYZ K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4);
    let cq = HIM.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    presses_tx_equals_rx(&course);
    course.sends(CALL);
    went_out_at(&course, HIM.hz, "Tx=Rx");
    sets_tx_offset(&course, SET_LATER_HZ);
    for _ in 0..2 {
        course.hears_all(std::slice::from_ref(&cq));
        course.sends(CALL);
        went_out_at(
            &course,
            SET_LATER_HZ,
            "the operator's later Tx offset holds",
        );
    }
    let before_hz = went_out_hz(&course);
    course.sets_auto(true);
    course.hears_all(&[cq, ON_IT.cq("EU ")]);
    course.sends(CALL);
    let moved_hz = (went_out_hz(&course) - before_hz).abs();
    assert!(
        moved_hz > FT4_SIGNAL_HZ as f64 - 1.0,
        "Auto chooses again, off the other station's signal: moved by {moved_hz} Hz"
    );
    course.sets_auto(false);
    course.halts_qso();
    course.ends();
}

/// A Hound calls where the operator put it with Tx=Rx, below its own range, and answers the Fox where
/// the Fox tells.
#[track_caller]
fn pressed_as_a_hound(by: By) {
    /// Where the Fox calls CQ, and where it gives us its report.
    const FOX: Other = Other::new("W9XYZ", "EN37", 600.0);
    const FOX_REPORTS: Other = Other { hz: 400.0, ..FOX };
    const CALL: &str = "W9XYZ K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft8);
    // Below the Hound's range, so that its own rule moves the first call ('CL-024-04').
    sets_tx_offset(&course, 900.0);
    let program = &course.program;
    let answer = program.set_special_activity(A, Activity::Hound, None);
    assert!(taken(&answer), "the special activity: {answer:?}");
    course.run_until("the Hound", 10 * STEP_MS, |p| {
        p.activity_in_force(A) == Some(Activity::Hound)
    });

    let cq = FOX.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    // Auto starts nothing as a Hound: the operator calls the Fox, and Auto is switched on after it.
    course.double_clicks(&cq.text);
    course.sends(CALL);
    let hz = went_out_hz(&course);
    assert!(
        hz >= 1000.0,
        "without Tx=Rx a Hound calls from 1000 Hz up: {hz} Hz"
    );
    if by == By::Auto {
        course.sets_auto(true);
    }
    presses_tx_equals_rx(&course);
    for _ in 0..2 {
        course.hears_all(&[FOX.sends("N5KO W9XYZ -07")]);
        course.sends(CALL);
        went_out_at(&course, FOX.hz, "Tx=Rx holds before the Fox has answered");
    }
    let reports = FOX_REPORTS.says("-10");
    course.hears_all(std::slice::from_ref(&reports));
    rx_offset_is(
        &course,
        FOX.hz,
        "a Hound's Rx offset stays where the Fox was called, so that Tx=Rx calls there",
    );
    let report = course.report_for(&reports.text);
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    went_out_at(
        &course,
        FOX_REPORTS.hz,
        "the Fox listens for the answer on the frequency of its report",
    );
    course.logs(FOX.callsign);
    course.hears_all(&[FOX_REPORTS.says("RR73")]);
    assert_eq!(course.program.auto_on(A), by == By::Auto, "Auto stays");
    course.ends();
}

/// Else the Hound's own rule takes the call from where the operator put it, or the Fox does not hear
/// the answer.
// Proves: TC-010-056
#[test]
fn a_hound_by_hand_calls_where_tx_equals_rx_put_it_and_answers_the_fox_where_the_fox_tells() {
    pressed_as_a_hound(By::Hand);
}

/// The same with Auto on.
// Proves: TC-010-056
#[test]
fn a_hound_with_auto_on_calls_where_tx_equals_rx_put_it_and_answers_the_fox_where_the_fox_tells() {
    pressed_as_a_hound(By::Auto);
}
