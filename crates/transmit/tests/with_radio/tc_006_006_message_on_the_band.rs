//! TC-006-006 "A message of the QSO on the band". Base run: without a split operation the radio on
//! CAT transmits the message at the dial and the Tx offset. With every split no sample of the
//! waveform reaches the cable before the radio reports that it transmits.
//!
//! On the band the message is at the frequency the radio transmits on plus the frequency of its
//! audio. The first the simulator says, the second is read from the cable, symbol by symbol, with
//! the tones WSJT-X's program gives for the text.

use wstx_radiocontroller::{split_rule, SplitOperation};

use crate::bench::{Bench, ON_THE_CABLE};
use crate::common::audio::vector;
use crate::common::Ft8;
use crate::ear::{sound, symbols_heard, RATE_HZ};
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

    let (first, last) = sound(&b.ear.samples).expect("the transmission on the cable");
    assert!(
        first >= keyed_at,
        "the waveform on the cable before the radio reported that it transmits"
    );
    let length_ms = (last - first) * 1000 / RATE_HZ;
    assert!((12_500..=12_700).contains(&length_ms), "{length_ms} ms");
    let tones = vector(Ft8, TEXT).tones;
    let tone_zero_hz = (TX_OFFSET_HZ - shift_hz) as f64;
    let heard = symbols_heard(&b.ear.samples, &tones, tone_zero_hz);
    assert_eq!(heard, tones.len(), "the symbols of {TEXT}");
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
