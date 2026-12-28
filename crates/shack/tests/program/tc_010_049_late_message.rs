//! TC-010-049 'A late message of a logged QSO gives no second log entry': its courses, on the
//! assembled program with TestFakes at the OutsideThings and the test's clock. That the shack log
//! has a record for each QSO told by `logs` and no other, `common::course` checks at each step.

use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_transmit::transmit;

use crate::common::adif::field;
use crate::common::course::{Course, Other};
use crate::common::program::{RadioSetup, Start, PERIOD_MS, STEP_MS};
use crate::common::TestFolder;

const HE: Other = Other::new("W9XYZ", "EN37", 1200.0);

const TX1: &str = "W9XYZ K1ABC FN42";
const RRR: &str = "W9XYZ K1ABC RRR";
const TX5: &str = "W9XYZ K1ABC 73";

fn started(folder: &TestFolder) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    let course = Course::start(&start, OperatingMode::Ft8);
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");
    course
}

#[track_caller]
fn hears(course: &Course, end: &str) {
    course.hears_all(&[HE.says(end)]);
}

/// He calls CQ, the operator double-clicks it, and Tx1 goes out.
#[track_caller]
fn called_on_his_cq(course: &mut Course) {
    let cq = HE.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    course.sends(TX1);
}

/// A whole QSO on his CQ with both signal reports, logged when the shack's 73 goes out. The
/// signal report the shack sent.
#[track_caller]
fn worked_with_both_reports(course: &mut Course, his_report: &str) -> String {
    called_on_his_cq(course);
    let report = course.report_for(&HE.cq("").text);
    hears(course, his_report);
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    hears(course, "RR73");
    course.logs(HE.callsign);
    course.sends(TX5);
    course.sends_nothing(1);
    report
}

#[track_caller]
fn records_are(course: &Course, count: usize, why: &str) {
    let records = course.records();
    assert_eq!(records.len(), count, "{why}: {records:?}");
}

/// A station that did not copy the shack's 73 sends its RR73 again, also after its next CQ was
/// clicked. It gets its 73, but a record of that would be a false QSO without signal reports, which
/// goes to LoTW. A further QSO with signal reports is a real one and must not be lost.
// Proves: TC-010-049
#[test]
fn his_late_rr73_after_his_cq_is_answered_and_not_logged_and_a_real_further_qso_is_logged() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    worked_with_both_reports(&mut course, "-10");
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
    hears(&course, "RR73");
    course.sends(TX5);
    course.sends_nothing(1);
    records_are(&course, 1, "his late RR73 before Tx1 is no further QSO");

    called_on_his_cq(&mut course);
    hears(&course, "RR73");
    course.double_clicks(&HE.says("RR73").text);
    course.sends(TX5);
    course.sends_nothing(1);
    records_are(&course, 1, "his late RR73 after Tx1 is no further QSO");

    let report = worked_with_both_reports(&mut course, "-15");
    records_are(
        &course,
        2,
        "a further QSO with both signal reports is logged",
    );
    let records = course.records();
    for (name, value) in [("rst_sent", report.as_str()), ("rst_rcvd", "-15")] {
        assert_eq!(field(&records[1], name), Some(value), "{name}: {records:?}");
    }
    course.ends();
}

/// A station that did not copy the shack's RRR sends its R and signal report again, also after its
/// next CQ was clicked. It gets its RRR, but however that ends, a record of it would be a false QSO
/// in which the shack sent no signal report, and that goes to LoTW.
// Proves: TC-010-049
#[test]
fn his_late_r_and_signal_report_after_his_cq_gets_its_rrr_and_is_not_logged_at_halt_qso_or_his_73()
{
    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.hears_all(&[HE.calls()]);
    course.double_clicks(&HE.calls().text);
    let report = course.report_for(&HE.calls().text);
    course.sends(&format!("W9XYZ K1ABC {report}"));
    hears(&course, "R-10");
    course.sends(RRR);
    course.logs(HE.callsign);
    hears(&course, "73");
    course.sends_nothing(1);
    records_are(&course, 1, "the first QSO is logged");

    called_on_his_cq(&mut course);
    hears(&course, "R-10");
    course.sends(RRR);
    course.halts_qso();
    course.sends_nothing(1);
    records_are(&course, 1, "his late report is no further QSO at Halt QSO");

    called_on_his_cq(&mut course);
    hears(&course, "R-10");
    course.sends(RRR);
    hears(&course, "73");
    course.sends_nothing(1);
    records_are(&course, 1, "his late report is no further QSO at his 73");
    course.ends();
}
