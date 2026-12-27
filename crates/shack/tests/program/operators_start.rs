//! TC-010-028 on the assembled program: what the QSO and the manual selector tell the operator of a
//! start that begins nothing, and of a Hound's limit, comes to the UIs. When each of them comes is
//! proven at the QSO (TC-111-002, TC-111-016) and in the courses with Auto off (TC-010-030).

use std::sync::atomic::Ordering;

use wsjt_rust_qso::hound_limits::REPLY_PERIODS;
use wsjt_rust_qso::{StartCQ, StartRefusal};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, OperatingMode};
use wsjt_rust_ui::{ActAnswer, AnswerItem, StationAct, StationValue, StationValueName};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, CALLSIGN, OTHER, PERIOD_MS};
use crate::common::{signal, TestFolder};

/// The program with station A active under this special activity, without a QSO exchange.
fn under(folder: &TestFolder, activity: Activity) -> TestProgram {
    let program = TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat));
    assert!(taken(&program.set_special_activity(A, activity, None)));
    program.run_until("the activity in force", |p| {
        p.activity_in_force(A) == Some(activity)
    });
    program
}

fn start_cq(program: &TestProgram) -> ActAnswer {
    program.station_act(A, StationAct::StartCq(StartCQ))
}

#[track_caller]
fn assert_refused(answer: &ActAnswer, reason: StartRefusal) {
    let ActAnswer::Item(item) = answer else {
        panic!("a StartRefused: {answer:?}");
    };
    let AnswerItem::StartRefused(refused) = &**item else {
        panic!("a StartRefused: {item:?}");
    };
    assert_eq!(refused.reason, reason);
}

fn hound_limit_reached(program: &TestProgram) -> bool {
    match program.station_value(A, StationValueName::HoundLimitReached) {
        Some(StationValue::HoundLimitReached(reached)) => reached,
        other => panic!("houndLimitReached given: {other:?}"),
    }
}

/// While receive is ready the QSO would refuse the same choice with noQsoExchange.
// Proves: TC-010-028
#[test]
fn a_station_chosen_while_receive_is_not_ready_is_answered_with_that_reason() {
    let folder = TestFolder::new();
    let program = under(&folder, Activity::Rtty);
    let cq = program.hears_cq(A);
    program.audio.input_missing.store(true, Ordering::SeqCst);
    program.run_until("receive not ready", |p| {
        p.station_value(A, StationValueName::ReceiveReady)
            == Some(StationValue::ReceiveReady(false))
    });
    let answer = program.double_click(A, cq);
    assert_refused(&answer, StartRefusal::ReceiveNotReady);
    assert_eq!(program.message_to_send(A), None);
}

/// The answer goes to its own act alone: the next one, which starts a CQ, is answered as taken.
// Proves: TC-010-028
#[test]
fn a_cq_that_begins_nothing_is_answered_with_the_reason_of_the_qso_and_the_next_with_none() {
    let folder = TestFolder::new();
    let program = under(&folder, Activity::Rtty);
    assert_refused(&start_cq(&program), StartRefusal::NoQsoExchange);
    assert_eq!(program.message_to_send(A), None);
    assert!(taken(&program.set_special_activity(
        A,
        Activity::None,
        None
    )));
    program.run_until("no activity in force", |p| {
        p.activity_in_force(A) == Some(Activity::None)
    });
    let answer = start_cq(&program);
    assert!(matches!(answer, ActAnswer::Given), "{answer:?}");
    program.run_until("the CQ to send", |p| p.message_to_send(A).is_some());
}

/// The Hound starts at the Fox's report, whom OTHER plays, and hears no RR73.
// Proves: TC-010-028
#[test]
fn the_controls_are_given_the_hounds_limit_until_the_qso_has_ended() {
    let folder = TestFolder::new();
    let program = under(&folder, Activity::Hound);
    let report = format!("{CALLSIGN} {OTHER} -10");
    // The Fox transmits in the even periods.
    let next = program.period_start() + PERIOD_MS;
    let at = next + next.rem_euclid(2 * PERIOD_MS);
    // A Hound decodes up to AudioRange::houndHighHz.
    let sent = signal::signal(&report, 600.0).snr(-5.0);
    program.band.put(at, OperatingMode::Ft8, &[sent]);
    let mut fox = None;
    program.run_until("the Fox's report ranked", |p| {
        fox = p.ranked(A, &report);
        fox.is_some()
    });
    let answer = program.double_click(A, fox.expect("the ranked report"));
    assert!(matches!(answer, ActAnswer::Given), "{answer:?}");
    program.run_until("the Hound's Tx3", |p| p.message_to_send(A).is_some());
    assert!(!hound_limit_reached(&program));
    program.run((REPLY_PERIODS - 1) * PERIOD_MS);
    assert!(!hound_limit_reached(&program), "a period before the limit");
    program.run_until("the Hound's limit", hound_limit_reached);
    program.run_until("the message gone", |p| p.message_to_send(A).is_none());

    assert!(taken(&program.halt_qso(A)));
    program.run_until("the QSO ended", |p| p.other_callsign(A).is_none());
    program.run_until("no limit after it", |p| !hound_limit_reached(p));
}
