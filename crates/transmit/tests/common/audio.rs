//! WSJT-X's own vectors and signals in fixtures/transmit/, and the comparison of a waveform with
//! them (WsjtRustTransmit::EncodeReference, WaveformMatch). fakes.rs tests the comparison.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::path::Path;

use wsjt_rust_receive as rx;
use wsjt_rust_settings::OperatingMode::{self, Ft4, Ft8};

use super::{of_receive, waveform_ms};

/// A file of fixtures/transmit/.
fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/transmit")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("inconclusive: {}: {e}", path.display()))
}

/// What WSJT-X's program gave for a text: the text as decoded and the tones.
pub struct Vector {
    pub decoded: String,
    pub tones: Vec<u8>,
}

/// The vector of this text in WSJT-X's vector file of the mode.
pub fn vector(mode: OperatingMode, text: &str) -> Vector {
    let (file, tones) = match mode {
        Ft8 => ("ft8code-vectors.json", "tones79"),
        Ft4 => ("ft4/ft4sim-vectors.json", "tones103"),
    };
    let content = String::from_utf8(fixture(file)).expect("a text file");
    let (_, list) = content.split_once("\"vectors\": [").expect("the vectors");
    let mut values = HashMap::new();
    for line in list.lines() {
        let line = line.trim().trim_end_matches(',');
        if line == "}" {
            if values.get("message") == Some(&text) && values.contains_key(tones) {
                return Vector {
                    decoded: values["decoded"].into(),
                    tones: values[tones].bytes().map(|b| b - b'0').collect(),
                };
            }
            values.clear();
        } else if let Some((name, value)) = line.split_once(": ") {
            values.insert(name.trim_matches('"'), value.trim_matches('"'));
        }
    }
    panic!("inconclusive: {file} has no vector of {text:?}");
}

/// The samples at 48 kHz of these tones with tone 0 at this frequency, by receive's waveform
/// maker, which its own tests compare with ft8sim and ft4sim.
pub fn samples_of(mode: OperatingMode, tones: &[u8], tone_zero_hz: f64) -> Vec<f32> {
    rx::waveform(of_receive(mode), tones, tone_zero_hz, 48_000)
}

/// Whether two waveforms are the same transmission: the same length, and no sample farther apart
/// than single precision explains.
#[track_caller]
pub fn assert_same_audio(found: &[f32], expected: &[f32], what: &str) {
    assert_eq!(found.len(), expected.len(), "{what}: the count of samples");
    let pairs = found.iter().zip(expected);
    let most = pairs.fold(0f32, |most, (a, b)| most.max((a - b).abs()));
    assert!(most < 1e-3, "{what}: a sample differs by {most}");
}

/// The noise-free output of ft8sim or ft4sim for CQ K1ABC FN42 with tone 0 at 1500 Hz, at 12 kHz
/// from the first sample of the transmission to its last.
pub fn simulated(mode: OperatingMode) -> Vec<f64> {
    const HEADER_BYTES: usize = 44;
    // A transmission starts 0.5 s after the period start, in FT4 one ramp symbol earlier
    // (docs/sysml/shared/Protocol.md 2.8).
    let (file, first) = match mode {
        Ft8 => ("ft8sim-cq-k1abc-fn42-1500.wav", 6000),
        Ft4 => ("ft4/ft4sim-cq-k1abc-fn42-1500.wav", 6000 - 576),
    };
    fixture(file)[HEADER_BYTES + 2 * first..]
        .as_chunks::<2>()
        .0
        .iter()
        .take(12 * waveform_ms(mode) as usize)
        .map(|b| f64::from(i16::from_le_bytes([b[0], b[1]])))
        .collect()
}

/// The quadrature of a signal between 1 kHz and 5 kHz sampled at 12 kHz: the windowed Hilbert
/// transform.
pub fn quadrature(signal: &[f64]) -> Vec<f64> {
    const HALF: i64 = 151;
    let taps: Vec<(i64, f64)> = (-HALF..=HALF)
        .filter(|n| n % 2 != 0)
        .map(|n| {
            let window = 0.54 + 0.46 * (PI * n as f64 / HALF as f64).cos();
            (n, 2.0 / (PI * n as f64) * window)
        })
        .collect();
    let at = |k: i64| usize::try_from(k).ok().and_then(|k| signal.get(k));
    (0..signal.len() as i64)
        .map(|k| {
            let terms = taps.iter().filter_map(|(n, tap)| Some(tap * at(k - n)?));
            terms.sum()
        })
        .collect()
}

/// The correlation of a waveform at 48 kHz, its samples 0, 4, 8 and so on, with a signal at
/// 12 kHz, and their largest difference, both scaled to the same peak and turned to the same
/// initial phase.
pub fn compared(waveform: &[f32], expected: &[f64]) -> (f64, f64) {
    let found: Vec<f64> = waveform.iter().step_by(4).map(|s| f64::from(*s)).collect();
    assert_eq!(found.len(), expected.len(), "the count of samples");
    let across = quadrature(&found);
    let product = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let (cos, sin) = (product(&found, expected), product(&across, expected));
    let size = cos.hypot(sin);
    let turned: Vec<f64> = found
        .iter()
        .zip(&across)
        .map(|(a, b)| (a * cos + b * sin) / size)
        .collect();
    let peak = |s: &[f64]| s.iter().fold(0f64, |peak, x| peak.max(x.abs()));
    let (top, expected_top) = (peak(&turned), peak(expected));
    let pairs = turned.iter().zip(expected);
    let most = pairs.fold(0f64, |most, (a, b)| {
        most.max((a / top - b / expected_top).abs())
    });
    let powers = product(&turned, &turned) * product(expected, expected);
    (product(&turned, expected) / powers.sqrt(), most)
}
