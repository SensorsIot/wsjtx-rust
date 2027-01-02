//! TC-010-062 'A RunningQSO is protected, and before it the OtherStation gives way to a
//! WaitingCaller': one course, on the assembled program with TestFakes at the OutsideThings and the
//! test's clock, played with Auto on and after a CQ by hand, each in FT8 and FT4. What holds in every
//! course, `common::course` checks at each step: each message is sent in the next own period and
//! once, and a record comes only after the test has told it by `logs`.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{LeaveMode, OperatingMode};

use crate::common::course::{Course, Other};
use crate::common::program::{RadioSetup, Start};
use crate::common::TestFolder;
use crate::tc_039_062_courses::{leaves_who_works_another, works_caller};

/// The transmissions of one message without an answer, after which an OtherStation is given up.
const LIMIT: usize = 4;

/// Who calls the callers.
#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    Auto,
    /// The QSO itself, after a CQ of the operator.
    CqByHand,
}

fn to(other: &Other, end: &str) -> String {
    format!("{} K1ABC {end}", other.callsign)
}

/// The shack calls this OtherStation on his CQ: Auto by itself, and by hand the operator
/// double-clicks him while he calls CQ.
#[track_caller]
fn calls(course: &mut Course, by: By, other: &Other) {
    let cq = other.cq("");
    if by == By::CqByHand {
        course.starts_cq();
        course.sends("CQ K1ABC FN42");
    }
    course.hears_all(std::slice::from_ref(&cq));
    if by == By::CqByHand {
        course.double_clicks(&cq.text);
    }
    course.sends(&to(other, "FN42"));
}

/// He answers the call with his report; gives the shack's R and report, which has gone out.
#[track_caller]
fn answers(course: &mut Course, other: &Other) -> String {
    let report = course.report_for(&other.cq("").text);
    course.hears_all(&[other.says("-10")]);
    let ours = to(other, &format!("R{report}"));
    course.sends(&ours);
    ours
}

fn a_running_qso_is_protected(mode: OperatingMode, by: By) {
    const NEVER_ANSWERS: Other = Other::new("JA1ABC", "PM95", 500.0);
    const MISSED_ONCE: Other = Other::new("W9XYZ", "EN37", 700.0);
    const SECOND: Other = Other::new("N5KO", "EM12", 900.0);
    const ANSWERS: Other = Other::new("K6ABC", "CM87", 1100.0);
    const THIRD: Other = Other::new("W3ABC", "FM19", 1300.0);
    const BEGINS_WITH_ANOTHER: Other = Other::new("G4ABC", "IO91", 1500.0);
    const WORKS_TWO_AT_A_TIME: Other = Other::new("DL1XYZ", "JN58", 1700.0);
    const FIFTH: Other = Other::new("VE3ABC", "FN03", 1900.0);
    const FALLS_SILENT: Other = Other::new("VK3ABC", "QF22", 2100.0);
    const LAST: Other = Other::new("K7XYZ", "CN87", 2300.0);

    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, mode);
    course.program.strategy_changed(A, |strategy| {
        let keys = &mut strategy.auto_keys;
        assert_eq!(keys.leave_mode, LeaveMode::Calls);
        assert!(!keys.cq_when_idle, "inconclusive: Auto calls CQ");
        keys.leave_calls = Some(LIMIT as i64);
    });
    leaves_who_works_another(&course);
    match by {
        By::Auto => course.sets_auto(true),
        By::CqByHand => assert!(!course.program.auto_on(A), "inconclusive: Auto is off"),
    }

    // Who never answered gives way at once to somebody who calls.
    calls(&mut course, by, &NEVER_ANSWERS);
    course.hears_all(&[MISSED_ONCE.calls()]);
    let report = to(&MISSED_ONCE, &course.report_for(&MISSED_ONCE.calls().text));
    course.sends(&report);

    // A caller who has got his report is not heard for one period, while the next one calls.
    course.hears_all(&[SECOND.calls()]);
    course.sends(&report);
    course.hears_all(&[MISSED_ONCE.says("R-10")]);
    course.logs(MISSED_ONCE.callsign);
    course.sends(&to(&MISSED_ONCE, "RR73"));
    course.hears_all(&[MISSED_ONCE.says("73")]);
    works_caller(&mut course, &SECOND, &[]);
    course.hears_all(&[SECOND.says("73")]);

    // An OtherStation has answered our call, and its RR73 is missed once, while another one calls.
    // When it comes, our 73 goes out before the other one is called.
    calls(&mut course, by, &ANSWERS);
    let r_and_report = answers(&mut course, &ANSWERS);
    course.hears_all(&[THIRD.calls()]);
    course.sends(&r_and_report);
    course.logs(ANSWERS.callsign);
    course.hears_all(&[ANSWERS.says("RR73"), THIRD.calls()]);
    course.sends(&to(&ANSWERS, "73"));
    course.hears_all(&[THIRD.calls()]);
    works_caller(&mut course, &THIRD, &[BEGINS_WITH_ANOTHER.calls()]);

    // The operator chooses the next one at once, who begins with somebody else before our first
    // message to him.
    course.double_clicks(&BEGINS_WITH_ANOTHER.calls().text);
    let works_w6abc = |him: &Other| him.sends(&format!("W6ABC {} -10", him.callsign));
    let signals = [
        works_w6abc(&BEGINS_WITH_ANOTHER),
        WORKS_TWO_AT_A_TIME.calls(),
    ];
    course.hears_all_and_before_the_list(&signals, |course| {
        assert_eq!(
            course.program.other_callsign(A).as_deref(),
            Some(BEGINS_WITH_ANOTHER.callsign),
            "inconclusive: he is not the one to be called"
        );
    });

    // The one in his place does the same after our first message to him.
    let his_call = WORKS_TWO_AT_A_TIME.calls();
    let report = to(&WORKS_TWO_AT_A_TIME, &course.report_for(&his_call.text));
    course.sends(&report);
    course.hears_all(&[works_w6abc(&WORKS_TWO_AT_A_TIME), FIFTH.calls()]);
    course.sends(&report);
    course.hears_all(&[WORKS_TWO_AT_A_TIME.says("R-10")]);
    course.logs(WORKS_TWO_AT_A_TIME.callsign);
    course.sends(&to(&WORKS_TWO_AT_A_TIME, "RR73"));
    course.hears_all(&[WORKS_TWO_AT_A_TIME.says("73")]);
    works_caller(&mut course, &FIFTH, &[]);
    course.hears_all(&[FIFTH.says("73")]);

    // An OtherStation has answered and is gone for good, while another one calls.
    calls(&mut course, by, &FALLS_SILENT);
    let r_and_report = answers(&mut course, &FALLS_SILENT);
    for _ in 1..LIMIT {
        course.hears_all(&[LAST.calls()]);
        course.sends(&r_and_report);
    }
    course.hears_all(&[LAST.calls()]);
    works_caller(&mut course, &LAST, &[]);
    course.hears_all(&[LAST.says("73")]);
    course.keyed_for_the_messages_only();
    course.ends();
}

/// Else one message that is not decoded costs a QSO as good as made, a caller waits for an
/// OtherStation that never answered or is gone, or the shack calls one that is busy with somebody
/// else.
// Proves: TC-010-062
#[test]
fn in_ft8_with_auto_who_has_exchanged_messages_with_us_is_kept_up_to_the_limit_then_the_caller_is_called(
) {
    a_running_qso_is_protected(OperatingMode::Ft8, By::Auto);
}

/// The same in FT4.
// Proves: TC-010-062
#[test]
fn in_ft4_with_auto_who_has_exchanged_messages_with_us_is_kept_up_to_the_limit_then_the_caller_is_called(
) {
    a_running_qso_is_protected(OperatingMode::Ft4, By::Auto);
}

/// The same without Auto, where the QSO itself calls the callers after the operator's CQ.
// Proves: TC-010-062
#[test]
fn in_ft8_after_a_cq_by_hand_who_has_exchanged_messages_with_us_is_kept_up_to_the_limit_then_the_caller_is_called(
) {
    a_running_qso_is_protected(OperatingMode::Ft8, By::CqByHand);
}

/// The same without Auto in FT4.
// Proves: TC-010-062
#[test]
fn in_ft4_after_a_cq_by_hand_who_has_exchanged_messages_with_us_is_kept_up_to_the_limit_then_the_caller_is_called(
) {
    a_running_qso_is_protected(OperatingMode::Ft4, By::CqByHand);
}
