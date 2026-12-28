//! TC-010-030 'After an end only the operator's double-click starts, and with Auto on a repeat is
//! answered': its courses, on the assembled program with TestFakes at the OutsideThings and the
//! test's clock. What holds in every course, `common::course` checks at each step.

use wsjt_rust_auto::{LeaveReason, Leaving};
use wsjt_rust_qso::StartRefusal;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{LeaveMode, OperatingMode};
use wsjt_rust_ui::{ActAnswer, AnswerItem, StationValue, StationValueName};

use crate::common::adif::field;
use crate::common::course::{Course, OTHER_HZ, OTHER_SNR_DB};
use crate::common::program::{period_ms, RadioSetup, Start, OTHER};
use crate::common::signal::signal;
use crate::common::TestFolder;

fn started(folder: &TestFolder) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    Course::start(&start, OperatingMode::Ft4)
}

/// leaveCalls of the operating strategy selected, whose LeaveMode is calls.
#[track_caller]
fn leave_calls(course: &Course) -> usize {
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    keys.leave_calls.expect("leaveCalls") as usize
}

// Proves: TC-010-030
#[test]
fn a_station_that_does_not_answer_is_given_up_and_worked_only_at_the_double_click() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.hears("CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    for _ in 0..leave_calls(&course) {
        course.sends("W9XYZ K1ABC FN42");
    }
    course.sends_nothing(1);
    let given_up = Leaving {
        other_callsign: OTHER.into(),
        leave_reason: LeaveReason::Repetitions,
    };
    assert_eq!(
        course.program.station_value(A, StationValueName::Left),
        Some(StationValue::Left(Some(given_up)))
    );
    for _ in 0..3 {
        course.hears("K1ABC W9XYZ -10");
        course.sends_nothing(1);
    }
    course.hears("K1ABC W9XYZ -10");
    course.double_clicks("K1ABC W9XYZ -10");
    let report = course.report_for("K1ABC W9XYZ -10");
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    course.hears("K1ABC W9XYZ RR73");
    course.logs(OTHER);
    course.sends("W9XYZ K1ABC 73");
    course.ends();
}

// Proves: TC-010-030
#[test]
fn repeats_after_the_logged_qso_are_answered_at_the_double_click_or_by_auto_and_only_so_often() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    let answers = leave_calls(&course);
    course.hears("K1ABC W9XYZ EN37");
    course.double_clicks("K1ABC W9XYZ EN37");
    let report = course.report_for("K1ABC W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC {report}"));
    course.hears("K1ABC W9XYZ R-10");
    course.logs(OTHER);
    course.sends("W9XYZ K1ABC RR73");

    // Auto off: nothing before the double-click, and RR73 once at it.
    course.hears("K1ABC W9XYZ R-10");
    course.sends_nothing(1);
    course.hears("K1ABC W9XYZ R-10");
    course.double_clicks("K1ABC W9XYZ R-10");
    course.sends("W9XYZ K1ABC RR73");
    course.sends_nothing(1);

    // Auto on: once for each repeat; the one lost sets nothing back.
    course.sets_auto(true);
    course.sends_nothing(1);
    for answer in 1..answers {
        course.hears("K1ABC W9XYZ R-10");
        course.sends("W9XYZ K1ABC RR73");
        if answer == 1 {
            course.sends_nothing(1);
        }
    }
    for _ in 0..2 {
        course.hears("K1ABC W9XYZ R-10");
        course.sends_nothing(1);
    }

    course.sets_auto(false);
    course.hears("K1ABC W9XYZ 73");
    let answer = course.double_click_answer("K1ABC W9XYZ 73");
    let refused = match &answer {
        ActAnswer::Item(item) => match &**item {
            AnswerItem::StartRefused(refused) => Some(refused.reason),
            _ => None,
        },
        _ => None,
    };
    assert_eq!(refused, Some(StartRefusal::AlreadyLogged), "{answer:?}");
    course.ends();
}

/// The time of day in UTC as ADIF writes it.
fn time_of_day(ms: i64) -> String {
    let s = ms.div_euclid(1000) % 86_400;
    format!("{:02}{:02}{:02}", s / 3600, s / 60 % 60, s % 60)
}

// Proves: TC-010-030
#[test]
fn a_double_click_during_a_qso_calls_the_other_at_once_and_a_later_one_goes_on_with_the_first() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.hears("CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");
    course.hears("K1ABC W9XYZ -10");
    let report = course.report_for("K1ABC W9XYZ -10");
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    let first_report = course.program.sent_items(A)[1].period_start_ms;

    course.hears("CQ N5KO EM12");
    course.double_clicks("CQ N5KO EM12");
    course.sends("N5KO K1ABC FN42");
    assert_eq!(course.program.other_callsign(A).as_deref(), Some("N5KO"));

    // Louder than before: the report logged is the one he was sent.
    let louder = signal("K1ABC W9XYZ RR73", OTHER_HZ).snr(OTHER_SNR_DB + 8.0);
    course.hears_all(&[louder]);
    assert_ne!(course.report_for("K1ABC W9XYZ RR73"), report);
    course.double_clicks("K1ABC W9XYZ RR73");
    course.logs(OTHER);
    course.sends("W9XYZ K1ABC 73");
    let records = course.records();
    let began = time_of_day(first_report - period_ms(OperatingMode::Ft4));
    for (name, value) in [
        ("rst_sent", report.as_str()),
        ("rst_rcvd", "-10"),
        ("time_on", &began),
    ] {
        assert_eq!(field(&records[0], name), Some(value), "{name}: {records:?}");
    }

    course.hears("K1ABC W9XYZ RR73");
    course.sends_nothing(1);
    course.hears("K1ABC W9XYZ RR73");
    course.double_clicks("K1ABC W9XYZ RR73");
    course.sends("W9XYZ K1ABC 73");
    course.ends();
}
