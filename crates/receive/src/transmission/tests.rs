use super::*;
use crate::callsign_table::{hash_12, hash_22};
use crate::port::HashedCallsign;
use OperatingMode::{Ft4, Ft8};

const FT8_VECTORS: &str = include_str!("../../../../fixtures/transmit/ft8code-vectors.json");
const FT4_VECTORS: &str = include_str!("../../../../fixtures/transmit/ft4/ft4sim-vectors.json");

const EMPTY: HashedCallsignTable = HashedCallsignTable {
    hashed_callsigns: Vec::new(),
};

/// The values of some keys of each vector that has them all.
fn vectors<const N: usize>(file: &'static str, keys: [&str; N]) -> Vec<[&'static str; N]> {
    let vectors = file.split("\"vectors\":").nth(1).expect("the vectors");
    let value = |vector: &'static str, key: &str| {
        let start = format!("\"{key}\": \"");
        let line = vector
            .lines()
            .find_map(|line| line.trim().strip_prefix(start.as_str()))?;
        Some(line.trim_end_matches(',').trim_end_matches('"'))
    };
    vectors
        .split("\n  {")
        .skip(1)
        .filter_map(|vector| {
            let values = keys.map(|key| value(vector, key));
            values
                .iter()
                .all(Option::is_some)
                .then(|| values.map(|value| value.expect("a value")))
        })
        .collect()
}

fn digits(values: impl IntoIterator<Item = u8>) -> String {
    values.into_iter().map(|value| value.to_string()).collect()
}

fn table_of(callsigns: &[&str]) -> HashedCallsignTable {
    let mut table = CallsignTable::default();
    for callsign in callsigns {
        table.learn(callsign, "");
    }
    table.hashed_callsign_table()
}

#[test]
fn the_texts_the_bits_and_the_tones_are_those_of_wsjtx() {
    for (mode, file, key) in [
        (Ft8, FT8_VECTORS, "tones79"),
        (Ft4, FT4_VECTORS, "tones103"),
    ] {
        let vectors = vectors(file, ["message", "decoded", "bits77", key]);
        let encoded = vectors
            .iter()
            .filter(|[_, decoded, ..]| *decoded != "*** bad message ***");
        let mut number = 0;
        for [message, decoded, bits, expected] in encoded {
            let packed = pack_text(message, &EMPTY).expect(message);
            assert_eq!(packed.text, *decoded, "{message}");
            assert_eq!(digits(packed.bits.map(u8::from)), *bits, "{message}");
            assert_eq!(digits(tones(mode, &packed.bits)), *expected, "{message}");
            number += 1;
        }
        assert!(number > 90, "{number}");
    }
}

#[test]
fn a_text_that_cannot_be_encoded_is_not_packed() {
    for text in ["", " ", "CQ <PJ4/K1ABC>", "TU; K1ABC W9XYZ RR73"] {
        assert_eq!(pack_text(text, &EMPTY), None, "{text}");
    }
}

#[test]
fn the_family_is_the_one_the_text_is_packed_as() {
    let family = |text| pack_text(text, &EMPTY).map(|packed| packed.family);
    assert_eq!(family("CQ K1ABC FN42"), Some(MessageFamily::Standard));
    assert_eq!(
        family("K1ABC RR73; W9XYZ <KH1/KH7Z> -08"),
        Some(MessageFamily::Dxpedition)
    );
    assert_eq!(family("TNX BOB 73 GL"), Some(MessageFamily::FreeText));
}

#[test]
fn the_table_decides_whether_a_callsign_goes_out_hashed() {
    let text = "<W9XYZ> PJ4/K1ABC RRR";
    let known = pack_text(text, &table_of(&["W9XYZ"])).expect("packed");
    assert_eq!(known.text, text);
    assert_eq!(known.family, MessageFamily::Nonstandard);

    // Another callsign holds the hash: the text does not come back from the form with it.
    let taken = HashedCallsignTable {
        hashed_callsigns: vec![HashedCallsign {
            hash_bits: 12,
            hash_value: hash_12("W9XYZ"),
            callsign: "DL1ABC".into(),
        }],
    };
    assert_eq!(pack_text(text, &taken), None);
}

#[test]
fn a_table_made_of_its_entries_is_the_same_table() {
    let entries = table_of(&["W9XYZ", "PJ4/K1ABC", "HB9BLA"]).hashed_callsigns;
    assert_eq!(entries.len(), 9);
    let again = CallsignTable::of(&HashedCallsignTable {
        hashed_callsigns: entries.clone(),
    });
    assert_eq!(again.hashed_callsign_table().hashed_callsigns, entries);
    assert_eq!(again.shown_22(hash_22("W9XYZ")), "<W9XYZ>");
}

/// The correlation of two signals, and the largest difference once the second has the first one's
/// size and phase.
fn compared(found: &[(f64, f64)], expected: &[f64]) -> (f64, f64) {
    // The quadrature of the found signal lets it turn to the other one's initial phase.
    let product = |f: &dyn Fn(&(f64, f64)) -> f64| -> f64 {
        let pairs = found.iter().zip(expected);
        pairs.map(|(a, b)| f(a) * b).sum()
    };
    let (along, across) = (product(&|a| a.0), product(&|a| a.1));
    let size = along.hypot(across);
    let turned: Vec<f64> = found
        .iter()
        .map(|a| (a.0 * along + a.1 * across) / size)
        .collect();
    let power = |signal: &[f64]| signal.iter().map(|s| s * s).sum::<f64>();
    let peak = |signal: &[f64]| signal.iter().fold(0f64, |peak, s| peak.max(s.abs()));
    let (top, expected_top) = (peak(&turned), peak(expected));
    let pairs = turned.iter().zip(expected);
    let sum: f64 = pairs.clone().map(|(a, b)| a * b).sum();
    let most = pairs.fold(0f64, |most, (a, b)| {
        most.max((a / top - b / expected_top).abs())
    });
    (sum / (power(&turned) * power(expected)).sqrt(), most)
}

#[test]
fn the_waveform_at_48_khz_is_the_one_of_the_simulators() {
    let ft8 = include_bytes!("../../../../fixtures/transmit/ft8sim-cq-k1abc-fn42-1500.wav");
    let ft4 = include_bytes!("../../../../fixtures/transmit/ft4/ft4sim-cq-k1abc-fn42-1500.wav");
    const HEADER: usize = 44;
    for (mode, wav, start, frame_ms) in [
        (Ft8, &ft8[..], 6000, 12_640),
        (Ft4, &ft4[..], 6000 - 576, 5040),
    ] {
        let bits = pack_text("CQ K1ABC FN42", &EMPTY).expect("packed").bits;
        let tones = tones(mode, &bits);
        let wave = waveform(mode, &tones, 1500.0, 48_000);
        assert_eq!(wave.len(), 48 * frame_ms, "{mode:?}");
        assert_eq!(wave[0], 0.0);
        let peak = wave.iter().fold(0f32, |peak, s| peak.max(s.abs()));
        assert!((0.999..=1.0).contains(&peak), "{peak}");

        let counted: Vec<usize> = tones.iter().copied().map(usize::from).collect();
        let found: Vec<(f64, f64)> = Keying::transmitter(mode, 48_000)
            .waveform(&counted, 1500.0)
            .iter()
            .step_by(4)
            .map(|value| (f64::from(value.im), f64::from(value.re)))
            .collect();
        assert!(wave
            .iter()
            .step_by(4)
            .zip(&found)
            .all(|(&sample, found)| f64::from(sample) == found.0));

        let expected: Vec<f64> = wav[HEADER + 2 * start..]
            .as_chunks::<2>()
            .0
            .iter()
            .take(found.len())
            .map(|pair| f64::from(i16::from_le_bytes([pair[0], pair[1]])))
            .collect();
        let (correlation, most) = compared(&found, &expected);
        assert!(
            correlation >= 0.9999 && most <= 0.02,
            "{mode:?}: {correlation}, {most}"
        );
    }
}

#[test]
fn no_tones_make_no_samples() {
    assert!(waveform(Ft8, &[], 1500.0, 48_000).is_empty());
    assert!(waveform(Ft4, &[], 1500.0, 48_000).is_empty());
}

#[test]
#[should_panic(expected = "whole number of samples")]
fn a_rate_that_splits_a_sample_is_refused() {
    waveform(Ft4, &[0], 1500.0, 44_100);
}
