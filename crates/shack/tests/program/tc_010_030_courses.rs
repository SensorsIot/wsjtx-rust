//! TC-010-030 'With "After a CQ" and no CQ by hand only a DoubleClick starts, a free-text 73 counts,
//! FT8 and FT4 are alike': its courses, on the assembled program with TestFakes at the OutsideThings
//! and the test's clock. "Answer callers" has its value at first, "After a CQ". What holds in every
//! course, `common::course` checks at each step: a record comes only after the test has told it by
//! `logs`, which so stands directly before what completes the QSO.

use wsjt_rust_qso::{LeaveReason, StartRefusal};
use wsjt_rust_ranking::band_picture::MessageFamily;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{LeaveMode, OperatingMode};
use wsjt_rust_transmit::start_window;
use wsjt_rust_ui::{StationValue, StationValueName};

use crate::common::adif::field;
use crate::common::course::{Course, Other, OTHER_HZ, OTHER_SNR_DB};
use crate::common::program::{period_ms, RadioSetup, Start, OTHER, STEP_MS};
use crate::common::signal::signal;
use crate::common::TestFolder;
use crate::tc_039_062_courses::{
    given_up, leaves_after_four_calls, leaves_who_works_another, left_for, works_four_others,
};

const RR73: &str = "W9XYZ K1ABC RR73";

fn started(folder: &TestFolder) -> Course {
    started_in(folder, OperatingMode::Ft4)
}

fn started_in(folder: &TestFolder, mode: OperatingMode) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    let course = Course::start(&start, mode);
    assert!(!course.program.auto_on(A), "inconclusive: Auto is off");
    course
}

/// leaveCalls of the operating strategy selected, whose LeaveMode is calls.
#[track_caller]
fn leave_calls(course: &Course) -> usize {
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    keys.leave_calls.expect("leaveCalls") as usize
}

/// The calls end in manual as in Auto, when he begins with the fourth OtherStation. Else the
/// operator loses an OtherStation he could have worked, or his transmitter calls without end.
// Proves: TC-010-030
#[test]
fn a_station_that_does_not_answer_is_given_up_and_worked_only_at_the_double_click() {
    const HIM: Other = Other::new(OTHER, "EN37", OTHER_HZ);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_after_four_calls(&course);
    course.hears("CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    works_four_others(&mut course, &HIM, &[]);
    course.sends_nothing(1);
    given_up(&course, &HIM);
    for _ in 0..3 {
        course.hears("K1ABC W9XYZ -10");
        course.sends_nothing(1);
    }
    course.hears("K1ABC W9XYZ -10");
    course.double_clicks("K1ABC W9XYZ -10");
    let report = course.report_for("K1ABC W9XYZ -10");
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    course.logs(OTHER);
    course.hears("K1ABC W9XYZ RR73");
    course.sends("W9XYZ K1ABC 73");
    course.ends();
}

/// Else the transmitter calls on for an OtherStation that works another one, or calls somebody the
/// operator did not choose.
// Proves: TC-010-030
#[test]
fn by_hand_the_calls_end_when_he_works_another_and_nobody_else_is_called() {
    const HIM: Other = Other::new(OTHER, "EN37", OTHER_HZ);
    const ELSE: Other = Other::new("JA1ABC", "PM95", 1700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    leaves_who_works_another(&course);
    course.hears_all(&[HIM.cq(""), ELSE.cq("")]);
    course.double_clicks("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");
    course.hears_all(&[HIM.sends("W6ABC W9XYZ -10"), ELSE.cq("")]);
    course.sends_nothing(1);
    left_for(&course, &HIM, LeaveReason::WorksAnother);
    // Free again: with Auto he would be called now.
    course.hears_all(&[HIM.cq(""), ELSE.cq("")]);
    course.sends_nothing(1);
    course.keyed_for_the_messages_only();
    course.ends();
}

/// W9XYZ is called by hand on his CQ, nobody else is there, and every call has gone out unanswered.
#[track_caller]
fn calls_him_to_the_last_call(course: &mut Course) {
    course.hears("CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    for _ in 0..leave_calls(course) {
        course.sends("W9XYZ K1ABC FN42");
    }
}

/// On a slow PC the last list comes after the next own period has begun. Else the radio is keyed
/// there for a moment, with nothing to send, for an OtherStation that is given up.
// Proves: TC-010-030
#[test]
fn a_station_given_up_by_a_late_list_does_not_key_the_radio() {
    const HIM: Other = Other::new(OTHER, "EN37", OTHER_HZ);

    let folder = TestFolder::new();
    let mut course = started(&folder);
    calls_him_to_the_last_call(&mut course);
    // Let go as the own period begins: a call that is ready is keyed now, and has no tone yet.
    course.decoded_late(&[], 0);
    course.sends_nothing(1);
    given_up(&course, &HIM);
    course.keyed_for_the_messages_only();
    course.ends();
}

/// Else an operator who waits for the answer to his last call loses a period, or the OtherStation,
/// when his PC decodes the answer only after the own period has begun.
// Proves: TC-010-030
#[test]
fn a_late_answer_to_the_last_call_is_answered_in_the_same_period() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    calls_him_to_the_last_call(&mut course);
    let report = course.report_for("CQ W9XYZ EN37");
    let answer = signal("K1ABC W9XYZ -10", OTHER_HZ).snr(OTHER_SNR_DB);
    let own_period = course.decoded_late(&[answer], 300);
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    course.sent_in(own_period);
    course.keyed_for_the_messages_only();
    course.logs(OTHER);
    course.hears("K1ABC W9XYZ RR73");
    course.sends("W9XYZ K1ABC 73");
    course.ends();
}

/// He answers the shack's CQ and is worked, without an act of the operator, up to his R and SignalReport:
/// RR73 comes next.
#[track_caller]
fn works_him_after_a_cq(course: &mut Course) {
    course.starts_cq();
    course.sends("CQ K1ABC FN42");
    course.hears("K1ABC W9XYZ EN37");
    let report = course.report_for("K1ABC W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC {report}"));
    course.hears("K1ABC W9XYZ R-10");
}

/// The RR73 goes out, and as it starts the QSO is logged and the operator is free for the next
/// caller.
#[track_caller]
fn completes_with_the_start_of_rr73(course: &mut Course) {
    course.logs(OTHER);
    course.begins(RR73);
    course.run_until("the QSO logged as RR73 starts", 5 * STEP_MS, |p| {
        course.records().len() == 1 && p.other_callsign(A).is_none()
    });
    course.transmission_ends();
}

/// The same QSO in either mode: after the CQ to its record, and what his repeats bring.
fn is_logged_at_rr73_and_his_repeats_are_answered(mode: OperatingMode) {
    let folder = TestFolder::new();
    let mut course = started_in(&folder, mode);
    let answers = leave_calls(&course);
    works_him_after_a_cq(&mut course);
    completes_with_the_start_of_rr73(&mut course);

    // Right after our RR73 he still belongs to the callers after the CQ, and gets it again.
    course.hears("K1ABC W9XYZ R-10");
    course.sends(RR73);
    course.sends_nothing(1);

    // Nobody called: from now on nothing before the DoubleClick, and RR73 once at it.
    course.hears("K1ABC W9XYZ R-10");
    course.sends_nothing(1);
    course.hears("K1ABC W9XYZ R-10");
    course.double_clicks("K1ABC W9XYZ R-10");
    course.sends(RR73);
    course.sends_nothing(1);

    // Auto on: once for each repeat, up to the limit counted from the DoubleClick; the one lost
    // sets nothing back.
    course.sets_auto(true);
    course.sends_nothing(1);
    for answer in 1..answers {
        course.hears("K1ABC W9XYZ R-10");
        course.sends(RR73);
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
    course.double_click_refused("K1ABC W9XYZ 73", StartRefusal::NothingToAnswer);
    assert_eq!(course.records().len(), 1, "logged once");
    course.ends();
}

/// The QSO after a CQ must be in the log as soon as RR73 starts, and the operator free for the next
/// caller. The answers to his repeats are bounded, or they would tie up the transmitter; none may
/// give a false second QSO, which goes to LoTW.
// Proves: TC-010-030
#[test]
fn in_ft8_a_qso_after_a_cq_is_logged_at_rr73_and_his_repeats_are_answered_only_so_often() {
    is_logged_at_rr73_and_his_repeats_are_answered(OperatingMode::Ft8);
}

/// The same in FT4, with the same messages in the same order.
// Proves: TC-010-030
#[test]
fn in_ft4_a_qso_after_a_cq_is_logged_at_rr73_and_his_repeats_are_answered_only_so_often() {
    is_logged_at_rr73_and_his_repeats_are_answered(OperatingMode::Ft4);
}

/// On a slow PC his 73 is decoded only after the next own period has begun. The QSO is over by then:
/// the relays of the radio and the amplifier must not switch for nothing, and it is logged once.
// Proves: TC-010-030
#[test]
fn in_ft8_his_late_73_after_rr73_does_not_key_the_radio_and_gives_no_second_record() {
    /// After the start of the own period and before its audio delay.
    const LATE_MS: i64 = 100;
    const HIS_73: &str = "K1ABC W9XYZ 73";

    let folder = TestFolder::new();
    let mut course = started_in(&folder, OperatingMode::Ft8);
    works_him_after_a_cq(&mut course);
    completes_with_the_start_of_rr73(&mut course);

    let his_73 = signal(HIS_73, OTHER_HZ).snr(OTHER_SNR_DB);
    let own_period = course.decoded_late(&[his_73], LATE_MS);
    course.run_until("his 73 decoded", 5 * STEP_MS, |p| {
        p.heard(A, HIS_73).is_some()
    });
    let since_ms = course.program.clock.now() - own_period;
    assert!(
        since_ms < start_window::FT8_AUDIO_DELAY_MS,
        "inconclusive: his 73 counted only {since_ms} ms after the start of the own period"
    );
    course.sends_nothing(1);
    course.keyed_for_the_messages_only();
    assert_eq!(course.records().len(), 1, "logged once");
    course.ends();
}

/// The Rx and the Tx offset the page shows.
#[track_caller]
fn offsets(course: &Course) -> (f64, f64) {
    let value = |name| course.program.station_value(A, name);
    match (
        value(StationValueName::RxOffset),
        value(StationValueName::TxOffset),
    ) {
        (Some(StationValue::RxOffset(rx)), Some(StationValue::TxOffset(tx))) => (rx as f64, tx),
        other => panic!("the offsets on the page: {other:?}"),
    }
}

/// Somebody sends this text without callsigns at this frequency, and it is decoded as a free text.
#[track_caller]
fn hears_free_text(course: &Course, text: &str, hz: f64) {
    course.hears_all(&[signal(text, hz).snr(OTHER_SNR_DB)]);
    let heard = course.program.heard(A, text).expect("decoded");
    let family = heard.family;
    assert_eq!(family, Some(MessageFamily::FreeText), "inconclusive");
}

/// Many operators end a QSO with a text such as `TNX BOB 73`, which names no callsign. After our R
/// and SignalReport it must bring the QSO into the log, or it is missing there, and as his 73 it
/// needs no answer; a text of someone else, one that only looks like a 73, and one that comes before
/// his SignalReport must change nothing.
// Proves: TC-010-030
#[test]
fn a_73_in_free_text_on_the_rx_offset_after_our_r_and_report_logs_the_qso_and_no_other_text_does() {
    let folder = TestFolder::new();
    let mut course = started_in(&folder, OperatingMode::Ft8);
    course.hears("CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    let report = format!("W9XYZ K1ABC R{}", course.report_for("CQ W9XYZ EN37"));
    course.sends("W9XYZ K1ABC FN42");

    let (rx_hz, tx_hz) = offsets(&course);
    let far_hz = 2400.0;
    for (one, other) in [(rx_hz, tx_hz), (far_hz, rx_hz), (far_hz, tx_hz)] {
        let apart = (one - other).abs();
        assert!(apart >= 100.0, "inconclusive: {one} Hz is near {other} Hz");
    }

    // Before his SignalReport: the call goes on.
    hears_free_text(&course, "TNX BOB 73", rx_hz);
    course.sends("W9XYZ K1ABC FN42");

    course.hears("K1ABC W9XYZ -10");
    course.sends(&report);
    // Far from both offsets, then on the Rx offset with 73 only inside a longer word: the R and
    // SignalReport goes on.
    hears_free_text(&course, "TNX BOB 73", far_hz);
    course.sends(&report);
    hears_free_text(&course, "TNX BOB 1973", rx_hz);
    course.sends(&report);
    assert_eq!(offsets(&course), (rx_hz, tx_hz), "the offsets stayed");

    course.logs(OTHER);
    hears_free_text(&course, "TNX BOB 73", rx_hz);
    course.sends_nothing(1);
    assert_eq!(course.records().len(), 1, "logged once");
    course.ends();
}

/// The time of day in UTC as ADIF writes it.
fn time_of_day(ms: i64) -> String {
    let s = ms.div_euclid(1000) % 86_400;
    format!("{:02}{:02}{:02}", s / 3600, s / 60 % 60, s % 60)
}

// A DoubleClick must let the operator change OtherStations and return to the first contact.
// Proves: TC-010-030
#[test]
fn a_double_click_during_a_qso_calls_the_other_at_once_and_a_later_one_goes_on_with_the_first() {
    let folder = TestFolder::new();
    let mut course = started(&folder);
    course.hears("CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");
    course.hears("K1ABC W9XYZ -10");
    let report = course.report_for("CQ W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    let first_report = course.program.sent_items(A)[1].period_start_ms;

    course.hears("CQ N5KO EM12");
    course.double_clicks("CQ N5KO EM12");
    course.sends("N5KO K1ABC FN42");
    assert_eq!(course.program.other_callsign(A).as_deref(), Some("N5KO"));

    // Louder than before: the report logged is the one he was sent. His RR73 completes the QSO though
    // another OtherStation is called.
    let louder = signal("K1ABC W9XYZ RR73", OTHER_HZ).snr(OTHER_SNR_DB + 8.0);
    course.logs(OTHER);
    course.hears_all(&[louder]);
    assert_ne!(course.report_for("K1ABC W9XYZ RR73"), report);
    course.double_clicks("K1ABC W9XYZ RR73");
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
