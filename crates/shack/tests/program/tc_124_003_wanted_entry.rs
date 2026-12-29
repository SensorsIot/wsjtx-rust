//! TC-124-003 'The wanted entry at the end of a QSO', on the assembled program with TestFakes at the
//! OutsideThings and the test's clock.
//!
//! The entry is added while the QSO runs: after the start of its first report, which starts the
//! QSO, and before the second in which it ends. It is judged by the end of the QSO ('CL-124-02',
//! 'CL-124-03').

use wsjt_rust_settings::StationLetter::A;

use crate::common::program::{RadioSetup, Start, TestProgram, OTHER, PERIOD_MS};
use crate::common::TestFolder;

/// Station A has a QSO with OTHER; the operator adds this entry while the report of A is on the
/// air, and the QSO goes on until it is logged.
fn qso_logged_with_an_entry_added_in_it(folder: &TestFolder, pattern: &str) -> TestProgram {
    let program = TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat));
    program.qso_started(A);
    program.report_on_air(A);
    // Clearly after the second in which the QSO started, and still in the same transmission.
    program.run(PERIOD_MS / 5);
    program.wants(pattern);
    program.qso_goes_to_its_end(A);
    program.run_until("the QSO logged", |p| p.logged(A));
    program
}

// A call just worked must leave the wanted list even if it was added during the QSO.
// Proves: TC-124-003
#[test]
fn an_exact_entry_added_during_the_qso_goes_when_the_qso_is_logged() {
    let folder = TestFolder::new();
    let program = qso_logged_with_an_entry_added_in_it(&folder, OTHER);
    program.run_until("the entry off the wanted list", |p| {
        p.wanted_patterns().is_empty()
    });
}

// Working one matching call must leave the pattern available for the other wanted stations.
// Proves: TC-124-003
#[test]
fn a_pattern_added_during_the_qso_stays_when_the_qso_is_logged() {
    let folder = TestFolder::new();
    let pattern = format!("{}*", &OTHER[..2]);
    let program = qso_logged_with_an_entry_added_in_it(&folder, &pattern);
    program.run(2 * PERIOD_MS);
    assert_eq!(program.wanted_patterns(), [pattern]);
}
