use super::*;
use crate::callsign_table::CallsignTable;
use crate::code::encode;
use crate::pack::pack;
use crate::waveform::{ft4_tones, ft8_tones, Keying};

const NOISE: f64 = 100.0;

/// A transmission: its text, lowest tone, start in ms from the first sample, and SNR in 2500 Hz.
type Sent<'a> = (&'a str, f64, i64, f64);

fn audio(mode: OperatingMode, samples: usize, sent: &[Sent<'_>], seed: u64) -> Vec<i16> {
    let mut state = seed;
    let mut uniform = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as f64 / (1u64 << 31) as f64
    };
    let mut audio: Vec<f64> = (0..samples)
        .map(|_| NOISE * ((0..12).map(|_| uniform()).sum::<f64>() - 6.0))
        .collect();
    for &(text, frequency_hz, start_ms, snr_db) in sent {
        let codeword = encode(
            pack(text, &CallsignTable::default())
                .expect("a text")
                .payload,
        );
        let (keying, tones, ramp) = match mode {
            OperatingMode::Ft8 => (Keying::ft8(1920), ft8_tones(&codeword).to_vec(), 0),
            OperatingMode::Ft4 => (Keying::ft4(576), ft4_tones(&codeword).to_vec(), 576),
        };
        let in_band = NOISE * NOISE * 2500.0 / 6000.0;
        let amplitude = (2.0 * in_band * crate::math::power_ratio(snr_db)).sqrt();
        let wave = keying.waveform(&tones, frequency_hz / 12_000.0);
        for (place, value) in wave.into_iter().enumerate() {
            let at = start_ms * 12 - ramp + place as i64;
            if let Some(sample) = usize::try_from(at).ok().and_then(|at| audio.get_mut(at)) {
                *sample += amplitude * f64::from(value.re);
            }
        }
    }
    audio.into_iter().map(|s| s.round() as i16).collect()
}

fn assert_near(found: Option<i64>, period_start_ms: i64, period_ms: i64) {
    let found = found.expect("a rhythm");
    let distance = (found - period_start_ms).rem_euclid(period_ms);
    let distance = distance.min(period_ms - distance);
    assert!(
        distance <= 500,
        "found {found}, the stations' {period_start_ms}"
    );
}

#[test]
fn ft8_transmissions_give_their_period_start() {
    // The stations' period starts 7.2 s after the shack time's; one transmission starts in the
    // audio and is cut off by its end, the one before is cut off by its beginning.
    let sent = [
        ("CQ K1ABC FN42", 800.0, 7200 + 500 - 400, -15.0),
        ("W9XYZ G4ABC IO91", 1300.0, 7200 + 500 + 500 - 15_000, -15.0),
    ];
    let samples = audio(OperatingMode::Ft8, 180_000, &sent, 1);
    assert_near(period_start_ms(&samples, OperatingMode::Ft8), 7200, 15_000);
    let samples = audio(OperatingMode::Ft8, 180_000, &sent[1..], 2);
    assert_near(period_start_ms(&samples, OperatingMode::Ft8), 7200, 15_000);
}

#[test]
fn an_ft4_transmission_cut_to_its_least_part_gives_its_period_start() {
    // 1300 ms of it at the end of the audio.
    let start_ms = 7500 - 1300;
    let sent = [("CQ K1ABC FN42", 1200.0, start_ms, -10.0)];
    let samples = audio(OperatingMode::Ft4, 90_000, &sent, 3);
    assert_near(
        period_start_ms(&samples, OperatingMode::Ft4),
        start_ms - 500,
        7500,
    );
}

#[test]
fn noise_and_silence_give_none() {
    for seed in 4..8 {
        let samples = audio(OperatingMode::Ft8, 180_000, &[], seed);
        assert_eq!(period_start_ms(&samples, OperatingMode::Ft8), None);
        let samples = audio(OperatingMode::Ft4, 90_000, &[], seed);
        assert_eq!(period_start_ms(&samples, OperatingMode::Ft4), None);
    }
    assert_eq!(period_start_ms(&[0; 90_000], OperatingMode::Ft8), None);
}
