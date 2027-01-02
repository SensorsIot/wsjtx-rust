//! TC-010-061 'No caller is forgotten, and each QSO is logged once': its courses, on the assembled
//! program with TestFakes at the OutsideThings and the test's clock. Auto is on in all of them. What
//! holds in every course, `common::course` checks at each step: each message is sent in the next own
//! period and once, and a record comes only after the test has told it by `logs`, which so stands
//! directly before what completes the QSO.

use wsjt_rust_ranking::RankingClass;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{AutoKeys, LeaveMode, OperatingMode};

use crate::common::course::{Course, Other};
use crate::common::program::{RadioSetup, Start, CALLSIGN, STEP_MS};
use crate::common::signal::Signal;
use crate::common::TestFolder;
use crate::tc_000_020_courses::{count, imported, qso};
use crate::tc_039_062_courses::{given_up, ignores, works, works_caller};

/// The shack stops after this many messages without anything new from him.
const LIMIT: usize = 4;

/// The program in this mode with Auto on and these keys of the operating strategy altered.
fn started(folder: &TestFolder, mode: OperatingMode, change: impl FnOnce(&mut AutoKeys)) -> Course {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    let mut course = Course::start(&start, mode);
    course.program.strategy_changed(A, |strategy| {
        let keys = &mut strategy.auto_keys;
        assert_eq!(keys.leave_mode, LeaveMode::Calls);
        assert!(!keys.cq_when_idle, "inconclusive: Auto calls CQ");
        keys.leave_calls = Some(LIMIT as i64);
        change(keys);
    });
    course.sets_auto(true);
    course
}

const fn with_snr(other: Other, snr_db: f64) -> Other {
    Other { snr_db, ..other }
}

fn to(other: &Other, end: &str) -> String {
    format!("{} K1ABC {end}", other.callsign)
}

/// The SNR of the last message of this content, as decoded.
#[track_caller]
fn snr(course: &Course, message: &Signal) -> i32 {
    let heard = course.program.heard(A, &message.text);
    heard.expect("heard before").snr_db
}

#[track_caller]
fn is_weaker(course: &Course, weak: &Signal, strong: &Signal) {
    assert!(
        snr(course, weak) < snr(course, strong),
        "inconclusive: {} is not decoded weaker than {}",
        weak.text,
        strong.text
    );
}

/// The record is there as soon as his message is, before the shack transmits again.
#[track_caller]
fn is_logged_as_it_is_heard(course: &Course, records: usize) {
    course.run_until("the record at his RR73", 5 * STEP_MS, |p| {
        assert!(!p.on_air(A), "logged only with the next transmission");
        course.records().len() == records
    });
}

/// The course of 2026-12-31, when OtherStations that called were forgotten: the first one never
/// answers and is stronger than the second, and the second misses our RR73.
fn the_course_of_2026_12_31(mode: OperatingMode) {
    const FIRST: Other = with_snr(Other::new("W9XYZ", "EN37", 1200.0), -2.0);
    const SECOND: Other = with_snr(Other::new("N5KO", "EM12", 1700.0), -7.0);
    const THIRD: Other = Other::new("K6ABC", "CM87", 700.0);
    /// Not in the log yet, so that the operating strategy puts him before the second, who is.
    const FOURTH: Other = Other::new("W3ABC", "FM19", 2300.0);

    let folder = TestFolder::new();
    let mut course = started(&folder, mode, |_| ());
    course.hears_all(&[FIRST.cq("")]);
    course.sends(&to(&FIRST, "FN42"));

    course.hears_all(&[SECOND.calls()]);
    is_weaker(&course, &SECOND.calls(), &FIRST.cq(""));
    works_caller(&mut course, &SECOND, &[]);

    course.hears_all(&[THIRD.calls()]);
    let to_the_third = course.report_for(&THIRD.calls().text);
    course.sends(&to(&THIRD, &to_the_third));
    course.hears_all(&[THIRD.says("R-10"), SECOND.says("R-10")]);
    course.logs(THIRD.callsign);
    course.sends(&to(&THIRD, "RR73"));

    course.hears_all(&[THIRD.says("73"), FOURTH.calls()]);
    works_caller(&mut course, &FOURTH, &[]);
    course.hears_all(&[FOURTH.says("73")]);
    course.sends(&to(&SECOND, "RR73"));
    course.hears_all(&[SECOND.says("73")]);
    course.sends_nothing(1);
    course.keyed_for_the_messages_only();
    course.ends();
}

/// Else a caller waits for an OtherStation that is gone, or is not answered although he still
/// calls, and a QSO made is missing in the log or stands there twice.
// Proves: TC-010-061
#[test]
fn in_ft8_a_caller_takes_the_turn_of_a_stronger_silent_station_and_who_missed_our_rr73_gets_it_again(
) {
    the_course_of_2026_12_31(OperatingMode::Ft8);
}

/// The same in FT4.
// Proves: TC-010-061
#[test]
fn in_ft4_a_caller_takes_the_turn_of_a_stronger_silent_station_and_who_missed_our_rr73_gets_it_again(
) {
    the_course_of_2026_12_31(OperatingMode::Ft4);
}

/// Three call in one period, each once. The operating strategy prefers a new call and then the farther
/// one, which is the weaker here. One of them was worked before on the band: Auto does not call him,
/// but answers him behind the new ones.
fn three_call_at_once(mode: OperatingMode) {
    const NEAR: Other = with_snr(Other::new("W9XYZ", "EN37", 1200.0), -2.0);
    const WORKED_BEFORE: Other = with_snr(Other::new("G4ABC", "IO91", 700.0), -7.0);
    const FAR: Other = with_snr(Other::new("JA1ABC", "PM95", 1700.0), -12.0);

    let folder = TestFolder::new();
    let mut course = started(&folder, mode, |_| ());
    let log = qso(mode, CALLSIGN, WORKED_BEFORE.callsign, "120000");
    let added = imported(&mut course, &format!("<eoh>\n{log}"));
    assert_eq!(added, [count(CALLSIGN, 1, 0)], "inconclusive: the log");
    course.hears_all(&[WORKED_BEFORE.cq("")]);
    course.sends_nothing(1);

    course.hears_all(&[NEAR.calls(), FAR.calls(), WORKED_BEFORE.calls()]);
    is_weaker(&course, &FAR.calls(), &WORKED_BEFORE.calls());
    is_weaker(&course, &WORKED_BEFORE.calls(), &NEAR.calls());
    for caller in [FAR, NEAR, WORKED_BEFORE] {
        works_caller(&mut course, &caller, &[]);
    }
    course.ends();
}

/// Else who calls once and then waits politely for his turn is never answered, or the operator's
/// strategy counts for nothing as soon as several call.
// Proves: TC-010-061
#[test]
fn in_ft8_three_who_call_once_in_one_period_are_all_worked_in_the_order_of_the_ranking_also_one_worked_before(
) {
    three_call_at_once(OperatingMode::Ft8);
}

/// The same in FT4.
// Proves: TC-010-061
#[test]
fn in_ft4_three_who_call_once_in_one_period_are_all_worked_in_the_order_of_the_ranking_also_one_worked_before(
) {
    three_call_at_once(OperatingMode::Ft4);
}

const HIM: Other = Other::new("W9XYZ", "EN37", 1200.0);
const CALLER: Other = Other::new("N5KO", "EM12", 1700.0);

/// The operator double-clicks CALLER, who calls while the QSO with another one runs; only he can
/// interrupt it.
#[track_caller]
fn the_operator_takes_the_caller(course: &mut Course) {
    course.double_clicks(&CALLER.calls().text);
}

/// The operator leaves HIM for CALLER once both have the report, and HIM says RR73 while CALLER is
/// worked.
fn his_rr73_comes_while_another_is_worked(mode: OperatingMode) {
    let folder = TestFolder::new();
    let mut course = started(&folder, mode, |_| ());
    course.hears_all(&[HIM.cq("")]);
    let to_him = course.report_for(&HIM.cq("").text);
    course.sends(&to(&HIM, "FN42"));
    course.hears_all(&[HIM.says("-10")]);
    course.sends(&to(&HIM, &format!("R{to_him}")));

    course.hears_all(&[CALLER.calls()]);
    the_operator_takes_the_caller(&mut course);
    let to_the_caller = course.report_for(&CALLER.calls().text);
    course.sends(&to(&CALLER, &to_the_caller));
    course.logs(HIM.callsign);
    course.hears_all(&[HIM.says("RR73"), CALLER.says("R-10")]);
    is_logged_as_it_is_heard(&course, 1);
    course.logs(CALLER.callsign);
    course.sends(&to(&CALLER, "RR73"));
    course.hears_all(&[CALLER.says("73")]);
    course.sends(&to(&HIM, "73"));
    course.ends();
}

/// Else a QSO that both sides have made is missing in our log.
// Proves: TC-010-061
#[test]
fn in_ft8_an_rr73_for_an_interrupted_qso_logs_it_at_once_and_he_gets_his_73_after_the_other() {
    his_rr73_comes_while_another_is_worked(OperatingMode::Ft8);
}

/// The same in FT4.
// Proves: TC-010-061
#[test]
fn in_ft4_an_rr73_for_an_interrupted_qso_logs_it_at_once_and_he_gets_his_73_after_the_other() {
    his_rr73_comes_while_another_is_worked(OperatingMode::Ft4);
}

/// HIM says RR73 though his report never reached us, first while CALLER is worked and then when he is
/// worked himself.
fn his_rr73_comes_without_his_report(mode: OperatingMode) {
    let folder = TestFolder::new();
    let mut course = started(&folder, mode, |_| ());
    course.hears_all(&[HIM.calls()]);
    let our_report = to(&HIM, &course.report_for(&HIM.calls().text));
    course.sends(&our_report);

    course.hears_all(&[CALLER.calls()]);
    the_operator_takes_the_caller(&mut course);
    let to_the_caller = course.report_for(&CALLER.calls().text);
    course.sends(&to(&CALLER, &to_the_caller));
    course.hears_all(&[HIM.says("RR73"), CALLER.says("R-10")]);
    course.logs(CALLER.callsign);
    course.sends(&to(&CALLER, "RR73"));

    course.hears_all(&[CALLER.says("73")]);
    course.sends(&our_report);
    course.hears_all(&[HIM.says("RR73")]);
    course.sends(&our_report);
    course.hears_all(&[HIM.says("R-10")]);
    course.logs(HIM.callsign);
    course.sends(&to(&HIM, "RR73"));
    course.ends();
}

/// Else the log holds a QSO without his report, which counts for nothing.
// Proves: TC-010-061
#[test]
fn in_ft8_an_rr73_without_his_report_logs_nothing_and_he_gets_our_report_until_his_comes() {
    his_rr73_comes_without_his_report(OperatingMode::Ft8);
}

/// The same in FT4.
// Proves: TC-010-061
#[test]
fn in_ft4_an_rr73_without_his_report_logs_nothing_and_he_gets_our_report_until_his_comes() {
    his_rr73_comes_without_his_report(OperatingMode::Ft4);
}

/// On the band all the time, and called when nobody waits.
const TOP: Other = Other::new("K6ABC", "CM87", 700.0);

/// HIM calls in every period, each time with another SNR. In between the operator has another caller
/// worked.
fn he_calls_without_end(mode: OperatingMode) {
    let him = |number: usize| {
        let snr_db = [-2.0, -11.0, -5.0, -8.0][number % 4];
        with_snr(HIM, snr_db).calls()
    };

    let folder = TestFolder::new();
    let mut course = started(&folder, mode, |_| ());
    course.hears_all(&[him(0), TOP.cq("")]);
    let our_report = to(&HIM, &course.report_for(&him(0).text));
    let first_snr = snr(&course, &him(0));
    course.sends(&our_report);

    course.hears_all(&[him(1), CALLER.calls(), TOP.cq("")]);
    assert_ne!(snr(&course, &him(1)), first_snr, "inconclusive: his SNR");
    the_operator_takes_the_caller(&mut course);
    works_caller(&mut course, &CALLER, &[him(2), TOP.cq("")]);

    for number in 3..LIMIT + 2 {
        course.hears_all(&[him(number), TOP.cq("")]);
        course.sends(&our_report);
    }
    course.hears_all(&[him(LIMIT + 2), TOP.cq("")]);
    works(&mut course, &TOP, &[him(LIMIT + 3)]);
    given_up_for_good(&mut course, &him(LIMIT));
    course.ends();
}

/// The OtherStation given up goes on with this message and gets nothing, though nobody else is
/// there.
#[track_caller]
fn given_up_for_good(course: &mut Course, message: &Signal) {
    for _ in 0..2 {
        course.hears_all(std::slice::from_ref(message));
        course.sends_nothing(1);
    }
}

/// Else one OtherStation that does not hear us holds the shack for the whole evening.
// Proves: TC-010-061
#[test]
fn in_ft8_who_calls_without_end_is_answered_up_to_the_limit_across_another_qso_then_others_are_called(
) {
    he_calls_without_end(OperatingMode::Ft8);
}

/// The same in FT4.
// Proves: TC-010-061
#[test]
fn in_ft4_who_calls_without_end_is_answered_up_to_the_limit_across_another_qso_then_others_are_called(
) {
    he_calls_without_end(OperatingMode::Ft4);
}

/// HIM never copies our RR73 and repeats his R and report in every period.
fn he_never_copies_our_rr73(mode: OperatingMode) {
    let folder = TestFolder::new();
    let mut course = started(&folder, mode, |_| ());
    course.hears_all(&[HIM.calls()]);
    works_caller(&mut course, &HIM, &[]);
    let repeat = [HIM.says("R-10"), TOP.cq("")];
    for _ in 1..LIMIT {
        course.hears_all(&repeat);
        course.sends(&to(&HIM, "RR73"));
    }
    course.hears_all(&repeat);
    works(&mut course, &TOP, &repeat[..1]);
    given_up_for_good(&mut course, &repeat[0]);
    assert_eq!(course.records().len(), 2, "HIM and TOP once each");
    course.ends();
}

/// Else a QSO that is in the log long ago keeps the transmitter busy without end.
// Proves: TC-010-061
#[test]
fn in_ft8_who_repeats_his_r_and_report_after_our_rr73_gets_it_up_to_the_limit_then_others_are_called(
) {
    he_never_copies_our_rr73(OperatingMode::Ft8);
}

/// The same in FT4.
// Proves: TC-010-061
#[test]
fn in_ft4_who_repeats_his_r_and_report_after_our_rr73_gets_it_up_to_the_limit_then_others_are_called(
) {
    he_never_copies_our_rr73(OperatingMode::Ft4);
}

/// The list of this message, heard before, has it on top as a call to us.
#[track_caller]
fn is_on_top(course: &Course, message: &Signal) {
    let heard = course.program.heard(A, &message.text).expect("heard");
    let tops = course.program.top_rows(A, heard.period_start_ms);
    let (top, _) = tops.first().expect("the list of his call");
    assert_eq!(top.decoded_message.content, message.text, "on top");
    assert_eq!(top.ranking_class, Some(RankingClass::CallsUs));
}

/// Else the OtherStation we have called in vain hears us at last and calls, and nobody answers him.
// Proves: TC-010-061
#[test]
fn who_was_called_in_vain_and_calls_us_3_minutes_later_is_on_top_and_answered() {
    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4, |_| ());
    let cq = HIM.cq("");
    for _ in 0..LIMIT {
        course.hears_all(std::slice::from_ref(&cq));
        course.sends(&to(&HIM, "FN42"));
    }
    course.hears_all(std::slice::from_ref(&cq));
    course.sends_nothing(1);
    given_up(&course, &HIM);

    course.run(3 * 60_000);
    course.hears_all(&[TOP.cq(""), HIM.calls()]);
    works_caller(&mut course, &HIM, &[]);
    is_on_top(&course, &HIM.calls());
    course.sets_auto(false);
    course.ends();
}

/// Who calls us wants a QSO, and gets one however weak he is. Only whom the operator ignores gets
/// none.
// Proves: TC-010-061
#[test]
fn a_caller_below_the_minimum_snr_is_answered_and_an_ignored_one_is_not() {
    const IGNORED: Other = Other::new("JA1ABC", "PM95", 700.0);

    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4, |_| ());
    course.program.strategy_changed(A, |strategy| {
        strategy.ranking_keys.minimum_snr_db = Some(0);
    });
    course.sets_auto(false);
    ignores(&course, &IGNORED);
    course.sets_auto(true);
    course.hears_all(&[HIM.cq("")]);
    course.sends_nothing(1);
    course.hears_all(&[IGNORED.calls(), HIM.calls()]);
    assert!(snr(&course, &HIM.calls()) < 0, "inconclusive: his SNR");
    works_caller(&mut course, &HIM, &[IGNORED.calls()]);
    course.hears_all(&[IGNORED.calls()]);
    course.sends_nothing(1);
    course.ends();
}

/// Who was given up may hear us later. Else he calls in vain for the rest of the evening.
// Proves: TC-010-061
#[test]
fn who_was_given_up_at_the_limit_and_calls_again_after_10_minutes_is_on_top_and_answered() {
    let folder = TestFolder::new();
    let mut course = started(&folder, OperatingMode::Ft4, |_| ());
    let calls = HIM.calls();
    course.hears_all(std::slice::from_ref(&calls));
    let our_report = to(&HIM, &course.report_for(&calls.text));
    for _ in 0..LIMIT {
        course.sends(&our_report);
        course.hears_all(std::slice::from_ref(&calls));
    }
    course.sends_nothing(1);
    given_up(&course, &HIM);
    course.hears_all(std::slice::from_ref(&calls));
    course.sends_nothing(1);

    course.run(10 * 60_000);
    course.hears_all(&[calls.clone(), TOP.cq("")]);
    works_caller(&mut course, &HIM, &[]);
    is_on_top(&course, &calls);
    course.sets_auto(false);
    course.ends();
}
