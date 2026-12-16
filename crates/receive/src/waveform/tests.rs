use super::*;
use crate::callsign_table::CallsignTable;
use crate::code::encode;
use crate::pack::pack;

fn codeword() -> Codeword {
    let packed = pack("CQ K1ABC FN42", &CallsignTable::default()).expect("a text");
    encode(packed.payload)
}

/// The samples of a wav file of WSJT-X's simulators, full scale 1.
fn samples_of(wav: &[u8]) -> Vec<f32> {
    const HEADER: usize = 44;
    wav[HEADER..]
        .chunks_exact(2)
        .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32_767.0)
        .collect()
}

/// The largest part of a recording that the waveform does not explain, whatever its phase.
fn unexplained(recording: &[f32], start: usize, wave: &[Complex]) -> f32 {
    let heard = &recording[start..start + wave.len()];
    let sum = heard
        .iter()
        .zip(wave)
        .fold(Complex::ZERO, |sum, (&s, w)| sum + w.conj().scaled(s));
    let turn = sum.scaled(1.0 / sum.abs());
    let peak = recording.iter().fold(0f32, |peak, s| peak.max(s.abs()));
    heard
        .iter()
        .zip(wave)
        .map(|(&s, &w)| (s / peak - (w * turn).re).abs())
        .fold(0.0, f32::max)
}

#[test]
fn the_tones_are_those_of_ft8code() {
    let tones: String = ft8_tones(&codeword())
        .iter()
        .map(|tone| tone.to_string())
        .collect();
    assert_eq!(
        tones,
        "3140652000000001005476704606021533433140652736011047517007334745455133543140652"
    );
}

#[test]
fn the_ft8_waveform_is_the_one_of_ft8sim() {
    let wav = include_bytes!("../../../../fixtures/transmit/ft8sim-cq-k1abc-fn42-1500.wav");
    let wave = Keying::ft8(1920).waveform(&ft8_tones(&codeword()), 1500.0 / 12_000.0);
    assert_eq!(wave.len(), 151_680);
    let unexplained = unexplained(&samples_of(wav), 6000, &wave);
    // The simulator adds its phase up in single precision.
    assert!(unexplained < 2e-3, "{unexplained}");
}

#[test]
fn a_signal_is_taken_out_of_the_audio() {
    let wave = Keying::ft8(1920).waveform(&ft8_tones(&codeword()), 1500.0 / 12_000.0);
    let start = -500;
    let mut audio = vec![0f32; 180_000];
    for (place, value) in wave.iter().enumerate() {
        if let Some(index) = index(start, place) {
            audio[index] = 1000.0 * (*value * Complex::new(0.6, 0.8)).re;
        }
    }
    let power = |audio: &[f32]| audio.iter().map(|s| f64::from(s * s)).sum::<f64>();
    let before = power(&audio);
    Subtractor::ft8().subtract(&mut audio, start, &wave);
    assert!(power(&audio) < 1e-2 * before, "{}", power(&audio) / before);
}

#[test]
fn the_running_filter_is_the_filter_of_its_definition() {
    let subtractor = Subtractor::ft4();
    let input: Vec<Complex> = (0..3000)
        .map(|k| Complex::new((k * 7919 % 101) as f32 - 50.0, (k * 31 % 17) as f32))
        .collect();
    let found = subtractor.filtered(&input);
    for place in [0, 1, 699, 700, 701, 1500, 2998, 2999] {
        let mut expected = (0.0, 0.0);
        for j in -700i64..=700 {
            let weight = cos_turns(j as f64 / 2800.0).powi(2) / 700.0;
            if let Some(value) = index(place as i64 + 1 - j, 0).and_then(|i| input.get(i)) {
                expected.0 += weight * f64::from(value.re);
                expected.1 += weight * f64::from(value.im);
            }
        }
        let expected = Complex::new(expected.0 as f32, expected.1 as f32);
        assert!((found[place] - expected).abs() < 1e-4, "{place}");
    }
}
