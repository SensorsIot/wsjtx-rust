//! TC-000-001 'A QSO carried on and logged', the runs of the factor wantedEntry, on the assembled
//! program with TestFakes at the OutsideThings and the test's clock.
//!
//! The entry is added while the QSO runs: after the start of its first report, which starts the
//! QSO, and before the second in which it ends. It is judged by the end of the QSO ('CL-124-02',
//! 'CL-124-03').

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{CreateEntry, SettingsCollection, WantedEntry};
use wsjt_rust_ui::{ShackAct, ShackValue, ShackValueName};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, OTHER, PERIOD_MS};
use crate::common::TestFolder;

/// The patterns of the wanted list the UIs show.
fn wanted_patterns(program: &TestProgram) -> Vec<String> {
    match program.shack_value(ShackValueName::WantedList) {
        Some(ShackValue::WantedList(entries)) => entries.into_iter().map(|e| e.pattern).collect(),
        _ => Vec::new(),
    }
}

/// Station A has a QSO with OTHER; the operator adds this entry while the report of A is on the
/// air, and the QSO goes on until it is logged.
fn qso_logged_with_an_entry_added_in_it(folder: &TestFolder, pattern: &str) -> TestProgram {
    let program = TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat));
    program.qso_started(A);
    program.run_until("our report on the air", |p| p.on_air(A));
    // Clearly after the second in which the QSO started, and still in the same transmission.
    program.run(PERIOD_MS / 5);
    let create = CreateEntry {
        collection: SettingsCollection::WantedList,
        expected_revision: program.wanted_list_revision(),
        operating_strategy: None,
        wanted: Some(WantedEntry {
            pattern: pattern.into(),
            added_utc_ms: program.clock.now(),
        }),
        frequency: None,
    };
    let answer = program.shack_act(ShackAct::CreateEntry(Box::new(create)));
    assert!(taken(&answer), "the entry added: {answer:?}");
    program.run_until("the entry on the wanted list", |p| {
        wanted_patterns(p) == [pattern]
    });
    program.qso_goes_to_its_end(A);
    program.run_until("the QSO logged", |p| p.logged(A));
    program
}

// Factor: wantedEntry=exactEntry
// Proves: TC-000-001-P
#[test]
fn an_exact_entry_added_during_the_qso_goes_when_the_qso_is_logged() {
    let folder = TestFolder::new();
    let program = qso_logged_with_an_entry_added_in_it(&folder, OTHER);
    program.run_until("the entry off the wanted list", |p| {
        wanted_patterns(p).is_empty()
    });
}

// Factor: wantedEntry=patternEntry
// Proves: TC-000-001-P
#[test]
fn a_pattern_added_during_the_qso_stays_when_the_qso_is_logged() {
    let folder = TestFolder::new();
    let pattern = format!("{}*", &OTHER[..2]);
    let program = qso_logged_with_an_entry_added_in_it(&folder, &pattern);
    program.run(2 * PERIOD_MS);
    assert_eq!(wanted_patterns(&program), [pattern]);
}
