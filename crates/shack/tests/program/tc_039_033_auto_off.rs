//! TC-039-033 'Every cause of Auto off, with what the QSO gets' ('CL-081-01'), on the assembled
//! program with the radio over CAT.

use wsjt_rust_qso::RepetitionCount;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, SettingChange, ShackSettings};
use wsjt_rust_ui::{OffReason, StationValue, StationValueName};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, CALLSIGN, OTHER, PERIOD_MS};
use crate::common::{signal, TestFolder};

fn active(folder: &TestFolder) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat))
}

fn off_reason(program: &TestProgram) -> Option<OffReason> {
    match program.station_value(A, StationValueName::OffReason) {
        Some(StationValue::OffReason(reason)) => reason,
        other => panic!("offReason shown: {other:?}"),
    }
}

fn auto_on(program: &TestProgram) {
    assert!(taken(&program.set_auto(A, true)));
    program.run_until("Auto on", |p| p.auto_on(A));
}

#[track_caller]
fn switched_off_by(program: &TestProgram, reason: OffReason) {
    program.run_until("Auto off", |p| !p.auto_on(A));
    // The station shows autoOn and then offReason, each a change of its own, and an emergency halt
    // is answered before the station takes it: a read may come between the two. The reason was
    // absent while Auto was on, so the first one shown is that of this off.
    program.run_until("the reason of the off", |p| off_reason(p).is_some());
    assert_eq!(off_reason(program), Some(reason));
}

// Proves: TC-039-033-P
// Factor: offCause=bySetAutoOff
// Factor: holding=notStartedQSO
// Factor: autoSwitchOn=fromOff
#[test]
fn the_operators_off_halts_a_qso_not_started() {
    let folder = TestFolder::new();
    let program = active(&folder);
    assert!(!program.auto_on(A), "off at the start");
    assert_eq!(off_reason(&program), None, "absent before the first off");
    program.calls_cq(A);
    auto_on(&program);
    assert!(taken(&program.set_auto(A, false)));
    switched_off_by(&program, OffReason::OffByOperator);
    program.run_until("the CQ halted", |p| p.message_to_send(A).is_none());
    program.run(2 * PERIOD_MS);
    assert!(!program.on_air(A), "nothing sent after the halt");
}

// Proves: TC-039-033-P
// Factor: offCause=byEmergencyHalt
#[test]
fn an_emergency_halt_switches_auto_off() {
    let folder = TestFolder::new();
    let program = active(&folder);
    program.calls_cq(A);
    auto_on(&program);
    assert!(taken(&program.emergency_halt()));
    switched_off_by(&program, OffReason::OffByEmergencyHalt);
    program.run_until("the QSO ended by the halt", |p| {
        p.message_to_send(A).is_none()
    });
}

// Proves: TC-039-033-P
// Factor: holding=noQSO
#[test]
fn the_off_without_a_qso_does_nothing_more() {
    let folder = TestFolder::new();
    let program = active(&folder);
    auto_on(&program);
    assert!(taken(&program.set_auto(A, false)));
    switched_off_by(&program, OffReason::OffByOperator);
    program.run(2 * PERIOD_MS);
    assert_eq!(program.message_to_send(A), None);
    assert!(!program.on_air(A));
    assert_eq!(program.halt_cause(A), None, "no halt");
}

// Proves: TC-039-033-P
// Factor: holding=startedQSO
#[test]
fn a_started_qso_runs_on_after_the_off() {
    let folder = TestFolder::new();
    let program = active(&folder);
    program.qso_started(A);
    auto_on(&program);
    assert!(taken(&program.set_auto(A, false)));
    switched_off_by(&program, OffReason::OffByOperator);
    program.run(PERIOD_MS);
    let ours = format!("{OTHER} {CALLSIGN}");
    let message = program.message_to_send(A);
    assert!(
        message.as_deref().is_some_and(|m| m.starts_with(&ours)),
        "the QSO runs on: {message:?}"
    );
}

/// The connection qsoHalt in the assembled program: the station passes otherCallsign, busyWith,
/// repetitionCount and repetitionLimitReached from its QSO to its controls as they change. What
/// each of them says is proven at the QSO (TC-008-001, TC-010-014), so this test has no TestTag.
#[test]
fn the_controls_are_given_the_count_the_limit_and_whom_he_works() {
    let folder = TestFolder::new();
    let program = active(&folder);
    let count = |transmissions| {
        Some(RepetitionCount {
            transmissions,
            limit: ShackSettings::REPETITION_LIMIT,
        })
    };
    let assert_no_qso = |when: &str| {
        assert_eq!(program.other_callsign(A), None, "{when}");
        assert_eq!(program.busy_with(A), None, "{when}");
        assert_eq!(program.repetition_count(A), None, "{when}");
        assert!(!program.repetition_limit_reached(A), "{when}");
    };
    assert_no_qso("before a QSO");
    program.qso_started(A);
    program.run_until("his callsign", |p| {
        p.other_callsign(A).as_deref() == Some(OTHER)
    });
    assert_eq!(program.repetition_count(A), count(0));
    assert_eq!(program.busy_with(A), None);
    program.run_until("our report counted", |p| p.repetition_count(A) == count(1));
    // In his next period he sends a report to another station.
    let his_period = program.period_start() + PERIOD_MS;
    let report = signal::signal(&format!("DL1XYZ {OTHER} -10"), 1200.0);
    program
        .band
        .put(his_period, OperatingMode::Ft8, &[report.snr(-5.0)]);
    program.run_until("whom he works", |p| {
        p.busy_with(A).as_deref() == Some("DL1XYZ")
    });
    assert_eq!(program.other_callsign(A).as_deref(), Some(OTHER));
    assert!(!program.repetition_limit_reached(A));
    let lowered = program.save(vec![SettingChange::RepetitionLimit(1)]);
    assert!(taken(&lowered), "the limit lowered: {lowered:?}");
    program.run_until("the limit reached", |p| p.repetition_limit_reached(A));
    program.run_until("the message gone", |p| {
        p.message_to_send(A).is_none() && p.repetition_count(A).is_none()
    });
    assert!(taken(&program.halt_qso(A)));
    program.run_until("the QSO ended", |p| p.other_callsign(A).is_none());
    program.run(PERIOD_MS);
    assert_no_qso("after the QSO");
}

// Proves: TC-039-033-P
// Factor: autoSwitchOn=whileOn
#[test]
fn auto_on_while_on_changes_nothing() {
    let folder = TestFolder::new();
    let program = active(&folder);
    auto_on(&program);
    let before = program.station_values(A, StationValueName::AutoOn).len();
    assert!(taken(&program.set_auto(A, true)));
    program.run(PERIOD_MS);
    assert!(program.auto_on(A));
    let after = program.station_values(A, StationValueName::AutoOn);
    assert!(
        after[before..]
            .iter()
            .all(|v| *v == StationValue::AutoOn(true)),
        "no change: {after:?}"
    );
    assert_eq!(off_reason(&program), None);
}
