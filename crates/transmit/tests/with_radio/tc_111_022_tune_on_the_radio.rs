//! TC-111-022 "A Tune tone of the operator on the radio". Base run: without a split operation the
//! radio on CAT transmits an unmodulated tone while the Tune is on. With every split no sample of
//! the tone reaches the cable before the radio reports that it transmits, and the tone lasts from
//! that report until it is switched off.

use wstx_radiocontroller::{split_rule, SplitOperation};
use wstx_transmit::tune_tone;

use crate::bench::{Bench, ON_THE_CABLE};
use crate::ear::{keep_recording, level_db, share_at, sound, strongest_hz, RATE_HZ};
use crate::real::skips_on_the_real_radio;
use crate::world::{Event, A};

/// How long the test lets the tone play.
const TONE_MS: i64 = 2000;

/// The tone asked for at `tx_offset_hz`, or at the one of a Tune that names none, plays at
/// `played_hz`.
#[track_caller]
fn tune(split: SplitOperation, tx_offset_hz: Option<f64>, shift_hz: i64, played_hz: f64) {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let mut b = Bench::new(split, 1000);
    b.tune(true, tx_offset_hz);
    assert!(b.transmit.tune_on());
    let keyed_at = b.until_keyed_before_any_audio();
    b.until("the tone", 5_000, |b| {
        b.w.happened(0, &Event::AudioStarted(A)) == 1
    });
    let tone_start_ms = b.w.when(0, &Event::AudioStarted(A))[0];
    b.run_ms(tone_start_ms + TONE_MS - b.w.clock.passed_ms());
    assert_eq!(b.w.twin().transmitting, Some(true));
    let left = b.transmit.tune_remaining_seconds();
    assert!((1..tune_tone::LIMIT_SECONDS).contains(&left), "{left} s");
    b.tune(false, None);
    assert!(!b.transmit.tune_on());
    b.until_released();
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(b.w.refusals(0, A), []);
    assert_eq!(b.w.halt_causes(0), []);

    let samples = &b.ear.samples;
    let (first, last) = sound(samples).expect("the tone on the cable");
    assert!(
        first >= keyed_at,
        "the tone on the cable before the radio reported that it transmits"
    );
    let length_ms = ((last - first) * 1000 / RATE_HZ) as i64;
    assert!((TONE_MS - 500..=TONE_MS + 500).contains(&length_ms));
    // Every tenth of a second of it, without its two ends, is that one tone.
    let tenth = RATE_HZ / 10;
    let tone = &samples[first..last];
    let parts: Vec<&[f32]> = samples[first + tenth..last - tenth]
        .chunks_exact(tenth)
        .collect();
    let shares: Vec<f64> = parts.iter().map(|p| share_at(p, played_hz)).collect();
    let below = shares.iter().filter(|s| !(**s > 0.98)).count();
    if let Some(index) = shares.iter().position(|s| !(*s > 0.98)) {
        let (share, part) = (shares[index], parts[index]);
        let (strongest, its_share) = strongest_hz(part);
        let at_ms = (index + 1) * 100;
        let test = std::thread::current()
            .name()
            .unwrap_or("tune")
            .replace("::", "-");
        let stamp = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis());
        let recording = keep_recording(&format!("tc_111_022-{test}-{stamp}"), samples);
        panic!(
            "{share} of the power at {played_hz} Hz in chunk {index} of {} (from {at_ms} ms after \
             the start of the tone, sample {} of the recording); its strongest frequency {strongest} \
             Hz ({its_share} of its power), its level {:.1} dB against the tone's; {below} chunks \
             below 0.98; the recording: {recording}",
            parts.len(),
            first + tenth + index * tenth,
            level_db(part, tone),
        );
    }
    b.assert_course(split, shift_hz as f64);
}

// Proves: TC-111-022-P
#[test]
#[ignore = "needs the IC-7300 simulator on COM5 and a virtual cable; see bench::PREPARE"]
fn the_tone_plays_on_the_radio_until_it_is_switched_off() {
    let tone_hz = tune_tone::TONE_HZ as f64;
    tune(SplitOperation::NoSplit, None, 0, tone_hz);
}

// Factor: splitChosen=rig
// Proves: TC-111-022-P
#[test]
#[ignore = "needs the IC-7300 simulator on COM5 and a virtual cable; see bench::PREPARE"]
fn with_rig_the_tone_plays_from_the_second_vfo() {
    let shift_hz = split_rule::SHIFT_STEP_HZ;
    tune(SplitOperation::Rig, Some(2100.0), shift_hz, 1600.0);
}

// Factor: splitChosen=fakeIt
// Proves: TC-111-022-P
#[test]
#[ignore = "needs the IC-7300 simulator on COM5 and a virtual cable; see bench::PREPARE"]
fn with_fake_it_the_tone_plays_from_the_moved_dial() {
    let shift_hz = split_rule::SHIFT_STEP_HZ;
    tune(SplitOperation::FakeIt, Some(2100.0), shift_hz, 1600.0);
}
