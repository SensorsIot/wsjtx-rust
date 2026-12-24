//! The own tests of what the tests with the simulator and the cables measure and judge with.

mod common;

use common::cables::{blocks_of, plays_whole, tone_of};
use common::{cables, civ, real, steps};

#[test]
fn the_frames_of_the_tests_own_ci_v_are_right() {
    civ::frames_are_read_and_written();
}

#[test]
fn the_measures_of_a_tone_are_right() {
    cables::a_tone_in_silence_is_measured();
}

#[test]
fn the_flaws_of_a_recording_of_a_tone_are_found() {
    cables::the_flaws_of_a_recording_are_found();
}

const TONE_HZ: f64 = 1561.8;
const TONE_MS: usize = 3000;
const PEAK: f64 = 0.2;
/// 10 ms of the slice audio.
const MS_10: usize = 120;
/// Places in the tone: inside its judged second, and after it.
const INSIDE: usize = 6000;
const OUTSIDE: usize = 24_000;

/// `ms` of the tone in the slice audio at PEAK.
fn tone(ms: usize) -> Vec<f32> {
    let tone = tone_of(TONE_HZ, ms);
    tone.iter().step_by(4).map(|s| s * PEAK as f32).collect()
}

/// How a recording of this tone in silence is judged.
fn judged(tone: &[f32]) -> Result<(), String> {
    let mut samples = vec![0.0; 12_000];
    samples.extend(tone);
    samples.extend([0.0; 6000]);
    plays_whole(&blocks_of(&samples, &[]), PEAK, TONE_HZ, TONE_MS as f64)
}

fn missing(at: usize) -> Vec<f32> {
    let whole = tone(TONE_MS);
    [&whole[..at], &whole[at + MS_10..]].concat()
}

fn repeated(at: usize) -> Vec<f32> {
    let whole = tone(TONE_MS);
    [&whole[..at], &whole[at - MS_10..]].concat()
}

fn scaled(mut tone: Vec<f32>, part: f32) -> Vec<f32> {
    tone.iter_mut().for_each(|s| *s *= part);
    tone
}

#[test]
fn a_whole_tone_at_its_level_and_length_passes() {
    assert_eq!(judged(&tone(TONE_MS)), Ok(()));
}

#[test]
fn a_break_in_the_recording_judges_nothing_whatever_else_is_wrong() {
    for (what, recorded) in [
        ("missing inside", missing(INSIDE)),
        ("repeated inside", repeated(INSIDE)),
        ("missing outside", missing(OUTSIDE)),
        ("repeated outside", repeated(OUTSIDE)),
        ("a level too low", scaled(missing(INSIDE), 0.7)),
        ("a level far too low", scaled(missing(INSIDE), 0.36)),
    ] {
        let why = judged(&recorded).expect_err(what);
        assert!(why.starts_with("inconclusive: "), "{what}: {why}");
        assert!(why.contains("a splice of the tone"), "{what}: {why}");
    }
}

#[test]
fn a_whole_tone_at_a_wrong_level_or_length_fails_and_names_it() {
    let mut drops = tone(TONE_MS);
    drops[6000..10_800].iter_mut().for_each(|s| *s *= 0.4);
    for (what, recorded, named) in [
        ("0.7", scaled(tone(TONE_MS), 0.7), "the level of the tone"),
        ("0.36", scaled(tone(TONE_MS), 0.36), "the level of the tone"),
        ("drops to 0.4", drops, "the level of the tone"),
        (
            "80 ms too long",
            tone(TONE_MS + 80),
            "the length of the tone",
        ),
        ("silence", Vec::new(), "the length and the level"),
    ] {
        let why = judged(&recorded).expect_err(what);
        assert!(why.starts_with(named), "{what}: {why}");
        assert!(!why.contains("inconclusive"), "{what}: {why}");
        assert!(why.contains("for 0.2000"), "{what}: {why}");
    }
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
