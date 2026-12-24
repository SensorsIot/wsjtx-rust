//! TC-006-006 "A message of the QSO on the band". Base run: without a split operation the radio on
//! CAT transmits the message at the dial and the Tx offset. With every split no sample of the
//! waveform reaches the cable before the radio reports that it transmits.
//!
//! On the band the message is at the frequency the radio transmits on plus the frequency of its
//! audio. The first the simulator says, the second is read from the cable, symbol by symbol, with
//! the tones WSJT-X's program gives for the text, from its first whole symbol: with a split the key
//! is confirmed after the waveform is given, and the start passed meanwhile does not play.

use wsjt_rust_radiocontroller::{split_rule, SplitOperation};

use crate::bench::{Bench, ON_THE_CABLE};
use crate::common::audio::vector;
use crate::common::Ft8;
use crate::ear::{RATE_HZ, SYMBOL};
use crate::real::skips_on_the_real_radio;
use crate::world::{A, FT8_PERIOD_MS};

const TEXT: &str = "CQ HB9BLA JN47";
/// A Tx offset whose shift is one step of the split operation.
const TX_OFFSET_HZ: i64 = 2400;

#[track_caller]
fn on_the_band(split: SplitOperation, shift_hz: i64) {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let mut b = Bench::new(split, TX_OFFSET_HZ);
    b.message(TEXT);
    let keyed_at = b.until_keyed_before_any_audio();
    assert!(b.transmit.on_air());
    // The message is taken away while it is on the air: the transmission runs to its end, and
    // no other follows.
    b.run_ms(2000);
    b.transmit.message_to_send_changed(None, None);
    b.until_released();
    assert!(!b.transmit.on_air());
    b.run_ms(FT8_PERIOD_MS);
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(b.w.refusals(0, A), []);
    assert_eq!(b.w.halt_causes(0), []);

    // A waveform given before the key is confirmed keeps its place in the period: it plays from
    // the sample of the confirmation ('CL-009-06'), so its start is missed by that wait.
    let tones = vector(Ft8, TEXT).tones;
    let missed = b.missed_at_key();
    let expected_ms = ((tones.len() * SYMBOL).saturating_sub(missed) * 1000 / RATE_HZ) as i64;
    let tone_zero_hz = (TX_OFFSET_HZ - shift_hz) as f64;
    let recording = b.ear.recording(keyed_at);
    let judged = recording
        .lasts(expected_ms - 140..=expected_ms + 60)
        .and_then(|()| recording.holds_symbols(&tones, tone_zero_hz, missed));
    if let Err(why) = judged {
        panic!("{why} ({TEXT})");
    }
    b.assert_course(split, shift_hz as f64);
}

// Proves: TC-006-006-P
#[test]
#[ignore = "needs the IC-7300 simulator on COM5 and a virtual cable; see bench::PREPARE"]
fn a_message_goes_out_at_the_dial_and_its_tx_offset() {
    on_the_band(SplitOperation::NoSplit, 0);
}

// Factor: splitChosen=rig
// Proves: TC-006-006-P
#[test]
#[ignore = "needs the IC-7300 simulator on COM5 and a virtual cable; see bench::PREPARE"]
fn with_rig_it_goes_out_at_the_same_place_from_the_second_vfo() {
    on_the_band(SplitOperation::Rig, split_rule::SHIFT_STEP_HZ);
}

// Factor: splitChosen=fakeIt
// Proves: TC-006-006-P
#[test]
#[ignore = "needs the IC-7300 simulator on COM5 and a virtual cable; see bench::PREPARE"]
fn with_fake_it_it_goes_out_at_the_same_place_from_the_moved_dial() {
    on_the_band(SplitOperation::FakeIt, split_rule::SHIFT_STEP_HZ);
}
