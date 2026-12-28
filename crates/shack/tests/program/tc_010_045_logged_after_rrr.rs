//! TC-010-045 'A QSO whose RRR went out is logged at its end without a 73': its courses, on the
//! assembled program with TestFakes at the OutsideThings and the test's clock. What holds in every
//! course, `common::course` checks at each step: a record comes only after the test has told it by
//! `logs`, which so stands directly before what ends the QSO.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, LeaveMode, OperatingMode, UDPMessage, UDPTarget};
use wsjt_rust_ui::{StationValue, StationValueName};

use crate::common::adif::field;
use crate::common::course::{contest_with_serial, rst_for, Course, Other};
use crate::common::external_log::{self, Given};
use crate::common::program::{first_settings, put_settings, taken, RadioSetup, Start, STEP_MS};
use crate::common::TestFolder;

/// The port of the external log.
const EXTERNAL_LOG: u16 = 2237;

const FIRST: Other = Other::new("W9XYZ", "EN37", 1200.0);
const SECOND: Other = Other::new("N5KO", "EM12", 1700.0);

fn started(folder: &TestFolder) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    Course::start(&start, OperatingMode::Ft8)
}

/// leaveCalls of the operating strategy selected, whose LeaveMode is calls.
#[track_caller]
fn leave_calls(course: &Course) -> usize {
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    keys.leave_calls.expect("leaveCalls") as usize
}

fn rrr(other: &Other) -> String {
    format!("{} K1ABC RRR", other.callsign)
}

#[track_caller]
fn hears(course: &Course, other: &Other, end: &str) {
    course.hears_all(&[other.says(end)]);
}

/// The station, heard with its call to the shack, gets its signal report and answers with R and
/// signal report: RRR comes next.
#[track_caller]
fn up_to_the_rrr(course: &mut Course, other: &Other) {
    let report = course.report_for(&other.calls().text);
    course.sends(&format!("{} K1ABC {report}", other.callsign));
    hears(course, other, "R-10");
}

/// The station calls the shack, and the operator works it up to the RRR.
#[track_caller]
fn works_up_to_the_rrr(course: &mut Course, other: &Other) {
    course.hears_all(&[other.calls()]);
    course.double_clicks(&other.calls().text);
    up_to_the_rrr(course, other);
}

/// He repeats his R and signal report, and at the double-click on it the QSO with him goes on: he
/// is the other station of a QSO, which an answer after a logged one has not.
#[track_caller]
fn goes_on_at_the_double_click(course: &mut Course, other: &Other) {
    hears(course, other, "R-10");
    course.double_clicks(&other.says("R-10").text);
    let what = format!("the QSO with {} going on", other.callsign);
    course.run_until(&what, 5 * STEP_MS, |p| {
        p.other_callsign(A).as_deref() == Some(other.callsign)
    });
}

/// What has just ended the QSO has logged it at that moment: the log now has this many records.
#[track_caller]
fn logged_at_once(course: &Course, records: usize) {
    let what = format!("record {records} at the moment the QSO ended");
    course.run_until(&what, 5 * STEP_MS, |_| course.records().len() == records);
}

#[track_caller]
fn nobody_named_as_given_up(course: &Course) {
    let left = course.program.station_value(A, StationValueName::Left);
    let is_absent = matches!(left, None | Some(StationValue::Left(None)));
    assert!(is_absent, "a logged QSO is no station given up: {left:?}");
}

#[track_caller]
fn external_log_has_once(course: &Course, other: &Other) {
    let given = course.program.udp.sent_to(EXTERNAL_LOG);
    let given: Vec<Given> = given.iter().map(|d| external_log::read(d)).collect();
    let [Given::QsoLogged { dx_call, .. }, Given::LoggedAdif { .. }] = &given[..] else {
        panic!("QSO Logged and then Logged ADIF, once each: {given:?}");
    };
    assert_eq!(dx_call, other.callsign);
}

/// Both stations have confirmed their reports: when only the last 73 is lost, the QSO must not be
/// missing in the logs, and what he sends later must not log it twice.
// Proves: TC-010-045
#[test]
fn a_station_silent_after_the_rrr_is_logged_once_when_the_shack_gives_up() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.udp_targets = vec![UDPTarget {
        address: "127.0.0.1".into(),
        port: EXTERNAL_LOG.into(),
        enabled: true,
        messages: vec![UDPMessage::QsoLogged, UDPMessage::LoggedAdif],
        multicast_ttl: 1,
        multicast_interface: None,
    }];
    put_settings(&start.data_directory, settings);
    let mut course = Course::start(&start, OperatingMode::Ft8);
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");

    course.starts_cq();
    course.sends("CQ K1ABC FN42");
    works_up_to_the_rrr(&mut course, &FIRST);
    let report = course.report_for(&FIRST.calls().text);
    for _ in 0..leave_calls(&course) {
        course.sends(&rrr(&FIRST));
    }
    assert!(course.program.udp.sent_to(EXTERNAL_LOG).is_empty());
    course.logs(FIRST.callsign);
    course.sends_nothing(1);
    nobody_named_as_given_up(&course);
    let records = course.records();
    for (name, value) in [("rst_sent", report.as_str()), ("rst_rcvd", "-10")] {
        assert_eq!(field(&records[0], name), Some(value), "{name}: {records:?}");
    }
    external_log_has_once(&course, &FIRST);

    hears(&course, &FIRST, "73");
    course.sends_nothing(1);
    hears(&course, &FIRST, "R-10");
    course.double_clicks(&FIRST.says("R-10").text);
    course.sends(&rrr(&FIRST));
    course.sends_nothing(1);
    external_log_has_once(&course, &FIRST);
    course.ends();
}

/// A station that never hears the RRR must not keep Auto busy, and its QSO is logged all the same.
// Proves: TC-010-045
#[test]
fn with_auto_on_a_station_that_repeats_its_report_to_the_end_is_logged_once_and_left_alone() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.sets_auto(true);
    course.hears_all(&[FIRST.calls()]);
    up_to_the_rrr(&mut course, &FIRST);
    course.sends(&rrr(&FIRST));
    for _ in 1..leave_calls(&course) {
        hears(&course, &FIRST, "R-10");
        course.sends(&rrr(&FIRST));
    }
    course.logs(FIRST.callsign);
    for _ in 0..3 {
        hears(&course, &FIRST, "R-10");
        course.sends_nothing(1);
        nobody_named_as_given_up(&course);
    }
    course.ends();
}

/// In a contest a station often goes back to its CQ without a 73. The QSO must count with both QSO
/// exchanges, and he still gets his RRR when he asks for it again.
// Proves: TC-010-045
#[test]
fn in_a_contest_a_station_that_calls_cq_after_the_rrr_is_logged_with_both_exchanges_and_answered() {
    const CALLS: usize = 3;
    let folder = TestFolder::new();
    let mut course = started(&folder);
    let program = &course.program;
    let answer = program.set_special_activity(A, Activity::None, Some("DX"));
    assert!(taken(&answer), "the QSO exchange: {answer:?}");
    let mut contest = contest_with_serial();
    contest.auto_keys.leave_mode = LeaveMode::Calls;
    contest.auto_keys.leave_calls = Some(CALLS as i64);
    contest.auto_keys.tx_changes = None;
    program.contest_selected(A, contest);
    course.sets_auto(true);

    course.hears_all(&[FIRST.calls()]);
    let rst = rst_for(&course, &FIRST.calls().text);
    course.sends(&format!("W9XYZ K1ABC {rst} 0001"));
    hears(&course, &FIRST, "R 579 0012");
    course.sends(&rrr(&FIRST));
    for _ in 1..CALLS {
        course.hears_all(&[FIRST.cq("RU ")]);
        course.sends(&rrr(&FIRST));
    }
    course.logs(FIRST.callsign);
    course.hears_all(&[FIRST.cq("RU ")]);
    course.sends_nothing(1);
    nobody_named_as_given_up(&course);
    let records = course.records();
    for (name, value) in [
        ("rst_sent", rst.as_str()),
        ("stx", "0001"),
        ("rst_rcvd", "579"),
        ("srx", "0012"),
    ] {
        assert_eq!(field(&records[0], name), Some(value), "{name}: {records:?}");
    }

    hears(&course, &FIRST, "R 579 0012");
    course.sends(&rrr(&FIRST));
    course.ends();
}

/// The operator decides when a QSO ends: his click on another station or his Halt QSO logs it at
/// that moment, his click on the same station goes on with it, and an RRR that was still on the air
/// at the halt has confirmed nothing yet.
// Proves: TC-010-045
#[test]
fn a_click_on_another_station_or_halt_qso_logs_after_a_complete_rrr_and_not_during_the_first() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");
    works_up_to_the_rrr(&mut course, &FIRST);
    course.sends(&rrr(&FIRST));
    goes_on_at_the_double_click(&mut course, &FIRST);
    course.sends(&rrr(&FIRST));

    course.hears_all(&[SECOND.calls()]);
    course.logs(FIRST.callsign);
    course.double_clicks(&SECOND.calls().text);
    logged_at_once(&course, 1);
    up_to_the_rrr(&mut course, &SECOND);
    course.begins(&rrr(&SECOND));
    course.run(1000);
    course.halts_qso();
    assert!(course.program.on_air(A), "the RRR runs to its end");
    course.transmission_ends();
    course.sends_nothing(1);

    goes_on_at_the_double_click(&mut course, &SECOND);
    course.sends(&rrr(&SECOND));
    course.logs(SECOND.callsign);
    course.halts_qso();
    logged_at_once(&course, 2);

    // A second QSO with him.
    let cq = SECOND.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    let report = course.report_for(&cq.text);
    course.sends("N5KO K1ABC FN42");
    course.hears_all(&[SECOND.calls()]);
    course.sends(&format!("N5KO K1ABC {report}"));
    hears(&course, &SECOND, "R-10");
    course.sends(&rrr(&SECOND));
    goes_on_at_the_double_click(&mut course, &SECOND);
    course.sends(&rrr(&SECOND));
    course.logs(SECOND.callsign);
    course.halts_qso();
    logged_at_once(&course, 3);
    course.ends();
}

/// Closing the program right after the RRR must not lose the QSO.
// Proves: TC-010-045
#[test]
fn a_closing_after_a_complete_rrr_leaves_the_qso_in_the_log_file() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    works_up_to_the_rrr(&mut course, &FIRST);
    course.sends(&rrr(&FIRST));
    course.logs(FIRST.callsign);
    course.closes();
    let records = course.records();
    assert_eq!(records.len(), 1, "in the file at the end: {records:?}");
    assert_eq!(field(&records[0], "call"), Some(FIRST.callsign));
}

/// The other station cannot have copied an RRR that was cut off, so the log must not claim a QSO.
// Proves: TC-010-045
#[test]
fn a_first_rrr_cut_off_by_a_lost_cat_link_logs_nothing_at_halt_qso() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    works_up_to_the_rrr(&mut course, &FIRST);
    course.begins(&rrr(&FIRST));
    course.run(1000);
    course.cat_port_goes();
    let tone = course.program.audio.tones().pop().expect("the RRR");
    let played_ms = tone.to_ms - tone.from_ms;
    let is_cut_off = played_ms < 12_000.0;
    assert!(
        is_cut_off,
        "inconclusive: the RRR was not cut off: {played_ms} ms"
    );
    course.halts_qso();
    course.sends_nothing(1);
    course.cat_link_comes_back();
    course.run_until("the radio released", 5 * STEP_MS, |p| !p.keyed());
    course.ends();
}
