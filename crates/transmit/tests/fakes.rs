//! The own tests of what the tests of Transmit compare with. They prove no VerificationCase.

mod common;

use std::f64::consts::PI;

use common::audio::*;
use common::*;
use wsjt_rust_transmit::{encode_reference, waveform_match};

const CQ: &str = "CQ K1ABC FN42";

#[test]
fn the_quadrature_of_a_sine_is_a_quarter_turn_behind_it() {
    let turns = |n: usize| 2.0 * PI * 1500.0 * n as f64 / 12_000.0;
    let sine: Vec<f64> = (0..4000).map(|n| turns(n).sin()).collect();
    let across = quadrature(&sine);
    for (n, value) in across.iter().enumerate().take(3000).skip(1000) {
        assert!((value + turns(n).cos()).abs() < 2e-3, "{n}: {value}");
    }
}

#[test]
fn the_comparison_accepts_the_vector_s_waveform_and_no_other() {
    for mode in [Ft8, Ft4] {
        let of = |text, hz| samples_of(mode, &vector(mode, text).tones, hz);
        let reference = simulated(mode);
        let right = of(CQ, encode_reference::TONE_ZERO_HZ);
        assert_eq!(right.len() as i64, SAMPLES_PER_MS * waveform_ms(mode));
        let (correlation, most) = compared(&right, &reference);
        assert!(
            correlation >= waveform_match::MIN_CORRELATION,
            "{correlation}"
        );
        assert!(most <= waveform_match::MAX_DIFFERENCE, "{mode:?}: {most}");
        for wrong in [
            of(CQ, encode_reference::TONE_ZERO_HZ + 1.0),
            of("CQ HB9BLA JN47", encode_reference::TONE_ZERO_HZ),
        ] {
            let (correlation, most) = compared(&wrong, &reference);
            assert!(correlation < waveform_match::MIN_CORRELATION);
            assert!(most > waveform_match::MAX_DIFFERENCE);
        }
    }
}
