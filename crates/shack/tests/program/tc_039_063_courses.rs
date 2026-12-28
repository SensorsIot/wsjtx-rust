//! TC-039-063 'A station double-clicked while Auto is on comes before Auto's next choice': its
//! courses, on the assembled program with TestFakes at the OutsideThings and the test's clock. What
//! holds in every course, `common::course` checks at each step: nothing is sent and nothing is
//! logged but what the course tells.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{DXCCEntityEntry, DXCCEntityEntryKind, LeaveMode, OperatingMode};

use crate::common::course::{Course, Other};
use crate::common::program::{period_ms, taken};
use crate::common::signal::Signal;
use crate::common::TestFolder;
use crate::tc_039_062_courses::{given_up, started, with, works, works_caller};

/// Of an excluded DXCCEntity, so that Auto calls him only where the operator chose him.
pub const UNRANKED: Other = Other::new("DK5AB", "JO62", 2300.0);
pub const TOP: Other = Other::new("N5KO", "EM12", 1700.0);

/// The program with Germany excluded in the operating strategy selected.
pub fn started_without_germany(folder: &TestFolder) -> Course {
    let course = started(folder);
    course.program.strategy_changed(A, |strategy| {
        let germany = DXCCEntityEntry {
            kind: DXCCEntityEntryKind::DxccEntity,
            value: "Fed. Rep. of Germany".into(),
            bands: None,
        };
        strategy.ranking_keys.dxcc_entities.excluded.push(germany);
    });
    course
}

pub fn our_call(other: &Other) -> String {
    format!("{} K1ABC FN42", other.callsign)
}

/// The rest of a QSO whose other station has sent his report: ours, his RR73, the record and our 73.
#[track_caller]
pub fn finishes(course: &mut Course, other: &Other, our_report: &str, also: &[Signal]) {
    let call = other.callsign;
    course.sends(&format!("{call} K1ABC R{our_report}"));
    course.hears_all(&with(other.says("RR73"), also));
    course.logs(call);
    course.sends(&format!("{call} K1ABC 73"));
}

/// The station chosen is called though Auto by itself would call him never or not now; else the
/// operator's choice is lost.
// Proves: TC-039-063
#[test]
fn a_station_in_its_retry_pause_and_one_without_a_rank_are_called_at_once_and_then_the_top_line() {
    const PAUSED: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const TOP_LATER: Other = Other::new("K6ABC", "CM87", 700.0);

    let folder = TestFolder::new();
    let mut course = started_without_germany(&folder);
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

    for (chosen, top) in [(PAUSED, TOP), (UNRANKED, TOP_LATER)] {
        let cq = chosen.cq("");
        course.hears_all(std::slice::from_ref(&cq));
        course.sends_nothing(1);
        assert!(!course.program.is_ranked(A, &cq.text), "{chosen:?}");
        course.hears_all(std::slice::from_ref(&cq));
        course.double_clicks(&cq.text);
        course.next_is(None);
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
    let mut course = started_without_germany(&folder);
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
    let cq = UNRANKED.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    let to_send = course.program.message_to_send(A);
    assert_eq!(to_send.as_deref(), Some(CQ), "the CQ goes on");
    course.double_clicks(&cq.text);
    course.next_is(None);
    works(&mut course, &UNRANKED, &[TOP.cq("")]);
    course.hears_all(&[TOP.cq("")]);
    works(&mut course, &TOP, &[]);
    course.sets_auto(false);
    course.ends();
}

/// Auto must not take the operator's choice back for a station that calls meanwhile.
// Proves: TC-039-063
#[test]
fn a_station_chosen_takes_the_place_of_one_that_has_not_answered_and_no_caller_displaces_him() {
    const SILENT: Other = Other::new("JA1ABC", "PM95", 1700.0);
    const CALLER: Other = Other::new("G4ABC", "IO91", 700.0);

    let folder = TestFolder::new();
    let mut course = started_without_germany(&folder);
    course.sets_auto(true);
    let cqs = [SILENT.cq(""), UNRANKED.cq("")];
    course.hears_all(&cqs);
    course.sends(&our_call(&SILENT));
    course.hears_all(&cqs);
    course.double_clicks(&UNRANKED.cq("").text);
    course.next_is(None);
    let report = course.report_for(&UNRANKED.cq("").text);
    course.sends(&our_call(&UNRANKED));

    let caller = [CALLER.calls()];
    course.hears_all(&caller);
    course.sends(&our_call(&UNRANKED));
    let answer = course.program.drop_next_station(A);
    assert!(taken(&answer), "Cancel after his call began: {answer:?}");
    course.hears_all(&caller);
    course.sends(&our_call(&UNRANKED));

    course.hears_all(&with(UNRANKED.says("-10"), &caller));
    finishes(&mut course, &UNRANKED, &report, &caller);
    course.hears_all(&caller);
    works_caller(&mut course, &CALLER, &[]);
    course.sets_auto(false);
    course.ends();
}

/// An answer counts from its decoding on. Else a double-click just after it loses an answered QSO,
/// and a caller or an earlier click takes the place of the station chosen last.
// Proves: TC-039-063
#[test]
fn a_qso_answered_just_before_the_double_clicks_is_logged_and_then_the_station_chosen_last_called()
{
    const ANSWERS: Other = Other::new("K6ABC", "CM87", 1700.0);
    /// Double-clicked first. Auto by itself calls neither him nor the one clicked once.
    const REPLACED: Other = UNRANKED;
    const CHOSEN: Other = Other::new("W9XYZ", "EN37", 1200.0);
    const CLICKED_ONCE: Other = Other::new("DL1XYZ", "JN58", 2000.0);
    const CALLER: Other = Other::new("G4ABC", "IO91", 700.0);

    let folder = TestFolder::new();
    let mut course = started_without_germany(&folder);
    course.sets_auto(true);
    let not_chosen = [REPLACED.cq(""), CLICKED_ONCE.cq("")];
    let on_the_band = with(CALLER.calls(), &not_chosen);
    let chosen_cq = CHOSEN.cq("");
    course.hears_all(&with(ANSWERS.cq(""), &with(chosen_cq.clone(), &not_chosen)));
    course.sends(&our_call(&ANSWERS));
    let to_the_first = course.report_for(&ANSWERS.cq("").text);
    let to_the_chosen = course.report_for(&chosen_cq.text);

    let answer = [ANSWERS.says("-10"), CALLER.calls()];
    course.hears_all_and_before_the_list(&answer, |course| {
        course.double_clicks(&REPLACED.cq("").text);
        course.next_is(Some(REPLACED.callsign));
        course.double_clicks(&chosen_cq.text);
        course.next_is(Some(CHOSEN.callsign));
        let answer = course.program.click(CLICKED_ONCE.callsign);
        assert!(taken(&answer), "the click: {answer:?}");
        course.next_is(Some(CHOSEN.callsign));
    });
    finishes(&mut course, &ANSWERS, &to_the_first, &on_the_band);

    course.hears_all(&on_the_band);
    course.begins(&our_call(&CHOSEN));
    course.next_is(None);
    course.transmission_ends();
    course.hears_all(&with(CHOSEN.says("-10"), &on_the_band));
    finishes(&mut course, &CHOSEN, &to_the_chosen, &on_the_band);

    course.hears_all(&on_the_band);
    works_caller(&mut course, &CALLER, &not_chosen);
    for _ in 0..2 {
        course.hears_all(&with(chosen_cq.clone(), &not_chosen));
        course.sends_nothing(1);
        course.next_is(None);
    }
    course.sets_auto(false);
    course.ends();
}

/// A station that does not hear us must not hold Auto for ever, also where the operator chose him.
// Proves: TC-039-063
#[test]
fn a_station_chosen_that_never_answers_is_left_by_the_leave_mode_and_then_the_top_line_is_called() {
    let folder = TestFolder::new();
    let mut course = started_without_germany(&folder);
    let keys = course.program.selected_strategy(A).auto_keys;
    assert_eq!(keys.leave_mode, LeaveMode::Calls);
    course.sets_auto(true);
    let cq = UNRANKED.cq("");
    course.hears_all(std::slice::from_ref(&cq));
    course.double_clicks(&cq.text);
    for _ in 0..keys.leave_calls.expect("leaveCalls") {
        course.sends(&our_call(&UNRANKED));
        course.hears_all(&[TOP.cq("")]);
    }
    works(&mut course, &TOP, std::slice::from_ref(&cq));
    course.hears_all(&[cq]);
    course.sends_nothing(1);
    course.sets_auto(false);
    course.ends();
}

/// In whose QSO the station chosen waits.
const WORKED: Other = Other::new("W9XYZ", "EN37", 1200.0);

/// Auto is on, WORKED has answered, and UNRANKED, double-clicked, waits; with it our report to
/// WORKED, the next message to go out.
#[track_caller]
fn one_waits(folder: &TestFolder) -> (Course, String) {
    let mut course = started_without_germany(folder);
    course.sets_auto(true);
    course.hears_all(&[WORKED.cq(""), UNRANKED.cq("")]);
    let report = course.report_for(&WORKED.cq("").text);
    course.sends(&our_call(&WORKED));
    course.hears_all(&[WORKED.says("-10"), UNRANKED.cq("")]);
    course.double_clicks(&UNRANKED.cq("").text);
    course.next_is(Some(UNRANKED.callsign));
    (course, report)
}

/// With Auto on, the station dropped goes on calling CQ and is not called, also not once Auto was
/// off and is on again.
#[track_caller]
fn never_called(mut course: Course) {
    for _ in 0..2 {
        assert!(course.program.auto_on(A), "Auto on");
        for _ in 0..2 {
            course.next_is(None);
            course.hears_all(&[UNRANKED.cq("")]);
            course.sends_nothing(1);
        }
        course.sets_auto(false);
        course.sets_auto(true);
    }
    course.sets_auto(false);
    course.ends();
}

/// Else the shack transmits to a station the operator had cancelled.
// Proves: TC-039-063
#[test]
fn a_station_that_waits_is_dropped_by_cancel_and_the_qso_in_progress_goes_on() {
    let folder = TestFolder::new();
    let (mut course, report) = one_waits(&folder);
    let answer = course.program.drop_next_station(A);
    assert!(taken(&answer), "Cancel: {answer:?}");
    course.next_is(None);
    finishes(&mut course, &WORKED, &report, &[UNRANKED.cq("")]);
    never_called(course);
}

/// Else Halt QSO, by which the operator wants silence, starts the next call.
// Proves: TC-039-063
#[test]
fn a_station_that_waits_is_dropped_by_halt_qso_and_auto_stays_on() {
    let folder = TestFolder::new();
    let (course, _) = one_waits(&folder);
    course.halts_qso();
    never_called(course);
}

/// Else the shack transmits after the halt to a station chosen before it.
// Proves: TC-039-063
#[test]
fn a_station_that_waits_is_dropped_by_an_emergency_halt_also_for_the_time_auto_is_on_again() {
    let folder = TestFolder::new();
    let (mut course, _) = one_waits(&folder);
    course.emergency_halt();
    assert!(!course.program.auto_on(A), "Auto off by the halt");
    course.next_is(None);
    course.sets_auto(true);
    never_called(course);
}

/// Else Auto, switched on later, calls a station chosen long before.
// Proves: TC-039-063
#[test]
fn a_station_that_waits_is_dropped_by_auto_off_and_the_qso_in_progress_goes_on() {
    let folder = TestFolder::new();
    let (mut course, report) = one_waits(&folder);
    course.sets_auto(false);
    course.next_is(None);
    finishes(&mut course, &WORKED, &report, &[UNRANKED.cq("")]);
    course.sets_auto(true);
    never_called(course);
}

/// A station that hears nothing must not transmit, and the operator's choice must not be lost by it.
// Proves: TC-039-063
#[test]
fn a_station_chosen_while_receive_is_not_ready_waits_and_is_called_once_it_is_ready() {
    let folder = TestFolder::new();
    let mut course = started_without_germany(&folder);
    course.sets_auto(true);
    let cq = UNRANKED.cq("").text;
    course.hears_all(&[UNRANKED.cq("")]);
    course.sends_nothing(1);
    course.program.audio.input_there(false);
    let within = period_ms(OperatingMode::Ft4);
    course.run_until("receive not ready", within, |p| !p.receive_ready(A));
    course.double_clicks(&cq);
    course.next_is(Some(UNRANKED.callsign));
    course.sends_nothing(2);
    course.next_is(Some(UNRANKED.callsign));

    course.program.audio.input_there(true);
    let within = 10 * period_ms(OperatingMode::Ft4);
    course.run_until("receive ready again", within, |p| p.receive_ready(A));
    let report = course.report_for(&cq);
    course.begins(&our_call(&UNRANKED));
    course.next_is(None);
    course.transmission_ends();
    course.hears_all(&[UNRANKED.says("-10")]);
    finishes(&mut course, &UNRANKED, &report, &[]);
    course.sets_auto(false);
    course.ends();
}
