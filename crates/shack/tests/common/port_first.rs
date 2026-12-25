//! The order in a test on the simulators: it judges its serial port before it joins the band's
//! sound, opens a port or starts a program or a driver. Such a test calls CQ or installs the
//! program, so it never runs where the real IC-7300's port is named.

use std::process::Command;

use super::band_sound::ADDRESS_VARIABLE;

/// The names `ic7300_simulator.py` and `ic7300_radio.py` of project-settings/tools/ give the ports in.
const SIMULATOR: &str = "WSJT_RUST_TEST_SIMULATOR_PORT";
const RADIO: &str = "WSJT_RUST_TEST_RADIO_PORT";
/// A port that exists on no PC.
const NO_PORT: &str = "COM-OF-NO-PC";

/// Runs the ignored test of this name in a child of this test program, with the real radio's port
/// named, and neither the simulator's nor the band's sound. It must fail for the port: a test that
/// joined the sound first would fail for the sound.
#[track_caller]
pub fn judges_its_port_first(test: &str) {
    let me = std::env::current_exe().expect("this test program");
    let run = Command::new(me)
        .args(["--exact", test, "--ignored", "--test-threads=1"])
        .env(RADIO, NO_PORT)
        .env_remove(SIMULATOR)
        .env_remove(ADDRESS_VARIABLE)
        .output()
        .expect("the child");
    let said = [run.stdout, run.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(said.contains("0 passed; 1 failed"), "{test}: {said}");
    let why = said.lines().find(|line| line.starts_with("inconclusive:"));
    let why = why.unwrap_or_else(|| panic!("{test} is not inconclusive: {said}"));
    assert!(why.contains(SIMULATOR) && why.contains(RADIO), "{why}");
    assert!(!said.contains(ADDRESS_VARIABLE), "the sound first: {said}");
}
