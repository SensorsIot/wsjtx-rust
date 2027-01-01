//! TC-010-063 'With Auto off and "Always" each WaitingCaller is answered and nobody else, and after an
//! emergency halt nobody until the operator acts': its course, on the assembled program with TestFakes
//! at the OutsideThings and the test's clock. What holds in every course, `common::course` checks at
//! each step: nothing is sent, also no CQ, but the messages the test names.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{AnswerCallers, OperatingMode, SettingChange};

use crate::common::course::{Course, Other};
use crate::common::program::{period_ms, taken};
use crate::common::signal::Signal;
use crate::common::TestFolder;
use crate::tc_039_062_courses::{is_heard_weaker, started, with, works_caller};

/// He has just called the shack, which answers in the next period, and the QSO runs to its end.
#[track_caller]
fn answered_at_once(course: &mut Course, other: &Other, also: &[Signal]) {
    let call = course.program.heard(A, &other.calls().text).expect("heard");
    works_caller(course, other, also);
    let sent = course.program.sent_items(A);
    let report = &sent[sent.len() - 2];
    assert_eq!(
        report.period_start_ms,
        call.period_start_ms + period_ms(OperatingMode::Ft4),
        "{} is answered in the period after his call: {report:?}",
        other.callsign
    );
}

/// He calls over several periods, and the transmitter stays off.
#[track_caller]
fn calls_in_vain(course: &Course, other: &Other, also: &[Signal]) {
    for _ in 0..4 {
        course.hears_all(&with(other.calls(), also));
        course.sends_nothing(1);
    }
}

/// The operator wants who calls him answered while he is not at the screen, and nobody else called.
/// Else a caller is lost, a QSO in progress is broken off for the next one, the transmitter calls
/// somebody the operator did not choose, or it is keyed after an emergency, with somebody at the
/// antenna perhaps.
// Proves: TC-010-063
#[test]
fn with_always_who_calls_is_answered_without_a_cq_and_after_an_emergency_halt_only_once_the_operator_acts(
) {
    /// On the band all the time, and never calls the shack.
    const CALLS_CQ: Other = Other::new("JA1ABC", "PM95", 1700.0);
    const ALONE: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const NEAR: Other = Other::new("N5KO", "EM12", 900.0);
    /// Farther, so that the operating strategy puts him on top, and weaker.
    const FAR: Other = Other {
        snr_db: -11.0,
        ..Other::new("VK3ABC", "QF22", 600.0)
    };
    const MEANWHILE: Other = Other::new("K6ABC", "CM87", 1400.0);
    const CUT_OFF: Other = Other::new("W3ABC", "FM19", 2000.0);
    const DOUBLE_CLICKED: Other = Other::new("DL1XYZ", "JN58", 1100.0);
    const NEXT: Other = Other::new("G4ABC", "IO91", 800.0);
    const CALLS_BEFORE_THE_CQ: Other = Other::new("VE3ABC", "FN03", 2200.0);
    const LAST: Other = Other::new("K7XYZ", "CN87", 1300.0);

    let cq = [CALLS_CQ.cq("")];
    let folder = TestFolder::new();
    let mut course = started(&folder);
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");
    let always = SettingChange::AnswerCallers(AnswerCallers::Always);
    let answer = course.program.save(vec![always]);
    assert!(taken(&answer), "Answer callers: {answer:?}");

    // Who only calls CQ is not called; who calls the shack is answered, and no CQ has run.
    for _ in 0..2 {
        course.hears_all(&cq);
        course.sends_nothing(1);
    }
    course.hears_all(&with(ALONE.calls(), &cq));
    answered_at_once(&mut course, &ALONE, &cq);
    course.hears_all(&with(ALONE.says("73"), &cq));
    course.sends_nothing(1);

    // Two call in one period, and neither calls again.
    course.hears_all(&with(NEAR.calls(), &with(FAR.calls(), &cq)));
    is_heard_weaker(&course, &FAR, &NEAR);
    answered_at_once(&mut course, &FAR, &cq);
    course.hears_all(&with(FAR.says("73"), &cq));

    // In the QSO with the second one, whose message is missed once, somebody else calls.
    let report = course.report_for(&NEAR.calls().text);
    let report = format!("{} K1ABC {report}", NEAR.callsign);
    course.sends(&report);
    course.hears_all(&with(MEANWHILE.calls(), &cq));
    course.sends(&report);
    course.hears_all(&with(NEAR.says("R-10"), &with(MEANWHILE.calls(), &cq)));
    course.logs(NEAR.callsign);
    course.sends(&format!("{} K1ABC RR73", NEAR.callsign));
    course.hears_all(&with(NEAR.says("73"), &cq));
    works_caller(&mut course, &MEANWHILE, &cq);
    course.hears_all(&with(MEANWHILE.says("73"), &cq));
    course.sends_nothing(1);

    // An emergency halt while the shack answers somebody: nothing more, until a double-click.
    course.hears_all(&with(CUT_OFF.calls(), &cq));
    let report = course.report_for(&CUT_OFF.calls().text);
    course.begins(&format!("{} K1ABC {report}", CUT_OFF.callsign));
    course.run(1000);
    course.emergency_halt();
    course.transmission_ends();
    calls_in_vain(&course, &DOUBLE_CLICKED, &cq);
    course.double_clicks(&DOUBLE_CLICKED.calls().text);
    works_caller(&mut course, &DOUBLE_CLICKED, &cq);
    course.hears_all(&with(DOUBLE_CLICKED.says("73"), &cq));
    course.sends_nothing(1);
    course.hears_all(&with(NEXT.calls(), &cq));
    answered_at_once(&mut course, &NEXT, &cq);
    course.hears_all(&with(NEXT.says("73"), &cq));
    course.sends_nothing(1);

    // An emergency halt while nothing runs: nothing, until a CQ.
    course.emergency_halt();
    calls_in_vain(&course, &CALLS_BEFORE_THE_CQ, &cq);
    course.starts_cq();
    works_caller(&mut course, &CALLS_BEFORE_THE_CQ, &cq);
    course.hears_all(&with(CALLS_BEFORE_THE_CQ.says("73"), &cq));
    course.sends_nothing(1);
    course.hears_all(&with(LAST.calls(), &cq));
    answered_at_once(&mut course, &LAST, &cq);
    course.hears_all(&with(LAST.says("73"), &cq));
    course.keyed_for_the_messages_only();
    course.ends();
}
