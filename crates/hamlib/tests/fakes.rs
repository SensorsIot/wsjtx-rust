//! The own tests of what the tests with a radio measure and judge with.

mod common;

use common::{civ, heard, real, steps};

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

/// What a wait that ran out proves, by the test's own look at the simulator.
#[test]
fn a_step_the_simulator_did_not_do_judges_nothing_and_one_it_did_fails_the_product() {
    let (asked, other) = (14_076_500.0, 14_074_000.0);
    for (what, message, judges_nothing) in [
        (
            "not turned",
            steps::dial_not_read(asked, other, false),
            true,
        ),
        ("turned", steps::dial_not_read(asked, asked, false), false),
        ("set back", steps::dial_not_read(asked, other, true), false),
        ("set", steps::dial_not_read(asked, asked, true), false),
        ("not silenced", steps::link_not_missing(true).into(), true),
        ("silent", steps::link_not_missing(false).into(), false),
        ("still silent", steps::link_not_back(false).into(), true),
        ("answers again", steps::link_not_back(true).into(), false),
    ] {
        assert_eq!(
            message.starts_with("inconclusive: "),
            judges_nothing,
            "{what}: {message}"
        );
        assert_eq!(
            message.contains("inconclusive"),
            judges_nothing,
            "{what}: {message}"
        );
    }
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

/// Without the environment the tests reach the simulator.
#[test]
fn the_port_is_the_simulators_unless_another_is_given() {
    let given = std::env::var(real::PORT_VARIABLE).ok();
    assert_eq!(real::port(), given.as_deref().unwrap_or("COM4"));
    assert_eq!(real::on_the_real_radio(), real::port() != "COM4");
}
