//! The judges of what was played (`ear`) take the right sound alone.

use std::f64::consts::TAU;

use crate::common::audio::{samples_of, vector};
use crate::common::Ft8;
use crate::ear::{is_tone, is_waveform, sound, RATE_HZ};

const TEXT: &str = "CQ HB9BLA JN47";
const SCALE: f32 = 0.15;

/// The transmission of TEXT with tone 0 at this frequency.
fn waveform(tone_zero_hz: f64) -> Vec<f32> {
    samples_of(Ft8, &vector(Ft8, TEXT).tones, tone_zero_hz)
}

/// This sound at SCALE between two silences.
fn heard(sound: &[f32]) -> Vec<f32> {
    let mut samples = vec![0.0; 10_007];
    samples.extend(sound.iter().map(|s| s * SCALE));
    samples.extend([0.0; 5000]);
    samples
}

/// The sound without `count` of its samples from this place on.
fn without(sound: &[f32], at: usize, count: usize) -> Vec<f32> {
    [&sound[..at], &sound[at + count..]].concat()
}

#[test]
fn a_sound_lies_between_its_first_and_its_last_sample() {
    assert_eq!(sound(&[0.0; 100]), None);
    assert_eq!(sound(&[0.0, 1e-9, 0.0, -0.5, 0.0]), Some((1, 3)));
}

#[test]
fn a_transmission_is_taken_whole_and_from_a_later_start() {
    let sent = waveform(1900.0);
    assert_eq!(is_waveform(&heard(&sent), &sent, SCALE), Ok(()));
    let started_late = heard(&sent[14_400..]);
    assert_eq!(is_waveform(&started_late, &sent[14_400..], SCALE), Ok(()));
    assert!(is_waveform(&started_late, &sent, SCALE).is_err());
    assert!(is_waveform(&heard(&sent), &sent[14_400..], SCALE).is_err());
}

/// One sample lost anywhere in the transmission is found, and so is one added or altered.
#[test]
fn one_sample_lost_added_or_altered_is_no_transmission() {
    let sent = waveform(1900.0);
    let wrong = |heard_of: &[f32]| is_waveform(&heard(heard_of), &sent, SCALE).is_err();
    for at in [1000, 123_457, sent.len() / 2, sent.len() - 1000] {
        assert!(wrong(&without(&sent, at, 1)), "lost at {at}");
        let twice = [&sent[..at], &sent[at - 1..]].concat();
        assert!(wrong(&twice), "twice at {at}");
        let mut altered = sent.clone();
        altered[at] += 1e-4;
        assert!(wrong(&altered), "altered at {at}");
    }
}

#[test]
fn silence_another_message_frequency_level_or_a_second_sound_is_no_transmission() {
    let sent = waveform(1900.0);
    let is = |heard: &[f32]| is_waveform(heard, &sent, SCALE);
    assert_eq!(is(&[0.0; 9000]), Err("no sound".into()));
    assert!(is(&heard(&waveform(1906.25))).is_err());
    let others = samples_of(Ft8, &vector(Ft8, "CQ K1ABC FN42").tones, 1900.0);
    assert!(is(&heard(&others)).is_err());
    let quieter: Vec<f32> = sent.iter().map(|s| s * 0.99).collect();
    assert!(is(&heard(&quieter)).is_err());
    let again = [heard(&sent), heard(&sent)].concat();
    assert!(is(&again).is_err());
}

/// Two seconds of a tone at 1600 Hz whose phase begins at 0.
fn tone(hz: f64) -> Vec<f32> {
    let turns = |n: usize| n as f64 * hz / RATE_HZ as f64;
    let samples = 0..2 * RATE_HZ;
    samples.map(|n| (turns(n) * TAU).sin() as f32).collect()
}

#[test]
fn a_steady_tone_is_taken_and_no_other_frequency_or_level() {
    for hz in [1500.0, 1600.0, 1561.8] {
        assert_eq!(is_tone(&heard(&tone(hz)), hz, SCALE), Ok(()), "{hz}");
    }
    let samples = heard(&tone(1600.0));
    for hz in [1599.0, 1601.0, 2100.0] {
        assert!(is_tone(&samples, hz, SCALE).is_err(), "{hz}");
    }
    for peak in [SCALE * 0.99, SCALE * 1.01] {
        assert!(is_tone(&samples, 1600.0, peak).is_err(), "{peak}");
    }
    assert!(is_tone(&[0.0; 9600], 1600.0, SCALE).is_err());
}

/// One sample lost is found at every phase of the tone: a period of 1600 Hz has 30 samples.
#[test]
fn a_tone_that_skips_one_sample_or_falls_silent_for_one_is_no_steady_tone() {
    let whole = tone(1600.0);
    for at in 48_000..48_030 {
        let skipped = heard(&without(&whole, at, 1));
        assert!(is_tone(&skipped, 1600.0, SCALE).is_err(), "at {at}");
    }
    for len in [1, 960] {
        let mut gap = whole.clone();
        gap[48_004..48_004 + len].fill(0.0);
        assert!(is_tone(&heard(&gap), 1600.0, SCALE).is_err(), "{len}");
    }
    let mut lower = whole;
    lower[50_000..].iter_mut().for_each(|s| *s *= 0.99);
    assert!(is_tone(&heard(&lower), 1600.0, SCALE).is_err());
}
