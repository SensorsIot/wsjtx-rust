//! TC-005-001 "A message as FT8 or FT4 audio". Base run: CQ K1ABC FN42 as an FT8 message in its
//! normal form, with no other callsign in the table of hashed callsigns.
//!
//! The expected tones are those WSJT-X's ft8code and ft4sim gave (fixtures/transmit/). The base
//! runs compare the samples with the signal of ft8sim and ft4sim; the others compare them with the
//! samples receive's waveform maker gives for the expected tones.

mod common;

use common::audio::*;
use common::*;
use wsjt_rust_receive as rx;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_transmit::*;

const CQ: &str = "CQ K1ABC FN42";
const TONE_ZERO: f64 = encode_reference::TONE_ZERO_HZ;

/// What became of a text given as message to send in its period.
struct Outcome {
    /// The callsigns receive's table learned of what Transmit packed.
    learned: Vec<String>,
    /// Every call Transmit made.
    calls: Vec<Call>,
    samples: Option<Vec<f32>>,
    refusal: Option<TransmissionRefusal>,
}

impl Outcome {
    /// The content of the Message as it went on the air.
    fn sent(&self) -> Option<&str> {
        self.calls.iter().find_map(|c| match c {
            Call::Sent(message) => Some(message.content.as_str()),
            _ => None,
        })
    }
}

/// Transmit at the reference frequency takes this text through one own period.
fn transmitted_by(mut b: Bench, text: &str) -> Outcome {
    b.message(text);
    b.to(0);
    let mut calls = b.take();
    if calls.iter().any(|c| matches!(c, Call::Request(_))) {
        b.approve(0);
    }
    // What was packed before the request is the same text.
    b.to(audio_delay_ms(b.mode));
    let samples = b.waveforms().pop().map(|w| w.samples);
    if samples.is_some() {
        b.tell(|t| t.audio_started(AudioStarted));
    }
    calls.extend(b.take());
    Outcome {
        learned: learned_by_receive(&b),
        calls,
        samples,
        refusal: b.transmit.refusal(),
    }
}

/// The callsigns receive's table learned of what Transmit packed.
fn learned_by_receive(b: &Bench) -> Vec<String> {
    let mut known: Vec<String> = b
        .table()
        .hashed_callsigns
        .into_iter()
        .map(|h| h.callsign)
        .collect();
    known.sort();
    known.dedup();
    known
}

fn bench(mode: OperatingMode, tx_offset_hz: i64) -> Bench {
    let mut b = Bench::at_start(mode, Some(tx_offset_hz));
    b.tell(|t| t.slice_live_changed(true));
    b.tell(|t| t.own_parity_changed(wsjt_rust_qso::PeriodParity::Even));
    b.tell(|t| t.transmit_allowed_changed(true));
    b
}

fn transmitted(mode: OperatingMode, text: &str) -> Outcome {
    transmitted_by(bench(mode, TONE_ZERO as i64), text)
}

/// The FT8 text goes out as WSJT-X's vector of it says: with its tones and as its packed text.
#[track_caller]
fn goes_out_as_its_vector(text: &str) {
    let vector = vector(Ft8, text);
    let outcome = transmitted(Ft8, text);
    assert_eq!(outcome.sent(), Some(vector.decoded.as_str()), "{text:?}");
    let samples = outcome.samples.expect("a waveform");
    assert_same_audio(&samples, &samples_of(Ft8, &vector.tones, TONE_ZERO), text);
}

/// The samples are those of WSJT-X's simulator for the same message.
fn is_the_simulator_s_signal(mode: OperatingMode) {
    let outcome = transmitted(mode, CQ);
    assert_eq!(outcome.sent(), Some(CQ));
    let samples = outcome.samples.expect("a waveform");
    assert_eq!(samples.len() as i64, SAMPLES_PER_MS * waveform_ms(mode));
    assert_eq!(samples[0], 0.0);
    let peak = samples.iter().fold(0f32, |peak, s| peak.max(s.abs()));
    assert!((0.999..=1.0).contains(&peak), "amplitude 1: {peak}");
    let (correlation, most) = compared(&samples, &simulated(mode));
    assert!(
        correlation >= waveform_match::MIN_CORRELATION,
        "{correlation}"
    );
    assert!(most <= waveform_match::MAX_DIFFERENCE, "{most}");
}

// An FT8 contact depends on the receiving station hearing the same signal as WSJT-X sends.
// Proves: TC-005-001
#[test]
fn an_ft8_message_sounds_as_ft8sim_makes_it() {
    is_the_simulator_s_signal(Ft8);
}

// An FT4 contact depends on the correct frame length, ramps and tones reaching the other station.
// Proves: TC-005-001
#[test]
fn an_ft4_message_sounds_as_ft4sim_makes_it() {
    is_the_simulator_s_signal(Ft4);
}

// Portable calls and contest exchanges must keep their own tones so the other station decodes the
// right text.
// Proves: TC-005-001
#[test]
fn a_text_of_each_family_goes_out_with_the_tones_of_wsjtx() {
    for (family, text) in [
        ("portable", "CQ G4ABC/P IO91"),
        ("nonstandard", "PJ4/K1ABC <W9XYZ>"),
        ("fieldDay", "W9XYZ K1ABC 1A EMA"),
        ("rttyRoundup", "TU; K1ABC W9XYZ 579 WI"),
        ("euVHF", "<PA9XYZ> <G4ABC/P> 570123 IO91NP"),
    ] {
        assert_eq!(vector(Ft8, text).decoded, text, "the vector of {family}");
        goes_out_as_its_vector(text);
    }
}

// A contest exchange must preserve a nonstandard callsign so the contact goes to the right
// station.
// Proves: TC-005-001
#[test]
fn a_contest_message_of_a_nonstandard_callsign_goes_out_hashed() {
    goes_out_as_its_vector("PJ4/K1ABC W9XYZ 6A WI");
    goes_out_as_its_vector("W9XYZ K1ABC/R 579 MA");
}

/// The 12-bit hash of a callsign as the real Receive's table has it.
fn hash_12(callsign: &str) -> u32 {
    let mut b = bench(Ft8, TONE_ZERO as i64);
    b.message(&format!("<{callsign}> PJ4/K1ABC RRR"));
    b.to(0);
    b.approve(0);
    b.to(audio_delay_ms(Ft8));
    let entry = b
        .table()
        .hashed_callsigns
        .into_iter()
        .find(|h| h.hash_bits == 12 && h.callsign == callsign);
    entry.expect("receive learned the callsign").hash_value
}

/// Transmit whose table has another callsign under the 12-bit hash of W9XYZ.
fn with_the_hash_taken() -> Bench {
    let hash_value = hash_12("W9XYZ");
    let mut b = bench(Ft8, TONE_ZERO as i64);
    b.tell(|t| {
        t.hashed_callsign_table_changed(rx::HashedCallsignTable {
            hashed_callsigns: vec![rx::HashedCallsign {
                hash_bits: 12,
                hash_value,
                callsign: "DL1ABC".into(),
            }],
        })
    });
    b
}

// A collision in the callsign table must leave an unambiguous standard message intact.
// Proves: TC-005-001
#[test]
fn another_callsign_with_the_same_hash_leaves_a_standard_text_as_it_is() {
    let outcome = transmitted_by(with_the_hash_taken(), "K1ABC W9XYZ EN37");
    let samples = outcome.samples.expect("a waveform");
    let tones = vector(Ft8, "K1ABC W9XYZ EN37").tones;
    assert_same_audio(&samples, &samples_of(Ft8, &tones, TONE_ZERO), "standard");
}

// A hash that names another station must not put the wrong callsign on the air.
// Proves: TC-005-001
#[test]
fn a_hashed_callsign_whose_hash_another_one_holds_does_not_go_out_in_that_form() {
    // No other family takes the text. That it goes out without the other callsign, hash_12 shows.
    let outcome = transmitted_by(with_the_hash_taken(), "<W9XYZ> PJ4/K1ABC RRR");
    assert_eq!(outcome.refusal, Some(TransmissionRefusal::PackRefused));
    assert!(outcome.samples.is_none(), "no waveform");
    let forbidden = outcome
        .calls
        .iter()
        .find(|c| matches!(c, Call::Packed(_) | Call::Started(_) | Call::Sent(_)));
    assert_eq!(forbidden, None, "nothing to receive, nothing transmitted");
}

// An invalid offset must keep the radio silent without losing the callsign receive needs to
// recognise.
// Proves: TC-005-001
#[test]
fn an_offset_outside_the_range_is_refused_after_receive_has_learned_the_text() {
    let below = tx_offset_range::MINIMUM_HZ - 1;
    let outcome = transmitted_by(bench(Ft8, below), "CQ PJ4/K1ABC");
    let reason = Some(TransmissionRefusal::FrequencyOutOfRange);
    assert_eq!(outcome.refusal, reason);
    assert!(outcome.samples.is_none());
    assert!(outcome.learned.contains(&"PJ4/K1ABC".to_string()));
}
