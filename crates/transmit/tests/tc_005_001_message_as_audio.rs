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
    packed: Vec<String>,
    /// The content of the Message as it went on the air.
    sent: Option<String>,
    samples: Option<Vec<f32>>,
    refusal: Option<TransmissionRefusal>,
}

/// Transmit at toneZeroHz takes this text through one own period.
fn transmitted_by(mut b: Bench, text: &str) -> Outcome {
    b.message(text);
    b.to(0);
    if b.take().iter().any(|c| matches!(c, Call::Request(_))) {
        b.approve(0);
    }
    // What was packed before the request is the same text.
    b.to(audio_delay_ms(b.mode));
    let samples = b.waveforms().pop().map(|w| w.samples);
    if samples.is_some() {
        b.tell(|t| t.audio_started(AudioStarted));
    }
    let calls = b.take();
    Outcome {
        packed: packed_of(&b),
        sent: calls.into_iter().find_map(|c| match c {
            Call::Sent(message) => Some(message.content),
            _ => None,
        }),
        samples,
        refusal: b.transmit.refusal(),
    }
}

/// The callsigns receive's table learned of what Transmit packed.
fn packed_of(b: &Bench) -> Vec<String> {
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

/// The text goes out with these tones and as this packed text.
#[track_caller]
fn goes_out(mode: OperatingMode, text: &str, packed: &str, tones: &[u8]) {
    let outcome = transmitted(mode, text);
    assert_eq!(outcome.sent.as_deref(), Some(packed), "{text:?}");
    let samples = outcome.samples.expect("a waveform");
    assert_same_audio(&samples, &samples_of(mode, tones, TONE_ZERO), text);
}

/// The text goes out as WSJT-X's vector of it says.
#[track_caller]
fn goes_out_as_its_vector(mode: OperatingMode, text: &str) {
    let vector = vector(mode, text);
    goes_out(mode, text, &vector.decoded, &vector.tones);
}

/// The text is refused with packRefused, and nothing of it reaches receive or the radio.
#[track_caller]
fn is_refused(text: &str) {
    for mode in [Ft8, Ft4] {
        let outcome = transmitted(mode, text);
        let reason = Some(TransmissionRefusal::PackRefused);
        assert_eq!(outcome.refusal, reason, "{mode:?} {text:?}");
        assert!(outcome.samples.is_none() && outcome.sent.is_none());
        assert_eq!(outcome.packed, [""; 0], "receive learns nothing");
    }
}

/// The samples are those of WSJT-X's simulator for the same message.
fn is_the_simulator_s_signal(mode: OperatingMode) {
    let outcome = transmitted(mode, CQ);
    assert_eq!(outcome.sent.as_deref(), Some(CQ));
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

// Proves: TC-005-001-P
#[test]
fn an_ft8_message_sounds_as_ft8sim_makes_it() {
    is_the_simulator_s_signal(Ft8);
}

// Factor: stationOperatingMode=ft4
// Proves: TC-005-001-P
#[test]
fn an_ft4_message_sounds_as_ft4sim_makes_it() {
    is_the_simulator_s_signal(Ft4);
}

// Factor: transmittedFamily=portableText
// Factor: transmittedFamily=nonstandardText
// Factor: transmittedFamily=freeTextText
// Factor: transmittedFamily=telemetryText
// Factor: transmittedFamily=fieldDayText
// Factor: transmittedFamily=rttyRoundupText
// Factor: transmittedFamily=euVHFText
// Factor: transmittedFamily=wsprText
// Proves: TC-005-001-P
#[test]
fn a_text_of_each_family_goes_out_with_the_tones_of_wsjtx() {
    for (family, text) in [
        ("portable", "CQ G4ABC/P IO91"),
        ("nonstandard", "PJ4/K1ABC <W9XYZ>"),
        ("freeText", "TNX BOB 73 GL"),
        ("telemetry", "123456789ABCDEF012"),
        ("fieldDay", "W9XYZ K1ABC 1A EMA"),
        ("rttyRoundup", "TU; K1ABC W9XYZ 579 WI"),
        ("euVHF", "<PA9XYZ> <G4ABC/P> 570123 IO91NP"),
        ("wspr", "K1ABC FN42 37"),
    ] {
        assert_eq!(vector(Ft8, text).decoded, text, "the vector of {family}");
        goes_out_as_its_vector(Ft8, text);
    }
}

// Factor: transmittedFamily=shortTelemetry
// Proves: TC-005-001-P
#[test]
fn a_short_telemetry_word_goes_out_as_wsjtx_fills_it_up() {
    goes_out_as_its_vector(Ft8, "CAFE");
}

// Factor: transmittedFamily=contestNonstandard
// Proves: TC-005-001-P
#[test]
fn a_contest_message_of_a_nonstandard_callsign_goes_out_hashed() {
    goes_out_as_its_vector(Ft8, "PJ4/K1ABC W9XYZ 6A WI");
    goes_out_as_its_vector(Ft8, "W9XYZ K1ABC/R 579 MA");
}

// Factor: transmittedFamily=nextFamily
// Proves: TC-005-001-P
#[test]
fn a_text_whose_first_form_does_not_fit_goes_out_in_the_next_family() {
    // Neither Field Day class G nor 33 transmitters: the text goes out as free text.
    goes_out_as_its_vector(Ft8, "K1ABC W9XYZ 6G WI");
    goes_out_as_its_vector(Ft8, "K1ABC W9XYZ 33A WI");
}

// Factor: transmittedFamily=emptyText
// Proves: TC-005-001-N
#[test]
fn a_text_of_which_nothing_is_left_is_refused() {
    is_refused("");
    is_refused("  \0 ");
}

// Factor: transmittedFamily=textTooLong
// Proves: TC-005-001-N
#[test]
fn a_text_of_more_than_the_characters_a_message_has_is_refused() {
    let longest = "A".repeat(message_text_limits::MAX_CHARACTERS);
    is_refused(&format!("{longest}A"));
}

// Factor: transmittedFamily=textTooLong; from the requirement
// Proves: TC-005-001-E
#[test]
fn a_text_of_just_the_characters_a_message_has_once_normalized_is_packed() {
    let longest = "A".repeat(message_text_limits::MAX_CHARACTERS);
    let cut = "A".repeat(free_text_limits::MAX_CHARACTERS);
    let outcome = transmitted(Ft8, &format!(" {longest}  "));
    assert_eq!(outcome.sent.as_deref(), Some(cut.as_str()));
}

// Factor: transmittedFamily=dxpeditionText
// Proves: TC-005-001-N
#[test]
fn a_dxpedition_message_is_refused() {
    is_refused("K1ABC RR73; W9XYZ <KH1/KH7Z> -08");
    is_refused("TU; TU; K1ABC W9XYZ 579 MA");
}

// Factor: transmittedFamily=characterOutsideAlphabet
// Proves: TC-005-001-E
#[test]
fn a_character_outside_the_alphabet_among_the_first_13_is_refused() {
    is_refused("TNX BOB!");
    let last = free_text_limits::MAX_CHARACTERS - 1;
    is_refused(&format!("{}!", "A".repeat(last)));
}

// Factor: transmittedFamily=laterCharacterOutside
// Proves: TC-005-001-E
#[test]
fn a_character_outside_the_alphabet_after_the_first_13_is_left_out() {
    goes_out_as_its_vector(Ft8, "TNX BOB 73 GL!");
}

// Factor: textForm=toNormalize
// Proves: TC-005-001-P
#[test]
fn a_text_in_lower_case_with_runs_of_blanks_goes_out_normalized() {
    goes_out(Ft8, "  cq  k1abc   fn42 ", CQ, &vector(Ft8, CQ).tones);
}

// Factor: textForm=withNUL
// Proves: TC-005-001-P
#[test]
fn a_nul_counts_as_a_blank_in_both_modes() {
    for mode in [Ft8, Ft4] {
        goes_out(mode, "CQ\0K1ABC\0\0FN42\0", CQ, &vector(mode, CQ).tones);
    }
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

// Factor: tableBefore=otherCallsignSameHash
// Proves: TC-005-001-P
#[test]
fn another_callsign_with_the_same_hash_leaves_a_standard_text_as_it_is() {
    let outcome = transmitted_by(with_the_hash_taken(), "K1ABC W9XYZ EN37");
    let samples = outcome.samples.expect("a waveform");
    let tones = vector(Ft8, "K1ABC W9XYZ EN37").tones;
    assert_same_audio(&samples, &samples_of(Ft8, &tones, TONE_ZERO), "standard");
}

// Factor: transmittedFamily=nonstandardText, tableBefore=otherCallsignSameHash; from the requirement
// Proves: TC-005-001-N
#[test]
fn a_hashed_callsign_whose_hash_another_one_holds_does_not_go_out_in_that_form() {
    // No other family takes the text, and "<" is no character of free text.
    let outcome = transmitted_by(with_the_hash_taken(), "<W9XYZ> PJ4/K1ABC RRR");
    assert_eq!(outcome.refusal, Some(TransmissionRefusal::PackRefused));
    assert!(outcome.samples.is_none());
}

// Factor: transmittedFamily=nonstandardText; from the requirement
// Proves: TC-005-001-N
#[test]
fn an_offset_outside_the_range_is_refused_after_receive_has_learned_the_text() {
    let below = tx_offset_range::MINIMUM_HZ - 1;
    let outcome = transmitted_by(bench(Ft8, below), "CQ PJ4/K1ABC");
    let reason = Some(TransmissionRefusal::FrequencyOutOfRange);
    assert_eq!(outcome.refusal, reason);
    assert!(outcome.samples.is_none());
    assert!(outcome.packed.contains(&"PJ4/K1ABC".to_string()));
}
