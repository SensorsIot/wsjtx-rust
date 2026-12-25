//! TC-000-001 'A QSO carried on and logged', the base run and the runs of the factors startedBy and
//! qsoEnd, on the assembled program with TestFakes at the OutsideThings and the test's clock.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_ui::{StationAct, StationChosen};

use crate::common::program::{
    log_file, taken, RadioSetup, Start, TestProgram, CALLSIGN, GRID, OTHER, OTHER_GRID, PERIOD_MS,
};
use crate::common::{signal, TestFolder};
use crate::tc_000_001_ft4_simulator::{adif_mode, adif_records, field};
use crate::tc_009_015_emergency_halt::nothing_keyed_from;

/// Our messages of a QSO by a call, each with what OTHER says to it.
const CALLED: [(&str, &str); 2] = [(GRID, "-10"), ("R", "RR73")];

fn active(folder: &TestFolder) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat))
}

/// The QSO with OTHER is logged once in FT8, and nothing more is logged over the next two periods.
#[track_caller]
fn logged_exactly_once(program: &TestProgram) {
    program.run(2 * PERIOD_MS);
    assert_eq!(program.logged_calls(A), [OTHER], "one QSO kept");
    let text = std::fs::read_to_string(log_file(&program.data_directory)).expect("the shack log");
    let records = adif_records(&text);
    assert_eq!(records.len(), 1, "one record: {text}");
    assert_eq!(field(&records[0], "call"), Some(OTHER));
    assert_eq!(adif_mode(&records[0]).as_deref(), Some("FT8"));
}

// Proves: TC-000-001-P
#[test]
fn a_qso_the_operator_starts_with_a_station_chosen_is_logged_once() {
    let folder = TestFolder::new();
    let program = active(&folder);
    let chosen = StationChosen {
        ranked_message: program.hears_cq(A),
        cq_directive_confirmed: false,
    };
    let answer = program.station_act(A, StationAct::StationChosen(chosen));
    assert!(taken(&answer), "the station chosen: {answer:?}");
    program.worked_by_steps(A, OTHER, &CALLED);
    logged_exactly_once(&program);
}

// Proves: TC-000-001-P
// Factor: startedBy=byAuto
#[test]
fn a_qso_auto_starts_is_logged_once() {
    let folder = TestFolder::new();
    let program = active(&folder);
    assert!(taken(&program.set_auto(A, true)));
    let cq = [signal::signal(&format!("CQ {OTHER} {OTHER_GRID}"), 1200.0).snr(-5.0)];
    let ours = format!("{OTHER} {CALLSIGN}");
    let mode = program.operating_mode(A).expect("the OperatingMode");
    program.called_until("Auto's call", mode, &cq, |p, _| {
        p.message_to_send(A).is_some_and(|m| m.starts_with(&ours))
    });
    program.worked_by_steps(A, OTHER, &CALLED);
    logged_exactly_once(&program);
}

// Proves: TC-000-001-P
// Factor: qsoEnd=halted
#[test]
fn a_qso_halted_after_our_first_report_is_not_logged_and_nothing_more_is_sent() {
    let folder = TestFolder::new();
    let program = active(&folder);
    program.qso_waits_for_answer(A);
    let from = program.record.len();
    assert!(taken(&program.halt_qso(A)));
    program.run_until("no message to send", |p| p.message_to_send(A).is_none());
    nothing_keyed_from(&program, from);
    assert_eq!(program.message_to_send(A), None);
    assert_eq!(program.logged_calls(A), [""; 0], "nothing logged");
}
