//! TC-005-008 'The program on the simulators', on the assembled program in the PC's own time.
//!
//! A radio over CAT runs here; a FlexRadio stays outstanding until the FlexRadio's real link
//! and a FlexRadio simulator are there ('flex-waits'): a TestFake at FlexSessionSeam does not prove
//! the connection.

use crate::simulators::qso_on_the_simulators;

// The assembled program must work a contact and give the radio's port back at its end.
// Proves: TC-005-008
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator; runs in the suite shack-simulator"]
fn the_program_on_the_simulators_runs_a_qso_and_frees_the_port() {
    qso_on_the_simulators(None);
}
