//! TC-010-056 'The Rx offset follows the OtherStation, and the Tx offset moves only as the rules
//! say, by hand and with Auto': its courses, on the assembled program with TestFakes at the
//! OutsideThings and the test's clock. The frequency is that of the sound the radio is given, over
//! its dial. Where a new Tx offset is expected, it is judged by the FreeSlots the page shows and
//! the OtherStation's signal ('CL-010-47').

use wsjt_rust_qso::free_slot_choice_limits::CLEARANCE_HZ;
use wsjt_rust_qso::{MoveToFreeSlot, MoveToRxOffset};
use wsjt_rust_receive::SetRxOffset;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, OperatingMode, SplitOperation};
use wsjt_rust_ui::{ActAnswer, StationAct, StationValue, StationValueName};

use crate::common::course::{Course, Other, OTHER_SNR_DB};
use crate::common::program::{
    first_settings, period_ms, put_settings, taken, RadioSetup, Start, TestProgram, DIAL_20M_FT4,
    DIAL_20M_FT8, STEP_MS,
};
use crate::common::signal::{signal, Signal};
use crate::common::TestFolder;

/// Who starts the QSOs and the CQs of a course.
#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    Hand,
    Auto,
}

/// The operator's Tx offset at first.
const OPERATORS_HZ: f64 = 2000.0;

/// A course with the Tx offset at OPERATORS_HZ. Auto moves after every UnansweredCall.
#[track_caller]
fn started(folder: &TestFolder, mode: OperatingMode) -> Course {
    started_from(&Start::in_folder(folder, RadioSetup::Cat), mode)
}

#[track_caller]
fn started_from(start: &Start, mode: OperatingMode) -> Course {
    let course = Course::start(start, mode);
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

/// As the operator does with a Shift-click on the waterfall.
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

/// The operator presses Tx=Rx. Auto, the Rx offset, the OtherStation and the message to send stay.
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

/// The width of a signal of the OperatingMode.
#[track_caller]
fn width_hz(course: &Course) -> f64 {
    let mode = course.program.operating_mode(A).expect("the OperatingMode");
    mode.properties().signal_width_hz as f64
}

/// The FreeSlots the page shows, each from and to in Hz.
#[track_caller]
fn free_slots(course: &Course) -> Vec<(f64, f64)> {
    let name = StationValueName::FreeSlotStatus;
    let status = match course.program.station_value(A, name) {
        Some(StationValue::FreeSlotStatus(Some(status))) => status,
        other => panic!("inconclusive: no FreeSlots on the page: {other:?}"),
    };
    let slots = status.slots.iter();
    slots
        .map(|slot| (slot.lo_hz as f64, slot.hi_hz as f64))
        .collect()
}

/// A whole signal from this offset up lies inside one FreeSlot the page shows.
#[track_caller]
fn in_a_free_slot(course: &Course, hz: f64) -> bool {
    let to_hz = hz + width_hz(course);
    let slots = free_slots(course);
    slots.iter().any(|&(lo, hi)| lo <= hz && to_hz <= hi)
}

/// Without this, a Tx offset that stays would show nothing, or one that moves would be a fault.
#[track_caller]
fn is_in_no_free_slot(course: &Course, hz: f64) {
    assert!(
        !in_a_free_slot(course, hz),
        "inconclusive: {hz} Hz is in a FreeSlot, though an OtherStation was decoded there"
    );
}

/// The mean frequency of the last transmission over the dial, which went out in an own period.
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
    let parity = period.rem_euclid(2);
    assert_eq!(parity, course.own_parity(), "in an own period: {sent:?}");
    let keying = program.cat.keyings().pop().expect("keyed");
    let tone = program.audio.tones().pop().expect("a tone");
    keying.dial_hz + tone.hz() - dial_hz
}

/// The last transmission went out at this Tx offset: the mean of a signal lies above its lowest tone
/// by less than its width.
#[track_caller]
fn went_out_at(course: &Course, tx_offset_hz: f64, why: &str) {
    let hz = went_out_hz(course);
    assert!(
        (0.0..width_hz(course)).contains(&(hz - tx_offset_hz)),
        "{why}: expected at {tx_offset_hz} Hz, went out around {hz} Hz"
    );
}

/// The last transmission went out in a FreeSlot, clear of the OtherStation worked and of its former
/// place. Returns its Tx offset.
#[track_caller]
fn went_out_moved(course: &Course, from_hz: f64, his_hz: f64, why: &str) -> f64 {
    let hz = tx_offset_hz(course);
    went_out_at(course, hz, why);
    let width_hz = width_hz(course);
    assert!(
        (hz - from_hz).abs() >= width_hz,
        "{why}: it went out at {hz} Hz, before it was at {from_hz} Hz"
    );
    assert!(
        (hz - his_hz).abs() >= width_hz + CLEARANCE_HZ as f64,
        "{why}: clear of him at {his_hz} Hz; it went out at {hz} Hz"
    );
    assert!(
        in_a_free_slot(course, hz),
        "{why}: into a FreeSlot; it went out at {hz} Hz"
    );
    hz
}

/// By hand nothing but the operator moves the Tx offset: he may have chosen a place on an
/// OtherStation for a reason, and a double-click that moves it sends his call elsewhere than he set
/// it.
// Proves: TC-010-056
#[test]
fn by_hand_the_calls_go_out_where_the_operator_set_them_also_on_a_station_heard_there() {
    const HIM: Other = Other::new("W9XYZ", "EN37", OPERATORS_HZ);
    const CALL: &str = "W9XYZ K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4);
    let cq = HIM.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    course.sends(CALL);
    is_in_no_free_slot(&course, OPERATORS_HZ);
    went_out_at(&course, OPERATORS_HZ, "the double-click moves nothing");
    for _ in 0..2 {
        course.hears_all(std::slice::from_ref(&cq));
        course.sends(CALL);
        went_out_at(&course, OPERATORS_HZ, "an unanswered call moves nothing");
    }
    course.halts_qso();
    course.ends();
}

/// What the shack did in its own periods before a call.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Before {
    /// It received in them.
    Pause,
    /// The same, and the OtherStation called transmits in them: the own parity changes with the
    /// call.
    PauseInHisPeriods,
    /// It called another OtherStation in the last two.
    Calls,
}

/// The OtherStations that fill the band in the periods in which the OtherStation called does not
/// transmit: there a signal has room only at OPERATORS_HZ and at FREE_IN_THE_OTHERS_HZ. None of
/// them calls us.
fn full_band() -> Vec<Signal> {
    const TAKEN_HZ: [f64; 15] = [
        320.0, 420.0, 580.0, 740.0, 900.0, 1100.0, 1260.0, 1420.0, 1580.0, 1740.0, 1900.0, 2100.0,
        2260.0, 2420.0, 2580.0,
    ];
    let callsigns = ('A'..='O').map(|letter| format!("CQ EU N1A{letter} FN42"));
    let own_stations = callsigns.zip(TAKEN_HZ);
    own_stations
        .map(|(cq, hz)| signal(&cq, hz).snr(OTHER_SNR_DB))
        .collect()
}

const FREE_IN_THE_OTHERS_HZ: f64 = 1000.0;

/// The full band is heard in the periods in which the OtherStation called does not transmit. Who
/// judges by them leaves the Tx offset on him, or moves it onto the OtherStation at
/// FREE_IN_THE_OTHERS_HZ.
#[track_caller]
fn hears_the_full_band(course: &Course) {
    course.hears_all(&full_band());
    // The bars show the period in progress once its list has come.
    course.run(5 * STEP_MS);
    let slots = free_slots(course);
    let is_at =
        |hz: f64| move |&(lo, hi): &(f64, f64)| (hz - 50.0..=hz).contains(&lo) && hi < hz + 150.0;
    assert!(
        matches!(&slots[..], [low, high] if is_at(FREE_IN_THE_OTHERS_HZ)(low) && is_at(OPERATORS_HZ)(high)),
        "inconclusive: a signal has room elsewhere in the periods he does not transmit in: {slots:?}"
    );
}

/// With Auto on and split, the Tx offset stands on the OtherStation that is called, and the call
/// starts at once inside the own period: a move that comes after the start would show only in the
/// second call.
#[track_caller]
fn first_call_leaves_his_place(by: By, before: Before) {
    const HIM: Other = Other::new("W9XYZ", "EN37", OPERATORS_HZ);
    const FORMER: Other = Other::new("JA1ABC", "PM95", 1200.0);
    /// Heard with him, and his CQ is for Europe.
    const ANOTHER: Other = Other::new("VK3ABC", "QF22", FREE_IN_THE_OTHERS_HZ);

    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.split = SplitOperation::FakeIt;
    put_settings(&start.data_directory, settings);
    let mut course = started_from(&start, OperatingMode::Ft4);
    course.sets_auto(true);

    if before == Before::Calls {
        // For Europe, so that Auto does not start on him again.
        let cq = FORMER.cq("EU ");
        course.hears_all(std::slice::from_ref(&cq));
        course.double_clicks(&cq.text);
        for _ in 0..2 {
            course.sends("JA1ABC K1ABC FN42");
        }
        course.halts_qso();
        sets_tx_offset(&course, OPERATORS_HZ);
    } else {
        let his_parity = i64::from(before == Before::PauseInHisPeriods);
        course.others_transmit_in(1 - his_parity);
        hears_the_full_band(&course);
        course.others_transmit_in(his_parity);
    }
    // A CQ for Europe is none for us: only the operator starts on him.
    let directive = if by == By::Hand { "EU " } else { "" };
    let cq = HIM.cq(directive);
    let own_period = course.decoded_late(&[cq.clone(), ANOTHER.cq("EU ")], 0);
    if by == By::Hand {
        course.run(1000);
        let hz = tx_offset_hz(&course);
        assert_eq!(hz, OPERATORS_HZ, "nothing is to be sent, so nothing moves");
        course.double_clicks(&cq.text);
    }
    course.sends("W9XYZ K1ABC FN42");
    course.sent_in(own_period);
    is_in_no_free_slot(&course, OPERATORS_HZ);
    is_in_no_free_slot(&course, ANOTHER.hz);
    let why = "the first call leaves his place";
    let hz = went_out_moved(&course, OPERATORS_HZ, HIM.hz, why);
    assert!(
        (hz - ANOTHER.hz).abs() >= width_hz(&course),
        "the first call is clear of the OtherStation in his periods, at {} Hz: it went out at {hz} \
         Hz",
        ANOTHER.hz
    );
    course.sets_auto(false);
    course.halts_qso();
    course.ends();
}

/// A call on his own signal is not heard: also the first one has to go out at a free place, where
/// the operator chose the OtherStation. He transmits in the periods that were ours until then, so
/// that what was free in the periods received before tells nothing.
// Proves: TC-010-056
#[test]
fn with_auto_the_first_call_to_a_double_clicked_station_leaves_his_place_after_a_pause() {
    first_call_leaves_his_place(By::Hand, Before::PauseInHisPeriods);
}

/// The same right after other calls, when the last own periods tell nothing of the band.
// Proves: TC-010-056
#[test]
fn with_auto_the_first_call_to_a_double_clicked_station_leaves_his_place_after_other_calls() {
    first_call_leaves_his_place(By::Hand, Before::Calls);
}

/// The same for an OtherStation Auto chose, where nobody watches the frequencies.
// Proves: TC-010-056
#[test]
fn autos_first_call_to_a_station_leaves_his_place_after_a_pause() {
    first_call_leaves_his_place(By::Auto, Before::Pause);
}

/// The same for an OtherStation Auto chose right after other calls.
// Proves: TC-010-056
#[test]
fn autos_first_call_to_a_station_leaves_his_place_after_other_calls() {
    first_call_leaves_his_place(By::Auto, Before::Calls);
}

/// Before he answers, Auto seeks a place where he hears us. Once he has answered, he hears us there:
/// a move then would lose the QSO, and only the operator may make one.
// Proves: TC-010-056
#[test]
fn with_auto_tx_moves_after_unanswered_calls_and_in_the_running_qso_only_by_free_and_shift_click() {
    const HIM: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const CALL: &str = "W9XYZ K1ABC FN42";
    const SHIFT_CLICK_HZ: f64 = 700.0;
    const STAYS: &str = "in the RunningQSO Auto moves nothing";
    const ON_THE_AIR: &str = "what is on the air stays where it is";

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4);
    course.sets_auto(true);
    let cq = HIM.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    let answer = format!("W9XYZ K1ABC R{}", course.report_for(&cq.text));
    course.sends(CALL);
    went_out_at(&course, OPERATORS_HZ, "a Tx offset in a FreeSlot stays");
    let mut tx_hz = OPERATORS_HZ;
    for _ in 0..2 {
        course.hears_all(std::slice::from_ref(&cq));
        assert!(
            in_a_free_slot(&course, tx_hz),
            "inconclusive: a move for the taken place hides the one for the call"
        );
        course.sends(CALL);
        tx_hz = went_out_moved(&course, tx_hz, HIM.hz, "after an unanswered call");
    }

    let on_it = Other { hz: tx_hz, ..HIM };
    let report = on_it.says("-10");
    course.hears_all(std::slice::from_ref(&report));
    course.sends(&answer);
    is_in_no_free_slot(&course, tx_hz);
    went_out_at(&course, tx_hz, STAYS);
    let another = Other::new("JA1ABC", "PM95", tx_hz);
    course.hears_all(&[HIM.says("-10"), another.cq("EU ")]);
    course.sends(&answer);
    is_in_no_free_slot(&course, tx_hz);
    went_out_at(&course, tx_hz, STAYS);
    let repeat = HIM.says("-10");
    course.hears_all(std::slice::from_ref(&repeat));
    course.double_clicks(&repeat.text);
    course.begins(&answer);
    is_in_no_free_slot(&course, tx_hz);

    course.run(1000);
    let free = StationAct::MoveToFreeSlot(MoveToFreeSlot);
    let pressed = course.program.station_act(A, free);
    assert!(taken(&pressed), "Free: {pressed:?}");
    course.transmission_ends();
    went_out_at(&course, tx_hz, ON_THE_AIR);
    course.hears_all(std::slice::from_ref(&repeat));
    course.begins(&answer);
    course.run(1000);
    let free_hz = tx_offset_hz(&course);
    sets_tx_offset(&course, SHIFT_CLICK_HZ);
    course.transmission_ends();
    went_out_at(&course, free_hz, ON_THE_AIR);
    assert!(
        (free_hz - tx_hz).abs() >= width_hz(&course)
            && (free_hz - HIM.hz).abs() >= width_hz(&course) + CLEARANCE_HZ as f64
            && in_a_free_slot(&course, free_hz),
        "Free moves into another FreeSlot, clear of him: from {tx_hz} to {free_hz} Hz"
    );
    course.hears_all(std::slice::from_ref(&repeat));
    course.sends(&answer);
    went_out_at(&course, SHIFT_CLICK_HZ, "the Shift-click");

    course.logs(HIM.callsign);
    course.hears_all(&[HIM.says("RR73")]);
    course.sends("W9XYZ K1ABC 73");
    went_out_at(&course, SHIFT_CLICK_HZ, "the Shift-click");
    assert!(course.program.auto_on(A), "Auto stays on");
    course.ends();
}

/// The Tx offset stays where the operator put it with Tx=Rx, before and after the answer, to the end
/// of the QSO. At the next OtherStation it stays by hand, and Auto is free to move it again.
#[track_caller]
fn pressed_in_a_call_and_after_an_answer(by: By) {
    const HIM: Other = Other::new("W9XYZ", "EN37", 1200.0);
    /// On the same frequency, so that an offset still kept would cover him.
    const NEXT: Other = Other::new("N5KO", "EM12", 1200.0);
    const NEXT_ANSWERS: Other = Other { hz: 1500.0, ..NEXT };
    const KEPT: &str = "Tx=Rx holds for the entire QSO";

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4);
    if by == By::Auto {
        course.sets_auto(true);
    }

    let cq = HIM.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    starts_on(&mut course, by, &cq.text);
    let mut report = course.report_for(&cq.text);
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
    for is_clicked_again in [false, true, false] {
        course.hears_all(std::slice::from_ref(&cq));
        if is_clicked_again {
            // None was sent yet, so it is that of the message he is called on now ('CL-010-12').
            report = course.report_for(&cq.text);
            course.double_clicks(&cq.text);
        }
        course.sends(call);
        went_out_at(&course, HIM.hz, KEPT);
    }
    // He repeats his report: no progress, and his signal lies on the Tx offset.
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
    let mut tx_hz = HIM.hz;
    for is_first in [true, false] {
        if !is_first {
            course.hears_all(std::slice::from_ref(&cq));
        }
        course.sends(call);
        match by {
            By::Hand => went_out_at(&course, HIM.hz, "by hand it stays at the next OtherStation"),
            By::Auto => {
                let why = "at the next OtherStation Auto moves again";
                tx_hz = went_out_moved(&course, tx_hz, NEXT.hz, why);
            }
        }
    }

    course.hears_all(&[NEXT_ANSWERS.says("-10")]);
    presses_tx_equals_rx(&course);
    for _ in 0..2 {
        course.sends(&format!("N5KO K1ABC R{report}"));
        went_out_at(&course, NEXT_ANSWERS.hz, "pressed after his answer");
        course.hears_all(&[NEXT_ANSWERS.says("-10")]);
    }
    course.sends(&format!("N5KO K1ABC R{report}"));
    course.logs(NEXT.callsign);
    course.hears_all(&[NEXT_ANSWERS.says("RR73")]);
    course.sends("N5KO K1ABC 73");
    went_out_at(&course, NEXT_ANSWERS.hz, "pressed after his answer");
    assert_eq!(course.program.auto_on(A), by == By::Auto, "Auto stays");
    course.ends();
}

/// Else the transmitter leaves the frequency the operator chose, or jumps on the air, and the QSO is
/// lost.
// Proves: TC-010-056
#[test]
fn by_hand_tx_equals_rx_holds_to_the_end_of_the_qso_and_at_the_next_station() {
    pressed_in_a_call_and_after_an_answer(By::Hand);
}

/// The same with Auto, which else moves off the frequency the operator chose, or never moves again
/// and covers the next OtherStation with our own signal.
// Proves: TC-010-056
#[test]
fn with_auto_tx_equals_rx_holds_to_the_end_of_the_qso_and_auto_moves_again_at_the_next_station() {
    pressed_in_a_call_and_after_an_answer(By::Auto);
}

/// Else Auto calls CQ on another OtherStation's signal, only because a QSO before it was worked
/// there.
// Proves: TC-010-056
#[test]
fn autos_cq_after_a_qso_with_tx_equals_rx_leaves_the_taken_place_before_it_goes_out() {
    const HIM: Other = Other::new("W9XYZ", "EN37", 1200.0);
    /// His CQ is for Europe, on the Tx offset.
    const NOT_FOR_US: Other = Other::new("JA1ABC", "PM95", 1200.0);
    const CQ: &str = "CQ K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4);
    course.program.strategy_changed(A, |strategy| {
        strategy.auto_keys.cq_when_idle = true;
        strategy.auto_keys.cq_wait_periods = 4;
    });
    course.sets_auto(true);
    let cq = HIM.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    let report = course.report_for(&cq.text);
    course.begins("W9XYZ K1ABC FN42");
    presses_tx_equals_rx(&course);
    course.transmission_ends();
    course.hears_all(&[HIM.says("-10")]);
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    course.logs(HIM.callsign);
    course.hears_all(&[HIM.says("RR73")]);
    course.sends("W9XYZ K1ABC 73");
    went_out_at(&course, HIM.hz, "Tx=Rx holds for the entire QSO");

    let calls_cq = |p: &TestProgram| p.message_to_send(A).as_deref() == Some(CQ);
    for _ in 0..4 {
        if !calls_cq(&course.program) {
            course.hears_all(&[NOT_FOR_US.cq("EU ")]);
            // The list of his period comes right after his message.
            course.run(5 * STEP_MS);
        }
    }
    course.sends(CQ);
    is_in_no_free_slot(&course, HIM.hz);
    went_out_moved(&course, HIM.hz, NOT_FOR_US.hz, "Auto's first CQ");
    course.sets_auto(false);
    course.halts_qso();
    course.ends();
}

/// The OtherStation answers elsewhere than he called CQ, and moves again with a repeat: the Rx
/// offset goes with his messages to the shack and with no other, and the Tx offset moves by Tx=Rx
/// alone.
#[track_caller]
fn answered_on_other_frequencies(by: By, mode: OperatingMode) {
    const HIM: Other = Other::new("W9XYZ", "EN37", 1601.0);
    const ANSWERS: Other = Other { hz: 1121.0, ..HIM };
    const REPEATS: Other = Other { hz: 1740.0, ..HIM };
    const TO_ANOTHER: Other = Other { hz: 1400.0, ..HIM };
    /// His 73 to us needs no answer, so that Auto stays with the OtherStation.
    const SAYS_73_TO_US: Other = Other::new("JA1ABC", "PM95", 800.0);
    const TX_STAYS: &str = "the Tx offset does not follow the OtherStation";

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

/// Else the Rx sign stands away from the OtherStation, and Tx=Rx sends there or on another
/// OtherStation's signal.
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

/// The CQ stays where the operator put it with Tx=Rx. The OtherStation that answers it is called
/// there by hand, and clear of his signal with Auto.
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
        (before_hz - RX_HZ).abs() > 2.0 * width_hz(&course),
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
    match by {
        By::Hand => went_out_at(&course, RX_HZ, "by hand nothing moves it after the CQ"),
        By::Auto => {
            went_out_moved(&course, RX_HZ, ANSWERS.hz, "Auto's first call after the CQ");
        }
    }
    course.hears_all(&[ANSWERS.says("R-10")]);
    course.logs(ANSWERS.callsign);
    course.sends("W9XYZ K1ABC RR73");
    if by == By::Auto {
        assert!(course.program.auto_on(A), "Auto stays on");
        course.sets_auto(false);
    }
    course.ends();
}

/// Else the CQ, or the answer to who calls, leaves the frequency the operator chose for it.
// Proves: TC-010-056
#[test]
fn a_cq_by_hand_stays_where_tx_equals_rx_put_it_and_so_does_the_answer_to_the_caller() {
    pressed_during_a_cq(By::Hand);
}

/// The same for Auto's CQ, which else moves off another OtherStation's signal.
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
    course.sets_auto(true);
    course.hears_all(&[cq, ON_IT.cq("EU ")]);
    course.sends(CALL);
    let why = "Auto chooses again, off the OtherStation's signal";
    went_out_moved(&course, SET_LATER_HZ, HIM.hz, why);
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
