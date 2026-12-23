//! TC-002-004: how true the slice audio is to the packets ('CL-008-19').

mod common;

use common::capture::{Feed, PER_MS};
use std::f64::consts::TAU;
use wsjt_rust_radiocontroller::capture_stream;

const PEAK: f64 = 0.5;
/// The signals are functions of their own, so that a Feed can name them; each is a tone of this
/// frequency at this rate.
macro_rules! tone {
    ($rate_hz:expr, $hz:expr) => {
        |frame| (PEAK * (frame as f64 * $hz / $rate_hz as f64 * TAU).sin()) as f32
    };
}

type Tone = (f64, fn(u64) -> f32);

const PASS_HZ: f64 = capture_stream::PASSBAND_HIGH_HZ as f64;
const STOP_HZ: f64 = capture_stream::STOPBAND_LOW_HZ as f64;

/// The slice audio of one second of a signal, without its first and last tenth.
#[track_caller]
fn steady(rate_hz: u32, signal: fn(u64) -> f32) -> Vec<f64> {
    let mut feed = Feed::new(rate_hz, signal);
    feed.run_ms(1000);
    let samples = feed.samples();
    let tenth = capture_stream::RATE_HZ as usize / 10;
    let steady = &samples[tenth..9 * tenth];
    steady.iter().map(|s| f64::from(*s)).collect()
}

/// The peak of the tone of `hz` in the samples, by least squares.
fn peak_of(samples: &[f64], hz: f64) -> f64 {
    let (mut ss, mut sc, mut cc, mut xs, mut xc) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (n, x) in samples.iter().enumerate() {
        let turn = n as f64 * hz / f64::from(capture_stream::RATE_HZ) * TAU;
        let (s, c) = turn.sin_cos();
        ss += s * s;
        sc += s * c;
        cc += c * c;
        xs += x * s;
        xc += x * c;
    }
    let of = ss * cc - sc * sc;
    let a = (xs * cc - xc * sc) / of;
    let b = (xc * ss - xs * sc) / of;
    a.hypot(b)
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

#[track_caller]
fn keeps(rate_hz: u32, tones: &[Tone]) {
    for (hz, signal) in tones {
        let change = db(peak_of(&steady(rate_hz, *signal), *hz) / PEAK);
        let ripple = capture_stream::PASSBAND_RIPPLE_DB;
        assert!(change.abs() <= ripple, "{hz} Hz: {change} dB");
    }
}

#[track_caller]
fn lowers(rate_hz: u32, tones: &[Tone]) {
    for (hz, signal) in tones {
        let samples = steady(rate_hz, *signal);
        let mean = samples.iter().map(|s| s * s).sum::<f64>() / samples.len() as f64;
        let change = db((2.0 * mean).sqrt() / PEAK);
        let most = -(capture_stream::STOPBAND_DB as f64);
        assert!(change <= most, "{hz} Hz: {change} dB");
    }
}

/// One loud frame in silence, in the middle of the first second.
const LOUD: u64 = 20_000;

fn click(frame: u64) -> f32 {
    if frame == LOUD {
        1.0
    } else {
        0.0
    }
}

#[track_caller]
fn puts_in_place(rate_hz: u32) {
    let mut feed = Feed::new(rate_hz, click);
    feed.run_ms(1000);
    let samples = feed.samples();
    let louder = |a: &usize, b: &usize| samples[*a].abs().total_cmp(&samples[*b].abs());
    let loudest = (0..samples.len()).max_by(louder).expect("samples");
    let place = LOUD as f64 * 1000.0 / f64::from(rate_hz) * PER_MS;
    let off = loudest as f64 - place;
    assert!(off.abs() <= 1.0, "{off} samples from its place");
}

// Proves: TC-002-004-P
#[test]
fn packets_at_48000_hz_keep_the_band_of_the_messages() {
    let tones: [Tone; 4] = [
        (200.0, tone!(48_000, 200.0)),
        (1500.0, tone!(48_000, 1500.0)),
        (3000.0, tone!(48_000, 3000.0)),
        (PASS_HZ, tone!(48_000, PASS_HZ)),
    ];
    keeps(48_000, &tones);
}

// Proves: TC-002-004-P
#[test]
fn packets_at_48000_hz_lose_what_lies_above() {
    let tones: [Tone; 5] = [
        (STOP_HZ, tone!(48_000, STOP_HZ)),
        (6000.0, tone!(48_000, 6000.0)),
        (10_500.0, tone!(48_000, 10_500.0)),
        (13_500.0, tone!(48_000, 13_500.0)),
        (22_500.0, tone!(48_000, 22_500.0)),
    ];
    lowers(48_000, &tones);
}

// Proves: TC-002-004-P
#[test]
fn a_sample_from_packets_at_48000_hz_stands_at_its_place() {
    puts_in_place(48_000);
}

// Factor: rate=hz44100
// Proves: TC-002-004-P
#[test]
fn packets_at_44100_hz_keep_the_band_of_the_messages() {
    let tones: [Tone; 4] = [
        (200.0, tone!(44_100, 200.0)),
        (1500.0, tone!(44_100, 1500.0)),
        (3000.0, tone!(44_100, 3000.0)),
        (PASS_HZ, tone!(44_100, PASS_HZ)),
    ];
    keeps(44_100, &tones);
}

// Factor: rate=hz44100
// Proves: TC-002-004-P
#[test]
fn packets_at_44100_hz_lose_what_lies_above() {
    let tones: [Tone; 5] = [
        (STOP_HZ, tone!(44_100, STOP_HZ)),
        (6000.0, tone!(44_100, 6000.0)),
        (10_500.0, tone!(44_100, 10_500.0)),
        (13_500.0, tone!(44_100, 13_500.0)),
        (21_000.0, tone!(44_100, 21_000.0)),
    ];
    lowers(44_100, &tones);
}

// Factor: rate=hz44100
// Proves: TC-002-004-P
#[test]
fn a_sample_from_packets_at_44100_hz_stands_at_its_place() {
    puts_in_place(44_100);
}

#[test]
fn the_measure_finds_the_peak_of_a_tone() {
    let tone = |n: usize| 0.3 * (n as f64 * 700.0 / 12_000.0 * TAU + 1.0).sin();
    let samples: Vec<f64> = (0..9600).map(tone).collect();
    assert!((peak_of(&samples, 700.0) - 0.3).abs() < 1e-9);
    assert!(peak_of(&samples, 900.0) < 1e-3);
}
