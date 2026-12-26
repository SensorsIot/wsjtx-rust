use super::*;
use crate::callsign_table::CallsignTable;
use crate::code::encode;
use crate::ft4::SCRAMBLING;
use crate::pack::pack;
use crate::payload::Payload;

fn codeword() -> Codeword {
    let packed = pack("CQ K1ABC FN42", &CallsignTable::default()).expect("a text");
    encode(packed.payload)
}

/// The samples of a wav file of WSJT-X's simulators.
fn samples_of(wav: &[u8]) -> Vec<i16> {
    const HEADER: usize = 44;
    wav[HEADER..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect()
}

/// The samples the simulators write of a part of a waveform, its peak at full scale.
fn written(part: impl Iterator<Item = f32>) -> Vec<i16> {
    let part: Vec<f32> = part.collect();
    let peak = part.iter().fold(0f32, |peak, s| peak.max(s.abs()));
    let scale = 32_766.9 / peak;
    part.iter().map(|s| (scale * s).round() as i16).collect()
}

/// The samples that differ, and the largest difference.
fn differences(found: &[i16], expected: &[i16]) -> (usize, i32) {
    let pairs = found.iter().zip(expected);
    let differences = pairs.map(|(&a, &b)| (i32::from(a) - i32::from(b)).abs());
    differences
        .filter(|&d| d > 0)
        .fold((0, 0), |(number, most), d| (number + 1, most.max(d)))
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
    let wave = Keying::ft8(1920).waveform(&ft8_tones(&codeword()), 1500.0);
    assert_eq!(wave.len(), 151_680);
    let found = written(wave.iter().map(|value| value.im));
    // The C library's error function rounds some values of the pulse the other way, which moves
    // a few samples by one entry of the table: 4 at full scale.
    let (number, most) = differences(&found, &samples_of(wav)[6000..]);
    assert!(number < wave.len() / 50 && most <= 4, "{number}, {most}");
}

#[test]
fn the_ft4_waveform_is_the_one_of_ft4sim() {
    let wav = include_bytes!("../../../../fixtures/transmit/ft4/ft4sim-cq-k1abc-fn42-1500.wav");
    let packed = pack("CQ K1ABC FN42", &CallsignTable::default()).expect("a text");
    let scrambled = Payload(packed.payload.0 ^ SCRAMBLING.0);
    let wave = Keying::ft4(576).waveform(&ft4_tones(&encode(scrambled)), 1500.0);
    assert_eq!(wave.len(), 105 * 576);
    let found = written(wave.iter().map(|value| value.re));
    // As in FT8, but without a table.
    let (number, most) = differences(&found, &samples_of(wav)[6000 - 576..]);
    assert!(number < wave.len() / 20 && most <= 1, "{number}, {most}");
}

#[test]
fn a_signal_is_taken_out_of_the_audio() {
    let wave = Keying::ft8(1920).waveform(&ft8_tones(&codeword()), 1500.0);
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
