//! TC-111-022 "A Tune tone of the operator on the radio". Base run: without a split operation the
//! radio on CAT transmits an unmodulated tone while the Tune is on. With every split no sample of
//! the tone is played before the radio reports that it transmits, and the tone lasts from that
//! report until it is switched off. The tone is judged at AudioOutputSeam, sample by sample.

use wsjt_rust_radiocontroller::{output_limits, split_rule, SplitOperation};
use wsjt_rust_transmit::tune_tone;

use crate::bench::{Bench, NOT_ON_THE_REAL_RADIO};
use crate::ear::{is_tone, sound, RATE_HZ};
use crate::real::skips_on_the_real_radio;
use crate::world::{Event, A};

/// How long the test lets the tone play.
const TONE_MS: i64 = 2000;

/// The tone asked for at `tx_offset_hz`, or at the one of a Tune that names none, plays at
/// `played_hz`.
#[track_caller]
fn tune(split: SplitOperation, tx_offset_hz: Option<f64>, shift_hz: i64, played_hz: f64) {
    if skips_on_the_real_radio(NOT_ON_THE_REAL_RADIO) {
        return;
    }
    let mut b = Bench::new(split, 1000);
    b.tune(true, tx_offset_hz);
    assert!(b.transmit.tune_on());
    let played_at_key = b.until_keyed_before_any_audio();
    b.until("the tone", 5_000, |b| {
        b.w.happened(0, &Event::AudioStarted(A)) == 1
    });
    let tone_start_ms = b.w.when(0, &Event::AudioStarted(A))[0];
    let starved = b.starved();
    b.run_ms(tone_start_ms + TONE_MS - b.w.clock.passed_ms());
    assert_eq!(b.w.twin().transmitting, Some(true));
    let left = b.transmit.tune_remaining_seconds();
    assert!((1..tune_tone::LIMIT_SECONDS).contains(&left), "{left} s");
    let starved_ms = (b.starved() - starved) * 1000 / RATE_HZ as u64;
    let on_ms = b.w.clock.passed_ms() - tone_start_ms;
    b.tune(false, None);
    assert!(!b.transmit.tune_on());
    b.until_released();
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(b.w.refusals(0, A), []);
    assert_eq!(b.w.halt_causes(0), []);

    let heard = &b.heard()[played_at_key..];
    if let Err(why) = is_tone(heard, played_hz, b.scale) {
        panic!("a tone of {played_hz} Hz: {why}");
    }
    // It began behind the silence written before it, and stopped at once.
    let (first, last) = sound(heard).expect("the tone");
    let length_ms = ((last - first) * 1000 / RATE_HZ) as i64;
    let least_ms = on_ms - output_limits::SILENCE_PREFILL_MS - starved_ms as i64 - 10;
    assert!(
        (least_ms..=on_ms).contains(&length_ms),
        "{length_ms} ms of the tone in {on_ms} ms, {starved_ms} ms of them starved"
    );
    b.assert_course(split, shift_hz as f64);
}

// The operator must be able to stop the steady Tune tone without leaving the radio keyed.
// Proves: TC-111-022
#[test]
#[ignore = "needs the IC-7300 simulator; see bench"]
fn the_tone_plays_on_the_radio_until_it_is_switched_off() {
    let tone_hz = tune_tone::TONE_HZ as f64;
    tune(SplitOperation::NoSplit, None, 0, tone_hz);
}

// Rig split must tune at the selected frequency without disturbing reception on the first VFO.
// Proves: TC-111-022
#[test]
#[ignore = "needs the IC-7300 simulator; see bench"]
fn with_rig_the_tone_plays_from_the_second_vfo() {
    let shift_hz = split_rule::SHIFT_STEP_HZ;
    tune(SplitOperation::Rig, Some(2100.0), shift_hz, 1600.0);
}

// Fake It must keep the tone in the passband and return the operator to the original dial.
// Proves: TC-111-022
#[test]
#[ignore = "needs the IC-7300 simulator; see bench"]
fn with_fake_it_the_tone_plays_from_the_moved_dial() {
    let shift_hz = split_rule::SHIFT_STEP_HZ;
    tune(SplitOperation::FakeIt, Some(2100.0), shift_hz, 1600.0);
}
