//! The helpers of these tests read right what they are given.

use std::f64::consts::TAU;

use wstx_radiocontroller::{NativeFormat, SampleEncoding};

use crate::common::audio::{samples_of, vector};
use crate::common::Ft8;
use crate::ear::{first_channel, share_at, sound, symbols_heard, RATE_HZ};

const TEXT: &str = "CQ HB9BLA JN47";

fn on_the_cable(tone_zero_hz: f64) -> (Vec<f32>, Vec<u8>) {
    let tones = vector(Ft8, TEXT).tones;
    let mut samples = vec![0.0; 10_007];
    let sent = samples_of(Ft8, &tones, tone_zero_hz);
    samples.extend(sent.iter().map(|s| s * 0.1));
    samples.extend([0.0; 5000]);
    (samples, tones)
}

#[test]
fn a_transmission_is_read_symbol_by_symbol_at_its_frequency_alone() {
    let (samples, tones) = on_the_cable(1900.0);
    assert_eq!(symbols_heard(&samples, &tones, 1900.0), 79);
    assert!(symbols_heard(&samples, &tones, 1906.25) < 20);
    assert!(symbols_heard(&samples, &tones, 2400.0) < 20);
    let mut others = tones;
    others.reverse();
    assert!(symbols_heard(&samples, &others, 1900.0) < 40);
}

#[test]
fn a_tone_alone_has_all_the_power_and_silence_is_no_sound() {
    let tone = |hz: f64| move |n: usize| (n as f64 * hz / RATE_HZ as f64 * TAU).sin() as f32;
    let samples: Vec<f32> = (0..4800).map(tone(1600.0)).collect();
    assert!(share_at(&samples, 1600.0) > 0.99);
    assert!(share_at(&samples, 1620.0) < 0.1);
    assert_eq!(sound(&[0.0; 100]), None);
    assert_eq!(sound(&[0.0, 0.5, 0.0, 0.5, 0.0]), Some((1, 3)));
}

#[test]
fn the_first_channel_is_read_in_both_encodings() {
    let mut format = NativeFormat {
        rate_hz: 48_000,
        channels: 2,
        encoding: SampleEncoding::Float32,
    };
    let data: Vec<u8> = [0.5f32, -1.0, 0.25, 1.0]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    assert_eq!(first_channel(format, &data), [0.5, 0.25]);
    format.encoding = SampleEncoding::Pcm16;
    let data: Vec<u8> = [16_384i16, 0, -32_768, 0]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    assert_eq!(first_channel(format, &data), [0.5, -1.0]);
}
