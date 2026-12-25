//! Each test of this program on the simulators judges its serial port before all else, so that its CQ
//! never reaches the real IC-7300. No simulator is needed: the child stops at the port.

use crate::common::port_first::judges_its_port_first;

#[test]
fn the_qso_on_the_simulators_judges_its_port_before_the_sound() {
    judges_its_port_first(
        "tc_005_008_simulator::the_program_on_the_simulators_runs_a_qso_and_frees_the_port",
    );
}

#[test]
fn the_ft4_qso_on_the_simulators_judges_its_port_before_the_sound() {
    judges_its_port_first(
        "tc_000_001_ft4_simulator::\
         an_ft4_qso_started_on_the_simulators_is_carried_on_and_in_the_shack_log",
    );
}
