//! TC-010-049 'A whole second QSO in a row gives no second record, and a late repeat none': its
//! courses, on the assembled program with TestFakes at the OutsideThings and the test's clock. That
//! the shack log has a record for each QSO told by `logs` and no other, `common::course` checks at
//! each step.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, LeaveMode, OperatingMode};
use wsjt_rust_transmit::transmit;

use crate::common::adif::field;
use crate::common::course::{contest_with_serial, rst_for, Course, Other};
use crate::common::external_log;
use crate::common::program::{put_settings, taken, RadioSetup, Start, PERIOD_MS, STEP_MS};
use crate::common::TestFolder;

const HE: Other = Other::new("W9XYZ", "EN37", 1200.0);
const ANOTHER: Other = Other::new("N5KO", "EM12", 1700.0);

const TX1: &str = "W9XYZ K1ABC FN42";
const RR73: &str = "W9XYZ K1ABC RR73";
const TX5: &str = "W9XYZ K1ABC 73";

fn started(folder: &TestFolder) -> Course {
    started_at(&Start::in_folder(folder, RadioSetup::Cat))
}

fn started_at(start: &Start) -> Course {
    let course = Course::start(start, OperatingMode::Ft8);
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");
    course
}

/// The operator closes the program and starts it again a minute later, with the log it has.
#[track_caller]
fn started_anew(mut course: Course, start: &Start) -> Course {
    course.closes();
    let again = course.program.started_again(start);
    let course = Course::of(again, OperatingMode::Ft8);
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");
    course
}

#[track_caller]
fn hears(course: &Course, end: &str) {
    course.hears_all(&[HE.says(end)]);
}

fn to(other: &Other, end: &str) -> String {
    format!("{} K1ABC {end}", other.callsign)
}

/// The station calls CQ, the operator double-clicks it, and Tx1 goes out.
#[track_caller]
fn called_on_the_cq(course: &mut Course, other: &Other) {
    let cq = other.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    course.sends(&to(other, "FN42"));
}

/// The QSO goes on after Tx1 with both signal reports. The one the shack sent.
#[track_caller]
fn both_reports(course: &mut Course, other: &Other, his_report: &str) -> String {
    let report = course.report_for(&other.cq("").text);
    course.hears_all(&[other.says(his_report)]);
    course.sends(&to(other, &format!("R{report}")));
    report
}

/// The rest of a QSO after Tx1, logged as his RR73 is heard. The signal report the shack sent.
#[track_caller]
fn completed_and_logged(course: &mut Course, other: &Other) -> String {
    let report = both_reports(course, other, "-10");
    course.logs(other.callsign);
    course.hears_all(&[other.says("RR73")]);
    course.sends(&to(other, "73"));
    course.sends_nothing(1);
    report
}

/// A whole QSO at a double-click on the station's CQ, logged.
#[track_caller]
fn worked_and_logged(course: &mut Course, other: &Other) -> String {
    called_on_the_cq(course, other);
    completed_and_logged(course, other)
}

/// The rest of a QSO in a row with him after Tx1: he gets his 73, the log gets no record, and the
/// page is told once that he is in the log already.
#[track_caller]
fn completed_without_a_record(course: &mut Course) {
    both_reports(course, &HE, "-15");
    his_message_completes_it_without_a_record(course, "RR73", TX5);
}

/// This message of his brings the last one of a QSO in a row with him: it goes out once, the log
/// gets no record, and the page is told once that he is in the log already.
#[track_caller]
fn his_message_completes_it_without_a_record(course: &mut Course, his_end: &str, last: &str) {
    let mut told = course.program.in_log_already(A);
    hears(course, his_end);
    course.sends(last);
    course.sends_nothing(1);
    told.push(HE.callsign.into());
    assert_eq!(
        course.program.in_log_already(A),
        told,
        "the page is told why the QSO gives no record"
    );
}

/// His late message of the logged QSO gets this answer once, and neither the log nor the page says
/// anything of a second QSO.
#[track_caller]
fn a_late_repeat_gets(course: &mut Course, his_end: &str, answer: &str) {
    let told = course.program.in_log_already(A);
    hears(course, his_end);
    course.sends(answer);
    course.sends_nothing(1);
    assert_eq!(
        course.program.in_log_already(A),
        told,
        "his late {his_end} is of the logged QSO and makes no second one"
    );
}

#[track_caller]
fn records_are(course: &Course, count: usize, why: &str) {
    let records = course.records();
    assert_eq!(records.len(), count, "{why}: {records:?}");
}

#[track_caller]
fn never_in_the_log_already(course: &Course, why: &str) {
    let told = course.program.in_log_already(A);
    assert!(told.is_empty(), "{why}: {told:?}");
}

/// A station that did not copy the shack's 73 sends its RR73 again, also after its next CQ was
/// clicked. It gets its 73, but a record of that would be a false QSO, and one of a second whole QSO
/// a double one; both go to LoTW. After a QSO with another station he is worked again like everybody,
/// and that QSO must not be lost.
// Proves: TC-010-049
#[test]
fn his_late_rr73_and_a_second_qso_in_a_row_give_no_record_and_after_another_station_he_is_logged_again(
) {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    let report = worked_and_logged(&mut course, &HE);
    records_are(&course, 1, "the first QSO is logged");

    // The double-click comes when the start window of the shack's next period has closed, so that
    // his RR73 is there before Tx1 goes out.
    let cq = HE.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    let heard = course.program.heard(A, &cq.text).expect("the CQ");
    let window_ms = PERIOD_MS * transmit::LATEST_START_PCT / 100;
    let closed = heard.period_start_ms + PERIOD_MS + window_ms + STEP_MS;
    course.run(closed - course.program.clock.now());
    course.double_clicks(&cq.text);
    a_late_repeat_gets(&mut course, "RR73", TX5);
    records_are(&course, 1, "his late RR73 before Tx1 is no further QSO");

    called_on_the_cq(&mut course, &HE);
    a_late_repeat_gets(&mut course, "RR73", TX5);
    records_are(&course, 1, "his late RR73 after Tx1 is no further QSO");

    called_on_the_cq(&mut course, &HE);
    completed_without_a_record(&mut course);
    records_are(&course, 1, "a second whole QSO in a row gives no record");
    let records = course.records();
    for (name, value) in [("rst_sent", report.as_str()), ("rst_rcvd", "-10")] {
        assert_eq!(field(&records[0], name), Some(value), "{name}: {records:?}");
    }

    let told = course.program.in_log_already(A);
    worked_and_logged(&mut course, &ANOTHER);
    worked_and_logged(&mut course, &HE);
    records_are(&course, 3, "after another station he is logged again");
    let records = course.records();
    assert_eq!(
        field(&records[0], "qso_date"),
        field(&records[2], "qso_date"),
        "inconclusive: not on the same day"
    );
    assert_eq!(
        course.program.in_log_already(A),
        told,
        "no QSO that is logged is called in the log already"
    );
    course.ends();
}

/// A station that did not copy the shack's RR73 sends its R and signal report again, also after its
/// next CQ was clicked, and also when somebody else was logged in between, so that the rule against
/// two in a row does not catch it. It gets its RR73, but a record of that would be a false QSO in
/// which the shack sent no signal report, and that goes to LoTW.
// Proves: TC-010-049
#[test]
fn his_late_r_and_report_after_his_cq_gets_rr73_and_gives_no_record_also_after_another_was_logged()
{
    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.hears_all(&[HE.calls()]);
    course.double_clicks(&HE.calls().text);
    let report = course.report_for(&HE.calls().text);
    course.sends(&to(&HE, &report));
    hears(&course, "R-10");
    course.logs(HE.callsign);
    course.sends(RR73);
    course.sends_nothing(1);
    records_are(&course, 1, "the first QSO is logged");

    called_on_the_cq(&mut course, &HE);
    a_late_repeat_gets(&mut course, "R-10", RR73);
    hears(&course, "73");
    course.sends_nothing(1);
    records_are(&course, 1, "his late report is no further QSO");

    worked_and_logged(&mut course, &ANOTHER);
    called_on_the_cq(&mut course, &HE);
    a_late_repeat_gets(&mut course, "R-10", RR73);
    records_are(&course, 2, "nor is it after another station was logged");
    never_in_the_log_already(&course, "no second QSO was made");
    course.ends();
}

/// A station that did not copy the shack's 73 goes back to its signal report. It gets its answer,
/// but Auto must not answer it without end nor log him twice. When he then says RR73, the operator is
/// told why the log does not grow.
// Proves: TC-010-049
#[test]
fn with_auto_on_his_repeated_signal_report_is_answered_up_to_the_limit_and_gives_no_second_record()
{
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    put_settings(&start.data_directory, external_log::settings_with_one());
    let mut course = started_at(&start);
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    course.sets_auto(true);
    course.hears_all(&[HE.cq("")]);
    course.sends(TX1);
    completed_and_logged(&mut course, &HE);
    external_log::has_once(&course.program, HE.callsign);

    hears(&course, "-10");
    let answer = to(
        &HE,
        &format!("R{}", course.report_for(&HE.says("-10").text)),
    );
    for _ in 0..keys.leave_calls.expect("leaveCalls") {
        course.sends(&answer);
        hears(&course, "-10");
    }
    course.sends_nothing(1);
    hears(&course, "-10");
    course.sends_nothing(1);
    never_in_the_log_already(&course, "no second QSO was made");

    course.double_clicks(&HE.says("-10").text);
    course.sends(&answer);
    his_message_completes_it_without_a_record(&mut course, "RR73", TX5);
    records_are(&course, 1, "the second QSO in a row gives no record");
    external_log::has_once(&course.program, HE.callsign);

    course.hears_all(&[ANOTHER.cq("")]);
    course.sends(&to(&ANOTHER, "FN42"));
    completed_and_logged(&mut course, &ANOTHER);
    course.ends();
}

/// The operator clicks the station that still calls him, and makes a whole QSO with it. The log has
/// it already, also when the shack was started anew in between and only the log still knows him.
// Proves: TC-010-049
#[test]
fn a_qso_at_a_double_click_on_his_report_or_call_gives_no_second_record_also_after_a_new_start() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = started_at(&start);
    worked_and_logged(&mut course, &HE);
    hears(&course, "-10");
    course.double_clicks(&HE.says("-10").text);
    let report = course.report_for(&HE.says("-10").text);
    course.sends(&to(&HE, &format!("R{report}")));
    his_message_completes_it_without_a_record(&mut course, "RR73", TX5);

    let mut course = started_anew(course, &start);
    course.hears_all(&[HE.calls()]);
    course.double_clicks(&HE.calls().text);
    let report = course.report_for(&HE.calls().text);
    course.sends(&to(&HE, &report));
    his_message_completes_it_without_a_record(&mut course, "R-10", RR73);
    records_are(&course, 1, "his QSOs after the logged one are in a row");
    course.ends();
}

/// Auto must not spend its time on a QSO that gives no record, however much the station is wanted;
/// the operator can still make it, and is told why the log does not grow. Once another station is
/// logged, Auto calls the wanted one again: before, only the rule has held it back.
// Proves: TC-010-049
#[test]
fn auto_passes_over_the_wanted_station_logged_last_and_a_double_click_works_him_without_a_record() {
    /// The shortest retry pause the settings take, and more own periods than it lasts.
    const RETRY_MINUTES: i64 = 1;
    const PAUSE_OVER: i64 = 4;
    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.program.strategy_changed(A, |strategy| {
        strategy.ranking_keys.skip_worked = Some(false);
        strategy.auto_keys.retry_minutes = RETRY_MINUTES;
    });
    course.sets_auto(true);
    course.hears_all(&[HE.cq("")]);
    course.sends(TX1);
    completed_and_logged(&mut course, &HE);

    // Wanted from now on: a QSO since the entry would fulfil it.
    course.program.wants(HE.callsign);
    course.sends_nothing(PAUSE_OVER);
    for _ in 0..2 {
        course.hears_all(&[HE.cq("")]);
        course.sends_nothing(1);
    }

    called_on_the_cq(&mut course, &HE);
    completed_without_a_record(&mut course);
    records_are(&course, 1, "the second QSO in a row gives no record");

    course.hears_all(&[ANOTHER.cq("")]);
    course.sends(&to(&ANOTHER, "FN42"));
    completed_and_logged(&mut course, &ANOTHER);
    course.sends_nothing(PAUSE_OVER);
    course.hears_all(&[HE.cq("")]);
    course.sends(TX1);
    completed_and_logged(&mut course, &HE);
    course.ends();
}

/// The same station on another band, or in the other mode, is a QSO of its own that counts for
/// awards: none may be missing in the log because he is also the station logged last.
// Proves: TC-010-049
#[test]
fn directly_after_a_qso_with_him_he_is_logged_on_another_band_and_then_in_the_other_mode() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = started_at(&start);
    worked_and_logged(&mut course, &HE);

    // A band and a mode are selected before anything is sent, so each at a new start.
    for (mode, what) in [
        (OperatingMode::Ft8, "on another band in the same mode"),
        (OperatingMode::Ft4, "in the other mode on the same band"),
    ] {
        course = started_anew(course, &start);
        course.selects(mode, "40m");
        worked_and_logged(&mut course, &HE);
        never_in_the_log_already(&course, what);
    }
    let records = course.records();
    let places: Vec<_> = records
        .iter()
        .map(|r| (field(r, "band"), field(r, "submode").or(field(r, "mode"))))
        .collect();
    let expected = [("20m", "FT8"), ("40m", "FT8"), ("40m", "FT4")];
    assert_eq!(
        places,
        expected.map(|(band, mode)| (Some(band), Some(mode))),
        "one record for each band and mode: {records:?}"
    );
    course.ends();
}

/// A contest counts only the QSOs made in it, each with both QSO exchanges. A station worked just
/// before it must count too, and after that he is the station logged last as outside a contest.
// Proves: TC-010-049
#[test]
fn in_a_contest_the_station_logged_last_before_it_is_logged_once_more_and_then_not_again() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    worked_and_logged(&mut course, &HE);
    let program = &course.program;
    let answer = program.set_special_activity(A, Activity::None, Some("DX"));
    assert!(taken(&answer), "the QSO exchange: {answer:?}");
    program.contest_selected(A, contest_with_serial());

    let cq = HE.cq("RU ");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    let rst = rst_for(&course, &cq.text);
    course.sends(&format!("W9XYZ K1ABC {rst} 0001"));
    hears(&course, "R 579 0012");
    course.logs(HE.callsign);
    course.sends(RR73);
    records_are(&course, 2, "his QSO in the contest is logged at RR73");
    let records = course.records();
    for (name, value) in [
        ("rst_sent", rst.as_str()),
        ("stx", "0001"),
        ("rst_rcvd", "579"),
        ("srx", "0012"),
    ] {
        assert_eq!(field(&records[1], name), Some(value), "{name}: {records:?}");
    }
    hears(&course, "73");
    course.sends_nothing(1);
    never_in_the_log_already(&course, "the QSO in the contest is logged");

    let again = HE.says("579 0013");
    course.hears_all(std::slice::from_ref(&again));
    course.double_clicks(&again.text);
    let rst = rst_for(&course, &again.text);
    course.sends(&format!("W9XYZ K1ABC R {rst} 0002"));
    his_message_completes_it_without_a_record(&mut course, "RR73", TX5);
    records_are(&course, 2, "a second QSO in a row in the contest");
    course.ends();
}
