//! TC-010-031 'A QSO or a CQ ended, and whom the OwnStation still calls': its endings, on the
//! assembled program with TestFakes at the OutsideThings and the test's clock. What holds in every
//! one, `common::course` checks at each step.

use wsjt_rust_auto::WaitReason;
use wsjt_rust_qso::{LeaveCount, LeaveReason, Leaving};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{AutoKeys, LeaveMode, OperatingMode};
use wsjt_rust_ui::{StationValue, StationValueName};

use crate::common::course::{Course, Other};
use crate::common::program::{period_ms, RadioSetup, Start, TestProgram, OTHER, STEP_MS};
use crate::common::TestFolder;
use crate::tc_039_062_courses::works_caller;

const CQ: &str = "CQ K1ABC FN42";
const HIS_CQ: &str = "CQ W9XYZ EN37";
const OUR_CALL: &str = "W9XYZ K1ABC FN42";
const HIS_REPORT: &str = "K1ABC W9XYZ -10";

/// Started, with these keys altered in the operating strategy selected.
fn started_with(folder: &TestFolder, change: impl FnOnce(&mut AutoKeys)) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    let course = Course::start(&start, OperatingMode::Ft4);
    course
        .program
        .strategy_changed(A, |strategy| change(&mut strategy.auto_keys));
    course
}

/// Our answer to HIS_REPORT, in a QSO started on this message of his.
#[track_caller]
fn our_report(course: &Course, started_on: &str) -> String {
    format!("W9XYZ K1ABC R{}", course.report_for(started_on))
}

#[track_caller]
fn left_with(course: &Course, leave_reason: LeaveReason) {
    let left = Leaving {
        other_callsign: OTHER.into(),
        leave_reason,
    };
    assert_eq!(
        course.program.station_value(A, StationValueName::Left),
        Some(StationValue::Left(Some(left)))
    );
}

/// Whether the OwnStation reports that it calls CQ.
#[track_caller]
fn calls_cq(program: &TestProgram) -> bool {
    match program.station_value(A, StationValueName::CallsCq) {
        Some(StationValue::CallsCq(calls)) => calls,
        other => panic!("callsCQ given: {other:?}"),
    }
}

/// The operator starts a CQ, and the OwnStation reports it at once.
#[track_caller]
fn starts_cq(course: &mut Course) {
    course.starts_cq();
    course.run_until("the CQ reported", 5 * STEP_MS, calls_cq);
}

/// The CQ goes out, not for the last time: the OwnStation reports the CQ at every step of the
/// transmission and of the pause, until shortly before the next one.
#[track_caller]
fn sends_a_cq_and_calls_on(course: &mut Course) {
    course.begins(CQ);
    let period = period_ms(OperatingMode::Ft4);
    let until = course.program.clock.now() + period * 7 / 4;
    course.run_until("the end of the pause", 2 * period, |p| {
        assert!(calls_cq(p), "a CQ goes on, and the operator is not told");
        p.clock.now() >= until
    });
    course.transmission_ends();
}

// A CQ without an answer must stop at the chosen limit until the operator starts another, and he must
// see until when his OwnStation calls.
// Proves: TC-010-031
#[test]
fn a_cq_without_an_answer_ends_after_cq_calls_until_the_operator_starts_the_next() {
    let folder = TestFolder::new();
    let mut course = started_with(&folder, |keys| keys.cq_calls = 2);
    for _ in 0..2 {
        starts_cq(&mut course);
        sends_a_cq_and_calls_on(&mut course);
        sends_the_last_cq(&mut course);
        course.sends_nothing(3);
        assert!(!calls_cq(&course.program), "no CQ after the last call");
    }
    course.ends();
}

// An answer to the last CQ must count even during Auto's pause.
// Proves: TC-010-031
#[test]
fn with_auto_on_a_cq_comes_again_after_the_quiet_periods_and_who_answers_its_last_call_is_called() {
    const QUIET: i64 = 4;
    let folder = TestFolder::new();
    let mut course = started_with(&folder, |keys| {
        keys.cq_when_idle = true;
        keys.cq_wait_periods = 1;
        keys.cq_calls = 2;
        keys.cq_quiet_periods = QUIET;
    });
    let period = period_ms(OperatingMode::Ft4);
    course.sets_auto(true);
    course.run_until("Auto's CQ", 4 * period, |p| {
        p.message_to_send(A).as_deref() == Some(CQ)
    });
    sends_a_cq_and_calls_on(&mut course);
    sends_the_last_cq(&mut course);
    course.run_until("Auto's next CQ", (QUIET + 3) * period, |p| {
        let has_cq = p.message_to_send(A).as_deref() == Some(CQ);
        assert_eq!(calls_cq(p), has_cq, "a CQ reported only once Auto calls");
        has_cq
    });
    sends_a_cq_and_calls_on(&mut course);
    // The list of the period after the last CQ does not count; the quiet lists follow, and at the
    // next one, of an own period, Auto starts: the CQ goes out in the own period after that.
    let sent = course.program.sent_items(A);
    let periods = (sent[2].period_start_ms - sent[1].period_start_ms) / period;
    assert_eq!(periods, 1 + QUIET + 1 + 2, "periods from CQ to CQ");

    sends_the_last_cq(&mut course);
    course.hears("K1ABC W9XYZ EN37");
    let report = course.report_for("K1ABC W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC {report}"));
    assert!(!calls_cq(&course.program), "a QSO, and no CQ");
    course.hears("K1ABC W9XYZ R-10");
    course.logs(OTHER);
    course.sends("W9XYZ K1ABC RR73");
    course.sets_auto(false);
    course.ends();
}

/// The OtherStation that has answered the CQ is worked to the end, and no CQ is reported from the
/// start of the report to him on.
#[track_caller]
fn works_after_the_cq(course: &mut Course, other: &Other) {
    let call = other.callsign;
    let report = course.report_for(&other.calls().text);
    course.begins(&format!("{call} K1ABC {report}"));
    assert!(!calls_cq(&course.program), "the CQ ends with his answer");
    course.transmission_ends();
    course.hears_all(&[other.says("R-10")]);
    course.logs(call);
    course.sends(&format!("{call} K1ABC RR73"));
    assert!(!calls_cq(&course.program), "no CQ in the QSO");
}

// The operator must not see a CQ during a QSO, whether the answer was called by itself or by his
// DoubleClick, and his transmitter must not call on after he has stopped the CQ.
// Proves: TC-010-031
#[test]
fn a_cq_ends_at_the_double_click_on_who_answers_it_and_at_halt_qso_during_its_transmission() {
    const ANSWERS: Other = Other::new(OTHER, "EN37", 1200.0);
    const CLICKED: Other = Other::new("N5KO", "EM12", 1200.0);
    let folder = TestFolder::new();
    let mut course = started_with(&folder, |keys| keys.cq_calls = 4);
    starts_cq(&mut course);
    sends_a_cq_and_calls_on(&mut course);
    course.sends(CQ);
    course.hears_all(&[ANSWERS.calls()]);
    works_after_the_cq(&mut course, &ANSWERS);

    // At the DoubleClick, before the list of his period.
    starts_cq(&mut course);
    course.sends(CQ);
    course.hears_all_and_before_the_list(&[CLICKED.calls()], |course| {
        assert!(calls_cq(&course.program), "inconclusive: ended before");
        course.double_clicks(&CLICKED.calls().text);
        course.run_until("the end of the CQ", 5 * STEP_MS, |p| !calls_cq(p));
    });
    works_after_the_cq(&mut course, &CLICKED);

    starts_cq(&mut course);
    course.begins(CQ);
    course.run(1000);
    assert!(calls_cq(&course.program), "more calls would follow");
    course.halts_qso();
    assert!(!calls_cq(&course.program), "Halt QSO ends the CQ at once");
    assert!(course.program.on_air(A), "its transmission goes on");
    course.transmission_ends();
    course.sends_nothing(2);
    assert!(!calls_cq(&course.program), "no CQ after Halt QSO");
    course.ends();
}

/// The CQ goes out for the last time: with its start the CQ has ended, and it goes on to its end.
#[track_caller]
fn sends_the_last_cq(course: &mut Course) {
    course.begins(CQ);
    course.run_until("the end of the CQ", 1000, |p| {
        p.message_to_send(A).is_none()
    });
    assert!(!calls_cq(&course.program), "no CQ once the last call began");
    assert!(course.program.on_air(A), "the last CQ still on the air");
    course.transmission_ends();
}

/// Auto is on. OTHER answers our call with his report and then sends a report in every period, `his`
/// by the number of it from 0: our answer goes four times, he is given up with this LeaveReason, and
/// gets nothing though he goes on.
#[track_caller]
fn repeats_without_end(
    his: impl Fn(usize) -> String,
    reason: LeaveReason,
    change: impl FnOnce(&mut AutoKeys),
) {
    let folder = TestFolder::new();
    let mut course = started_with(&folder, change);
    course.sets_auto(true);
    course.hears(HIS_CQ);
    course.sends(OUR_CALL);
    for number in 0..4 {
        course.hears(&his(number));
        let report = our_report(&course, HIS_CQ);
        course.sends(&report);
    }
    for number in 4..7 {
        course.hears(&his(number));
        course.sends_nothing(1);
        left_with(&course, reason);
    }
    course.ends();
}

/// His report changes from period to period, which is no progress. Else an OtherStation that never
/// hears our answer is called without end.
// Proves: TC-010-031
#[test]
fn a_station_that_repeats_without_end_is_left_by_calls() {
    let his = |number| format!("K1ABC W9XYZ -{}", 10 + number);
    repeats_without_end(his, LeaveReason::Repetitions, |keys| {
        assert_eq!(keys.leave_mode, LeaveMode::Calls);
        keys.leave_calls = Some(4);
    });
}

/// He sends the same message in every period. Else he holds the shack for the whole contest.
// Proves: TC-010-031
#[test]
fn a_station_that_repeats_without_end_is_left_by_contest() {
    // Two transmissions on each of two frequencies.
    repeats_without_end(
        |_| HIS_REPORT.into(),
        LeaveReason::TxChangesUsed,
        |keys| {
            keys.leave_mode = LeaveMode::Contest;
            keys.leave_calls = None;
            keys.tx_changes = Some(1);
            keys.move_every_psk_heard = 2;
            keys.move_every_psk_not_heard = 2;
            keys.move_every_no_psk_spots = 2;
        },
    );
}

// Loss of receive must end the QSO so it cannot resume unanswered when the sound returns.
// Proves: TC-010-031
#[test]
fn receive_that_turns_not_ready_ends_the_qso_and_nothing_is_sent_when_it_is_back() {
    let folder = TestFolder::new();
    let mut course = started_with(&folder, |_| ());
    course.hears(HIS_CQ);
    course.double_clicks(HIS_CQ);
    course.sends(OUR_CALL);
    course.hears(HIS_REPORT);
    let report = our_report(&course, HIS_CQ);
    course.begins(&report);
    course.run(1000);
    course.receive_turns_not_ready();
    course.transmission_ends();
    course.sends_nothing(2);

    course.program.audio.input_there(true);
    let within = 10 * period_ms(OperatingMode::Ft4);
    course.run_until("receive ready again", within, |p| p.receive_ready(A));
    course.hears(HIS_REPORT);
    course.ends();
}

// Auto must stay silent while the OwnStation cannot hear an answer.
// Proves: TC-010-031
#[test]
fn with_auto_on_nothing_is_sent_while_receive_is_not_ready() {
    let folder = TestFolder::new();
    // With receive ready Auto would call CQ once it has nobody to call.
    let mut course = started_with(&folder, |keys| {
        keys.cq_when_idle = true;
        keys.cq_wait_periods = 4;
    });
    course.sets_auto(true);
    course.hears(HIS_CQ);
    course.sends(OUR_CALL);
    course.hears(HIS_REPORT);
    let report = our_report(&course, HIS_CQ);
    course.begins(&report);
    course.run(1000);
    course.receive_turns_not_ready();
    course.transmission_ends();
    course.sends_nothing(4);
    assert!(course.program.auto_on(A), "Auto stays on");
    assert_eq!(
        course
            .program
            .station_value(A, StationValueName::WaitReason),
        Some(StationValue::WaitReason(Some(WaitReason::NoReceive)))
    );
    course.ends();
}

// Halt QSO must cancel the operator's pending call as well as the contact in progress.
// Proves: TC-010-031
#[test]
fn halt_qso_after_a_double_click_on_another_station_ends_both_until_the_next_double_click() {
    let folder = TestFolder::new();
    let mut course = started_with(&folder, |_| ());
    course.hears(HIS_CQ);
    course.double_clicks(HIS_CQ);
    course.sends(OUR_CALL);
    course.hears(HIS_REPORT);
    let report = our_report(&course, HIS_CQ);
    course.sends(&report);

    course.hears("CQ N5KO EM12");
    course.double_clicks("CQ N5KO EM12");
    course.begins("N5KO K1ABC FN42");
    course.run(1000);
    course.halts_qso();
    course.transmission_ends();
    for his in [HIS_REPORT, "K1ABC N5KO -10"] {
        course.hears(his);
        course.sends_nothing(1);
    }

    course.hears(HIS_REPORT);
    course.double_clicks(HIS_REPORT);
    course.begins(&report);
    course.run(1000);
    course.halts_qso();
    course.transmission_ends();
    course.ends();
}

/// Else Auto calls the OtherStation again that the operator has just halted, since it still
/// repeats; or an OtherStation that goes on with the QSO after all stays without an answer.
// Proves: TC-010-031
#[test]
fn with_auto_on_a_halted_station_that_repeats_is_not_called_but_another_caller_and_him_at_his_next_step(
) {
    const HALTED: Other = Other::new(OTHER, "EN37", 1200.0);
    /// Nearer than the one halted, so that the operating strategy puts him behind that one.
    const CALLER: Other = Other::new("W3ABC", "FM19", 1700.0);

    let folder = TestFolder::new();
    let mut course = started_with(&folder, |_| ());
    course.sets_auto(true);
    course.hears_all(&[HALTED.calls()]);
    let report = course.report_for(&HALTED.calls().text);
    let to_the_halted = format!("W9XYZ K1ABC {report}");
    course.sends(&to_the_halted);
    course.hears_all(&[HALTED.calls()]);
    course.sends(&to_the_halted);
    course.hears_all(&[HALTED.calls()]);
    course.halts_qso();
    course.sends_nothing(1);

    course.hears_all(&[HALTED.calls(), CALLER.calls()]);
    works_caller(&mut course, &CALLER, &[HALTED.calls()]);
    course.hears_all(&[CALLER.says("73")]);
    course.sends_nothing(1);

    course.hears_all(&[HALTED.says("R-10")]);
    course.logs(HALTED.callsign);
    course.sends("W9XYZ K1ABC RR73");
    assert!(course.program.auto_on(A), "Auto stays on");
    course.ends();
}

// Switching Auto off must not give an unanswered OtherStation a fresh allowance of calls.
// Proves: TC-010-031
#[test]
fn a_station_not_heard_again_after_auto_went_off_is_given_up_the_call_before_the_switch_counted() {
    let folder = TestFolder::new();
    let mut course = started_with(&folder, |_| ());
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    let leave_calls = keys.leave_calls.expect("leaveCalls");
    course.sets_auto(true);
    course.hears(HIS_CQ);
    course.sends(OUR_CALL);
    course.hears(HIS_REPORT);
    let report = our_report(&course, HIS_CQ);
    course.sends(&report);
    let one_counted = StationValue::LeaveCount(Some(LeaveCount {
        remaining: leave_calls - 1,
    }));
    let within = 2 * period_ms(OperatingMode::Ft4);
    course.run_until("the call counted as unanswered", within, |p| {
        p.station_value(A, StationValueName::LeaveCount).as_ref() == Some(&one_counted)
    });
    course.sets_auto(false);
    for _ in 1..leave_calls {
        course.sends(&report);
    }
    course.sends_nothing(1);
    left_with(&course, LeaveReason::Repetitions);
    course.ends();
}
