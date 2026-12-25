//! The own tests of what the tests with a radio measure with.

mod common;

use std::process::Command;

use common::real::Radio;
use common::{civ, heard, real};

#[test]
fn the_frames_of_the_tests_own_ci_v_are_right() {
    civ::frames_are_read_and_written();
}

#[test]
fn the_higher_rf_power_is_for_the_tests_of_windows_output_alone() {
    civ::the_higher_power_is_for_its_own_tests_alone();
}

#[test]
fn the_audio_endpoints_of_the_radio_are_found_by_the_name_of_its_codec() {
    heard::the_codec_is_found_by_its_name();
}

#[test]
fn a_free_frequency_is_told_from_a_used_one() {
    heard::a_free_frequency_is_told_from_a_used_one();
}

/// The edges of the bands a test may key the real radio on.
#[test]
fn a_key_is_allowed_on_10_15_20_and_40_m_alone() {
    for (low, high) in real::BANDS_HZ {
        assert!(real::keying_allowed_at(low) && real::keying_allowed_at(high));
        assert!(!real::keying_allowed_at(low - 1.0) && !real::keying_allowed_at(high + 1.0));
    }
    assert!(real::keying_allowed_at(14_074_000.0));
    assert!(!real::keying_allowed_at(3_573_000.0) && !real::keying_allowed_at(50_313_000.0));
}

/// The names `ic7300_simulator.py` and `ic7300_radio.py` of project-settings/tools/ give the ports in.
const SIMULATOR: &str = "WSJT_RUST_TEST_SIMULATOR_PORT";
const RADIO: &str = "WSJT_RUST_TEST_RADIO_PORT";

/// The variable set decides which radio it is, never the name of the port.
#[test]
fn the_one_variable_that_is_set_names_the_radio_and_its_port() {
    for port in ["COM3", "COM7"] {
        for unset in [None, Some("")] {
            let simulator = Ok(Radio::Simulator(port.into()));
            assert_eq!(real::chosen(Some(port), unset), simulator);
            let radio = Ok(Radio::Real(port.into()));
            assert_eq!(real::chosen(unset, Some(port)), radio);
        }
    }
}

#[test]
fn with_both_variables_or_neither_a_test_with_a_radio_stops_as_inconclusive() {
    let cases = [
        (Some("COM7"), Some("COM3")),
        (Some("COM7"), Some("COM7")),
        (None, None),
        (Some(""), None),
        (None, Some("")),
        (Some(""), Some("")),
    ];
    for (simulator, radio) in cases {
        let why = real::chosen(simulator, radio).expect_err("no radio is chosen");
        assert!(why.starts_with("inconclusive:"), "{why}");
        assert!(why.contains(SIMULATOR) && why.contains(RADIO), "{why}");
    }
}

/// Set in a child of this test program alone.
const CHILD: &str = "WSJT_RUST_TEST_RADIO_OF_THE_ENVIRONMENT";

/// Not a test of its own: the child of the test below. It opens no port.
#[test]
fn the_radio_of_the_environment() {
    if std::env::var_os(CHILD).is_some() {
        let safety_checks = real::on_the_real_radio();
        println!("the port {}, safety checks {safety_checks}", real::port());
    }
}

/// Each variable is read as what it is: the real radio's taken for the simulator's would turn every
/// safety check off.
#[test]
fn the_safety_checks_apply_where_the_environment_names_the_real_radio() {
    let child = |simulator: Option<&str>, radio: Option<&str>| {
        let me = std::env::current_exe().expect("this test program");
        let mut run = Command::new(me);
        run.args(["--exact", "the_radio_of_the_environment", "--nocapture"]);
        run.env(CHILD, "1").env_remove(SIMULATOR).env_remove(RADIO);
        run.envs(simulator.map(|port| (SIMULATOR, port)));
        run.envs(radio.map(|port| (RADIO, port)));
        let run = run.output().expect("the child");
        let said = [run.stdout, run.stderr].concat();
        let said = String::from_utf8_lossy(&said).into_owned();
        (run.status.success(), said)
    };
    let (passed, said) = child(Some("COM7"), None);
    assert!(
        passed && said.contains("the port COM7, safety checks false"),
        "{said}"
    );
    let (passed, said) = child(None, Some("COM7"));
    assert!(
        passed && said.contains("the port COM7, safety checks true"),
        "{said}"
    );
    for (simulator, radio) in [(Some("COM7"), Some("COM3")), (None, None)] {
        let (passed, said) = child(simulator, radio);
        assert!(!passed && said.contains("inconclusive:"), "{said}");
        assert!(!said.contains("safety checks"), "{said}");
    }
}
