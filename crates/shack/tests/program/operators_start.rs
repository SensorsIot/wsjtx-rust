//! TC-010-028 on the assembled program: what the QSO and the manual selector tell the operator of a
//! start that begins nothing, and of a Hound's limit, comes to the UIs. When each of them comes is
//! proven at the QSO (TC-111-002, TC-111-016) and at the manual selector (TC-010-020).

use wsjt_rust_manualselector::{HeldStartRefused, WaitingStart};
use wsjt_rust_qso::hound_limits::REPLY_PERIODS;
use wsjt_rust_qso::{StartCQ, StartRefusal};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, OperatingMode, SettingChange};
use wsjt_rust_ui::{
    ActAnswer, AnswerItem, RankedMessageRef, StationAct, StationChosen, StationValue,
    StationValueName,
};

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

/// The operator double-clicks this message in Band Activity.
fn choose(program: &TestProgram, ranked_message: RankedMessageRef) -> ActAnswer {
    let chosen = StationChosen {
        ranked_message,
        cq_directive_confirmed: false,
    };
    program.station_act(A, StationAct::StationChosen(chosen))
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

fn waiting_start(program: &TestProgram) -> Option<WaitingStart> {
    match program.station_value(A, StationValueName::WaitingStart) {
        Some(StationValue::WaitingStart(waiting)) => waiting,
        other => panic!("waitingStart given: {other:?}"),
    }
}

fn held_start_refused(program: &TestProgram) -> Option<HeldStartRefused> {
    match program.station_value(A, StationValueName::HeldStartRefused) {
        Some(StationValue::HeldStartRefused(refused)) => refused,
        other => panic!("heldStartRefused given: {other:?}"),
    }
}

/// Each answer goes to its own act alone: the next one, which starts a CQ, is answered as taken.
// Factor: told=startRefusedAtOnce
// Proves: TC-010-028-N
#[test]
fn a_start_that_begins_nothing_answers_the_operators_act_with_its_reason() {
    let folder = TestFolder::new();
    let program = under(&folder, Activity::Rtty);
    let cq = program.hears_cq(A);
    assert_refused(&choose(&program, cq), StartRefusal::NoQsoExchange);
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

/// The Hound starts at the Fox's report, whom OTHER plays, and hears no RR73. A CQ held during its
/// QSO is refused at the end of it, since a Hound calls none.
// Factor: told=houndLimitAndHeldCQ
// Proves: TC-010-028-P
#[test]
fn the_controls_are_given_the_hounds_limit_and_the_held_start_refused() {
    let folder = TestFolder::new();
    let program = under(&folder, Activity::Hound);
    assert!(taken(
        &program.save(vec![SettingChange::RepetitionLimit(10)])
    ));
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
    let answer = choose(&program, fox.expect("the ranked report"));
    assert!(matches!(answer, ActAnswer::Given), "{answer:?}");
    program.run_until("the Hound's Tx3", |p| p.message_to_send(A).is_some());
    assert!(!hound_limit_reached(&program));
    program.run((REPLY_PERIODS - 1) * PERIOD_MS);
    assert!(!hound_limit_reached(&program), "a period before the limit");
    program.run_until("the Hound's limit", hound_limit_reached);
    program.run_until("the message gone", |p| p.message_to_send(A).is_none());
    assert!(!program.repetition_limit_reached(A));

    assert_eq!(held_start_refused(&program), None);
    let answer = start_cq(&program);
    assert!(matches!(answer, ActAnswer::Given), "held: {answer:?}");
    program.run_until("the CQ held", |p| waiting_start(p).is_some());
    assert!(taken(&program.halt_qso(A)));
    let refused = HeldStartRefused {
        other_callsign: None,
        reason: StartRefusal::HoundCallsNoCq,
    };
    program.run_until("the held CQ refused", |p| held_start_refused(p).is_some());
    assert_eq!(held_start_refused(&program), Some(refused));
    assert_eq!(waiting_start(&program), None);
    assert!(!hound_limit_reached(&program), "the QSO has ended");
    assert_refused(&start_cq(&program), StartRefusal::HoundCallsNoCq);
    program.run_until("gone at the next choice", |p| {
        held_start_refused(p).is_none()
    });
}
