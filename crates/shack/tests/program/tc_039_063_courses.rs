//! TC-039-063 'An OtherStation double-clicked while Auto is on is called at once': its courses, on
//! the assembled program with TestFakes at the OutsideThings and the test's clock. What holds in
//! every course, `common::course` checks at each step: nothing is sent and nothing is logged but
//! what the course tells.

use wsjt_rust_qso::StartRefusal;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{LeaveMode, OperatingMode};

use crate::common::course::{Course, Other};
use crate::common::program::{period_ms, taken, CALLSIGN};
use crate::common::signal::Signal;
use crate::common::TestFolder;
use crate::tc_000_020_courses::{count, imported, qso};
use crate::tc_039_062_courses::{given_up, started, with, works, works_caller};

/// Worked before, so that Auto calls him only where the operator chose him.
pub const WORKED_BEFORE: Other = Other::new("DK5AB", "JO62", 2300.0);
/// Worked before too.
const WORKED_BEFORE_TOO: Other = Other::new("DL1XYZ", "JN58", 2000.0);
pub const TOP: Other = Other::new("N5KO", "EM12", 1700.0);

/// The program with both in its log, and another one behind them: who is logged last gives no record
/// when he is worked again.
#[track_caller]
pub fn started_with_worked_before(folder: &TestFolder) -> Course {
    let mut course = started(folder);
    let calls = [
        (WORKED_BEFORE.callsign, "120000"),
        (WORKED_BEFORE_TOO.callsign, "120100"),
        ("PY2XYZ", "120200"),
    ];
    let log = calls.map(|(call, time_on)| qso(OperatingMode::Ft4, CALLSIGN, call, time_on));
    let added = imported(&mut course, &format!("<eoh>\n{}", log.concat()));
    assert_eq!(added, [count(CALLSIGN, 3, 0)], "inconclusive: the log");
    course
}

pub fn our_call(other: &Other) -> String {
    format!("{} K1ABC FN42", other.callsign)
}

/// The rest of a QSO whose OtherStation has sent his report: ours, his RR73 with the record, and
/// our 73.
#[track_caller]
pub fn finishes(course: &mut Course, other: &Other, our_report: &str, also: &[Signal]) {
    let call = other.callsign;
    course.sends(&format!("{call} K1ABC R{our_report}"));
    course.logs(call);
    course.hears_all(&with(other.says("RR73"), also));
    course.sends(&format!("{call} K1ABC 73"));
}

/// The OtherStation chosen is called though Auto by itself would call him never or not now; else
/// the operator's choice is lost.
// Proves: TC-039-063
#[test]
fn a_station_in_its_retry_pause_and_one_worked_before_are_called_at_once_and_then_the_top_line() {
    const PAUSED: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const TOP_LATER: Other = Other::new("K6ABC", "CM87", 700.0);

    let folder = TestFolder::new();
    let mut course = started_with_worked_before(&folder);
    course.program.strategy_changed(A, |strategy| {
        assert_eq!(strategy.auto_keys.leave_mode, LeaveMode::Calls);
        strategy.auto_keys.leave_calls = Some(1);
    });
    course.sets_auto(true);
    course.hears_all(&[PAUSED.cq("")]);
    course.sends(&our_call(&PAUSED));
    course.hears_all(&[PAUSED.cq("")]);
    course.sends_nothing(1);
    given_up(&course, &PAUSED);

    for (chosen, top) in [(PAUSED, TOP), (WORKED_BEFORE, TOP_LATER)] {
        let cq = chosen.cq("");
        course.hears_all(std::slice::from_ref(&cq));
        course.sends_nothing(1);
        assert!(!course.program.may_be_called(A, &cq.text), "{chosen:?}");
        course.hears_all(std::slice::from_ref(&cq));
        course.double_clicks(&cq.text);
        works(&mut course, &chosen, &[top.cq("")]);
        course.hears_all(&[top.cq("")]);
        works(&mut course, &top, &[]);
    }
    course.sets_auto(false);
    course.ends();
}

/// Auto's own CQ must not keep the operator's choice waiting.
// Proves: TC-039-063
#[test]
fn a_station_chosen_during_autos_cq_is_called_in_its_place_and_then_the_top_line() {
    const CQ: &str = "CQ K1ABC FN42";

    let folder = TestFolder::new();
    let mut course = started_with_worked_before(&folder);
    course.program.strategy_changed(A, |strategy| {
        strategy.auto_keys.cq_when_idle = true;
        strategy.auto_keys.cq_wait_periods = 4;
    });
    course.sets_auto(true);
    let within = 10 * period_ms(OperatingMode::Ft4);
    course.run_until("Auto's CQ", within, |p| {
        p.message_to_send(A).as_deref() == Some(CQ)
    });
    course.sends(CQ);
    let cq = WORKED_BEFORE.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    works(&mut course, &WORKED_BEFORE, &[TOP.cq("")]);
    course.hears_all(&[TOP.cq("")]);
    works(&mut course, &TOP, &[]);
    course.sets_auto(false);
    course.ends();
}

/// The operator's choice is called at least once, also where somebody else has called before it. If
/// he is silent then, the one who calls must not go away unanswered.
// Proves: TC-039-063
#[test]
fn a_station_chosen_is_called_before_a_waiting_caller_who_comes_next_when_he_is_silent() {
    const SILENT: Other = Other::new("JA1ABC", "PM95", 1700.0);
    const CALLER: Other = Other {
        snr_db: -11.0,
        ..Other::new("G4ABC", "IO91", 700.0)
    };

    let folder = TestFolder::new();
    let mut course = started_with_worked_before(&folder);
    course.sets_auto(true);
    let cqs = [SILENT.cq(""), WORKED_BEFORE.cq("")];
    course.hears_all(&cqs);
    course.sends(&our_call(&SILENT));
    course.hears_all_and_before_the_list(&with(CALLER.calls(), &cqs), |course| {
        course.double_clicks(&WORKED_BEFORE.cq("").text);
    });
    course.sends(&our_call(&WORKED_BEFORE));

    course.hears_all(&[WORKED_BEFORE.cq("")]);
    works_caller(&mut course, &CALLER, &[WORKED_BEFORE.cq("")]);
    course.hears_all(&[WORKED_BEFORE.cq("")]);
    course.sends_nothing(1);
    course.sets_auto(false);
    course.ends();
}

/// The operator sees somebody he wants more, while the present one has just answered. He must not wait
/// for the end of that QSO, and the one he left must not be forgotten.
// Proves: TC-039-063
#[test]
fn in_an_answered_qso_the_station_double_clicked_last_is_called_next_and_the_one_left_after_him() {
    const ANSWERS: Other = Other {
        snr_db: -11.0,
        ..Other::new("K6ABC", "CM87", 1700.0)
    };
    /// Double-clicked first. Auto by itself calls neither him nor the one clicked once.
    const REPLACED: Other = WORKED_BEFORE;
    const CHOSEN: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const CLICKED_ONCE: Other = WORKED_BEFORE_TOO;
    /// Nearer than the middle of the United States, which places the one left by his report, and
    /// stronger: the operating strategy puts him behind that one.
    const CALLER: Other = Other::new("W3ABC", "FM19", 700.0);

    let folder = TestFolder::new();
    let mut course = started_with_worked_before(&folder);
    course.sets_auto(true);
    let not_chosen = [REPLACED.cq(""), CLICKED_ONCE.cq("")];
    let chosen_cq = CHOSEN.cq("");
    course.hears_all(&with(ANSWERS.cq(""), &with(chosen_cq.clone(), &not_chosen)));
    course.sends(&our_call(&ANSWERS));
    let to_the_chosen = course.report_for(&chosen_cq.text);

    let answer = [ANSWERS.says("-10"), CALLER.calls()];
    course.hears_all_and_before_the_list(&answer, |course| {
        course.double_clicks(&REPLACED.cq("").text);
        course.double_clicks(&chosen_cq.text);
        let answer = course.program.click(CLICKED_ONCE.callsign);
        assert!(taken(&answer), "the click: {answer:?}");
    });
    let own_period = |course: &Course, heard: &Signal| {
        let heard = course.program.heard(A, &heard.text).expect("heard before");
        heard.period_start_ms + period_ms(OperatingMode::Ft4)
    };
    course.sends(&our_call(&CHOSEN));
    course.sent_in(own_period(&course, &answer[0]));
    course.hears_all(&with(CHOSEN.says("-10"), &not_chosen));
    finishes(&mut course, &CHOSEN, &to_the_chosen, &not_chosen);

    // He still has his report to get an answer to, and so he waits like who calls.
    let to_the_first = course.report_for(&ANSWERS.says("-10").text);
    finishes(&mut course, &ANSWERS, &to_the_first, &not_chosen);
    works_caller(&mut course, &CALLER, &not_chosen);
    course.hears_all(&not_chosen);
    course.sends_nothing(1);
    course.sets_auto(false);
    course.ends();
}

/// A 73 says that he is done with us. A call would only disturb him, and the QSO that runs must not
/// be lost by the wrong DoubleClick; the operator is told why nothing happens.
// Proves: TC-039-063
#[test]
fn a_double_click_on_a_station_that_said_73_is_refused_with_the_reason_and_the_running_qso_goes_on()
{
    const DONE: Other = Other::new("W9XYZ", "EN37", 1200.0);

    let folder = TestFolder::new();
    let mut course = started_with_worked_before(&folder);
    course.sets_auto(true);
    course.hears_all(&[DONE.calls()]);
    works_caller(&mut course, &DONE, &[]);
    course.hears_all(&[DONE.says("73"), TOP.cq("")]);
    let report = course.report_for(&TOP.cq("").text);
    course.sends(&our_call(&TOP));
    course.hears_all(&[TOP.says("-10")]);
    // His call is older than his 73, which says how it stands with him.
    for clicked in [DONE.says("73"), DONE.calls()] {
        course.double_click_refused(&clicked.text, StartRefusal::NothingToAnswer);
    }
    finishes(&mut course, &TOP, &report, &[]);
    course.sets_auto(false);
    course.ends();
}

/// An OtherStation that does not hear us must not hold Auto for ever, also where the operator chose
/// him.
// Proves: TC-039-063
#[test]
fn a_station_chosen_that_never_answers_is_left_by_the_leave_mode_and_then_the_top_line_is_called() {
    let folder = TestFolder::new();
    let mut course = started_with_worked_before(&folder);
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    course.sets_auto(true);
    let cq = WORKED_BEFORE.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    for _ in 0..keys.leave_calls.expect("leaveCalls") {
        course.sends(&our_call(&WORKED_BEFORE));
        course.hears_all(&[TOP.cq("")]);
    }
    works(&mut course, &TOP, std::slice::from_ref(&cq));
    course.hears_all(&[cq]);
    course.sends_nothing(1);
    course.sets_auto(false);
    course.ends();
}

/// An OwnStation that hears nothing must not transmit. The operator is told at once, and no call
/// goes out by itself long after his DoubleClick.
// Proves: TC-039-063
#[test]
fn a_double_click_while_receive_is_not_ready_is_refused_and_not_made_up_for_once_it_is_ready() {
    let folder = TestFolder::new();
    let mut course = started_with_worked_before(&folder);
    course.sets_auto(true);
    let cq = WORKED_BEFORE.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.sends_nothing(1);
    course.program.audio.input_there(false);
    let within = period_ms(OperatingMode::Ft4);
    course.run_until("receive not ready", within, |p| !p.receive_ready(A));
    course.double_click_refused(&cq.text, StartRefusal::ReceiveNotReady);
    course.sends_nothing(1);

    course.program.audio.input_there(true);
    let within = 10 * period_ms(OperatingMode::Ft4);
    course.run_until("receive ready again", within, |p| p.receive_ready(A));
    course.hears_all(std::slice::from_ref(&cq));
    course.sends_nothing(1);
    course.sets_auto(false);
    course.ends();
}
