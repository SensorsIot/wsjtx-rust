//! TC-009-005 'A selection of band or OperatingMode' ('CL-008-07'), on the assembled program. The
//! runs have the radio over CAT; one more has two stations on the stand-in FlexRadio
//! ('flex-waits'), so that the other station is seen to keep everything.

use wstx_radiocontroller::BandRefusal;
use wstx_settings::OperatingMode;
use wstx_settings::StationLetter::{self, A, B};
use wstx_ui::{ActAnswer, AnswerItem, StationValue, StationValueName};

use crate::common::program::{
    kept_record, taken, RadioSetup, Start, TestProgram, DIAL_20M_FT4, DIAL_20M_FT8, PERIOD_MS,
};
use crate::common::TestFolder;

/// What runs at the station when the operator selects.
#[derive(Clone, Copy)]
enum AtSelection {
    CallingCq,
    QsoInProgress,
    OnAir,
    TuneOn,
    AutoOn,
}

fn bring_about(program: &TestProgram, letter: StationLetter, at: AtSelection) {
    match at {
        AtSelection::CallingCq => program.calls_cq(letter),
        AtSelection::QsoInProgress => program.qso_started(letter),
        AtSelection::OnAir => program.calls_cq_on_air(letter),
        AtSelection::TuneOn => {
            assert!(taken(&program.tune(letter, true)));
            program.run_until("the Tune on", |p| p.tune_on(letter));
        }
        AtSelection::AutoOn => {
            assert!(taken(&program.set_auto(letter, true)));
            program.run_until("Auto on", |p| p.auto_on(letter));
        }
    }
}

#[track_caller]
fn mode_refused(answer: &ActAnswer) {
    assert!(
        matches!(answer, ActAnswer::Item(item) if matches!(**item, AnswerItem::OperatingModeRefused(_))),
        "refused: {answer:?}"
    );
}

/// Another OperatingMode asked for while `at` runs at A: refused, nothing changes and nothing
/// halts.
fn other_mode_refused(radio: RadioSetup, at: AtSelection) -> (TestFolder, TestProgram) {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, radio));
    bring_about(&program, A, at);
    let answer = program.set_mode(A, OperatingMode::Ft4);
    mode_refused(&answer);
    program.run(PERIOD_MS / 2);
    assert_eq!(
        program.operating_mode(A),
        Some(OperatingMode::Ft8),
        "unchanged"
    );
    assert_eq!(program.halt_cause(A), None, "no halt");
    (folder, program)
}

// Proves: TC-009-005-N
// Factor: selected=otherOperatingMode
// Factor: atSelection=qsoInProgress
// Factor: autoOn=false
#[test]
fn a_qso_in_progress_refuses_another_mode() {
    // A QSO in progress has transmitted its CQ, which the model allows on a radio over CAT alone
    // ('CL-009-12' is NotStated): the radio with one station.
    let (_folder, program) = other_mode_refused(RadioSetup::Cat, AtSelection::QsoInProgress);
    assert!(
        program.message_to_send(A).is_some(),
        "the QSO stays in progress"
    );
}

// Proves: TC-009-005-N
// Factor: atSelection=callingCQ
#[test]
fn a_qso_calling_cq_refuses_another_mode_and_the_other_station_is_untouched() {
    // Two stations need the stand-in FlexRadio, which the model keys not ('CL-009-12'): A's QSO
    // is active, calling CQ, and transmits nothing.
    let (_folder, program) = other_mode_refused(RadioSetup::Flex(2), AtSelection::CallingCq);
    assert_eq!(program.operating_mode(B), Some(OperatingMode::Ft8));
    assert_eq!(program.halt_cause(B), None);
    assert!(program.slice_live(B));
    let changed_at_b = program
        .station_values(B, StationValueName::OperatingMode)
        .into_iter()
        .any(|v| v != StationValue::OperatingMode(OperatingMode::Ft8));
    assert!(!changed_at_b, "nothing changes at the other station");
}

// Proves: TC-009-005-N
// Factor: atSelection=callingCQ
#[test]
fn calling_cq_refuses_another_mode() {
    other_mode_refused(RadioSetup::Cat, AtSelection::CallingCq);
}

// Proves: TC-009-005-N
// Factor: atSelection=onAir
#[test]
fn on_the_air_refuses_another_mode() {
    let (_folder, program) = other_mode_refused(RadioSetup::Cat, AtSelection::OnAir);
    assert!(program.on_air(A), "the transmission runs on");
}

// Proves: TC-009-005-N
// Factor: atSelection=tuneOn
#[test]
fn the_tune_refuses_another_mode() {
    let (_folder, program) = other_mode_refused(RadioSetup::Cat, AtSelection::TuneOn);
    assert!(program.tune_on(A), "the Tune runs on");
}

// Proves: TC-009-005-N
// Factor: autoOn=true
#[test]
fn auto_on_refuses_another_mode() {
    let (_folder, program) = other_mode_refused(RadioSetup::Cat, AtSelection::AutoOn);
    assert!(program.auto_on(A), "Auto stays on");
}

// Proves: TC-009-005-P
// Factor: atSelection=noQSO
#[test]
fn without_a_qso_another_mode_is_taken_at_once() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    program.run_until("the dial on 20 m FT8", |p| {
        p.cat.get(|c| c.dial_hz) == DIAL_20M_FT8
    });
    assert_eq!(program.set_mode(A, OperatingMode::Ft4), ActAnswer::Given);
    program.run_until("FT4", |p| p.operating_mode(A) == Some(OperatingMode::Ft4));
    program.run_until("the dial at FT4's working frequency", |p| {
        p.cat.get(|c| c.dial_hz) == DIAL_20M_FT4
    });
    assert_eq!(program.halt_cause(A), None);
    program.run_until("the record kept", |p| {
        kept_record(&p.program_directory, "A")
            .is_some_and(|r| r.operating_mode == OperatingMode::Ft4)
    });
}

// Proves: TC-009-005-P
// Factor: selected=sameOperatingMode
#[test]
fn the_same_mode_changes_nothing() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    let before = program
        .station_values(A, StationValueName::OperatingMode)
        .len();
    let _answer = program.set_mode(A, OperatingMode::Ft8);
    program.run(PERIOD_MS);
    let values = program.station_values(A, StationValueName::OperatingMode);
    assert!(
        values[before..]
            .iter()
            .all(|v| *v == StationValue::OperatingMode(OperatingMode::Ft8)),
        "{values:?}"
    );
    assert_eq!(program.cat.get(|c| c.dial_hz), DIAL_20M_FT8);
    assert_eq!(
        kept_record(&program.program_directory, "A"),
        None,
        "no change kept"
    );
}

// Proves: TC-009-005-N
// Factor: selected=band
#[test]
fn a_qso_in_progress_refuses_another_band() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    program.qso_started(A);
    let _answer = program.choose_band(A, "40m");
    program.run_until("the band refused", |p| {
        matches!(
            p.station_value(A, StationValueName::BandRefusal),
            Some(StationValue::BandRefusal(Some(
                BandRefusal::QsoActive | BandRefusal::OnAir
            )))
        )
    });
    program.run(PERIOD_MS / 2);
    assert_eq!(program.band_of(A).as_deref(), Some("20m"), "unchanged");
    assert_eq!(program.cat.get(|c| c.dial_hz), DIAL_20M_FT8);
    assert_eq!(program.halt_cause(A), None, "no halt");
}
