//! TC-006-006 "A message of the QSO on the band". Base run: without a split operation the radio on
//! CAT transmits the message at the dial and the Tx offset. With every split no sample of the
//! waveform is played before the radio reports that it transmits.
//!
//! On the band the message is at the frequency the radio transmits on plus the frequency of its
//! audio. The first the simulator says; the second is judged at AudioOutputSeam, where every sample
//! played is the one of the waveform with the tones WSJT-X's program gives for the text. With a
//! split the key is confirmed after the waveform is given, and the start passed meanwhile does not
//! play.

use wsjt_rust_radiocontroller::{split_rule, SplitOperation};

use crate::bench::{Bench, NOT_ON_THE_REAL_RADIO};
use crate::common::audio::{samples_of, vector};
use crate::common::Ft8;
use crate::ear::{is_waveform, RATE_HZ};
use crate::real::skips_on_the_real_radio;
use crate::world::{A, FT8_PERIOD_MS};

const TEXT: &str = "CQ HB9BLA JN47";
/// A Tx offset whose shift is one step of the split operation.
const TX_OFFSET_HZ: i64 = 2400;
/// The samples of the 48 ms in which a message that begins late comes up from nothing.
const LATE_RISE: usize = 48 * RATE_HZ / 1000;

#[track_caller]
fn on_the_band(split: SplitOperation, shift_hz: i64) {
    if skips_on_the_real_radio(NOT_ON_THE_REAL_RADIO) {
        return;
    }
    let mut b = Bench::new(split, TX_OFFSET_HZ);
    b.message(TEXT);
    let played_at_key = b.until_keyed_before_any_audio();
    assert!(b.transmit.on_air());
    // The message is taken away while it is on the air: the transmission runs to its end, and
    // no other follows.
    b.run_ms(2000);
    b.transmit.message_to_send_changed(None, false, None);
    b.until_released();
    assert!(!b.transmit.on_air());
    b.run_ms(FT8_PERIOD_MS);
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(b.w.refusals(0, A), []);
    assert_eq!(b.w.halt_causes(0), []);

    // A waveform given before the key is confirmed keeps its place in the period: it plays from
    // the sample of the confirmation ('CL-009-06'), so its start is missed by that wait.
    let missed = b.missed_at_key();
    let tone_zero_hz = (TX_OFFSET_HZ - shift_hz) as f64;
    let sent = samples_of(Ft8, &vector(Ft8, TEXT).tones, tone_zero_hz);
    assert!(missed < sent.len() / 2, "{missed} samples missed");
    let heard = &b.heard()[played_at_key..];
    // One that has lost its start comes up from nothing instead; every later sample keeps its place.
    let rise = if missed > 0 { LATE_RISE } else { 0 };
    if let Err(why) = is_waveform(heard, &sent[missed..], b.scale, rise) {
        panic!("{TEXT} from its sample {missed} on: {why}");
    }
    b.assert_course(split, shift_hz as f64);
}

// Without split the message must reach the listener at the selected offset above the dial.
// Proves: TC-006-006
#[test]
#[ignore = "needs the IC-7300 simulator; see bench"]
fn a_message_goes_out_at_the_dial_and_its_tx_offset() {
    on_the_band(SplitOperation::NoSplit, 0);
}

// Rig split must put the message at the chosen frequency without moving the receive dial.
// Proves: TC-006-006
#[test]
#[ignore = "needs the IC-7300 simulator; see bench"]
fn with_rig_it_goes_out_at_the_same_place_from_the_second_vfo() {
    on_the_band(SplitOperation::Rig, split_rule::SHIFT_STEP_HZ);
}

// Fake It must restore the receive dial after sending so the operator can hear the reply.
// Proves: TC-006-006
#[test]
#[ignore = "needs the IC-7300 simulator; see bench"]
fn with_fake_it_it_goes_out_at_the_same_place_from_the_moved_dial() {
    on_the_band(SplitOperation::FakeIt, split_rule::SHIFT_STEP_HZ);
}
