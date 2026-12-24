//! The own tests of what the tests with a radio measure with.

mod common;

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
fn the_measures_of_a_tone_are_right() {
    heard::a_tone_in_silence_is_measured();
}

#[test]
fn the_flaws_of_a_recording_of_a_tone_are_found() {
    heard::the_flaws_of_a_recording_are_found();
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

/// Without the environment the tests reach the simulator.
#[test]
fn the_port_is_the_simulators_unless_another_is_given() {
    let given = std::env::var(real::PORT_VARIABLE).ok();
    assert_eq!(real::port(), given.as_deref().unwrap_or("COM4"));
    assert_eq!(real::on_the_real_radio(), real::port() != "COM4");
}
