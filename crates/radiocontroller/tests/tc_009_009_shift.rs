//! TC-009-009: the shift of a split operation, by the Tx offset asked for ('CL-009-07').

mod common;

use common::radio::X;
use common::{Event, Setup, World, A, DIAL_20M_FT8};
use wsjt_rust_radiocontroller::{split_rule, SplitOperation};
use wsjt_rust_transmit::TransmitterUse::{self, ForLevelFinding, ForMessage, ForTune};

const STEP_HZ: i64 = split_rule::SHIFT_STEP_HZ;
const LOW_HZ: i64 = split_rule::TONE_LOW_HZ;

/// The shift of the approval of a request with this Tx offset, and where the radio then transmits.
#[track_caller]
fn shift(split: SplitOperation, transmitter_use: TransmitterUse, tx_offset_hz: f64) -> i64 {
    let mut w = World::linked(Setup::cat().with(|s| s.split = split).direct());
    let mark = w.mark();
    w.request_at(A, transmitter_use, tx_offset_hz);
    w.until_keyed();
    let shifts = w.approvals(mark, A);
    assert_eq!(shifts.len(), 1);
    let radio = w.radio.state.borrow();
    let transmits_at = match split {
        SplitOperation::Rig => radio.second_vfo_hz,
        _ => radio.dial_hz,
    };
    assert_eq!(transmits_at, DIAL_20M_FT8 + shifts[0] as f64, "{split:?}");
    assert_eq!(radio.split, split == SplitOperation::Rig);
    shifts[0]
}

// Proves: TC-009-009-P
#[test]
fn without_a_split_there_is_no_shift() {
    let tx_offset_hz = (LOW_HZ + 2 * STEP_HZ) as f64;
    assert_eq!(shift(SplitOperation::NoSplit, ForMessage, tx_offset_hz), 0);
}

// Factor: splitChosen=rig
// Proves: TC-009-009-P
#[test]
fn with_rig_the_shift_goes_by_whole_steps() {
    goes_by_whole_steps(SplitOperation::Rig);
}

// Factor: splitChosen=fakeIt
// Proves: TC-009-009-P
#[test]
fn with_fake_it_the_shift_goes_by_whole_steps() {
    goes_by_whole_steps(SplitOperation::FakeIt);
}

#[track_caller]
fn goes_by_whole_steps(split: SplitOperation) {
    let middle = STEP_HZ / 2;
    for steps in [-1, 0, 1] {
        let tx_offset_hz = LOW_HZ + steps * STEP_HZ + middle;
        let got = shift(split, ForMessage, tx_offset_hz as f64);
        assert_eq!(got, steps * STEP_HZ, "{tx_offset_hz}");
    }
}

// Factor: splitChosen=rig
// Proves: TC-009-009-E
#[test]
fn the_shift_changes_at_a_whole_step_of_the_tx_offset() {
    let edge = LOW_HZ + STEP_HZ;
    for (tx_offset_hz, expected) in [
        (edge as f64 - 1.0, 0),
        (edge as f64 - 0.25, 0),
        (edge as f64, STEP_HZ),
    ] {
        let got = shift(SplitOperation::Rig, ForMessage, tx_offset_hz);
        assert_eq!(got, expected, "{tx_offset_hz}");
    }
}

// Factor: keyedFor=aTone
// Proves: TC-009-009-P
#[test]
fn a_tune_tone_is_shifted_by_the_same_rule() {
    is_shifted_by_the_same_rule(ForTune);
}

// Factor: keyedFor=aFindingTone
// Proves: TC-009-009-P
#[test]
fn the_tone_of_a_finding_is_shifted_by_the_same_rule() {
    is_shifted_by_the_same_rule(ForLevelFinding);
}

#[track_caller]
fn is_shifted_by_the_same_rule(transmitter_use: TransmitterUse) {
    let tx_offset_hz = (LOW_HZ + STEP_HZ) as f64;
    for (split, expected) in [
        (SplitOperation::NoSplit, 0),
        (SplitOperation::Rig, STEP_HZ),
        (SplitOperation::FakeIt, STEP_HZ),
    ] {
        let got = shift(split, transmitter_use, tx_offset_hz);
        assert_eq!(got, expected, "{split:?}");
    }
}

// Factor: splitChosen=rig keyedFor=aTone
// Proves: TC-009-009-P
#[test]
fn the_audio_plays_at_the_tx_offset_less_the_shift() {
    let mut w = World::linked(Setup::cat().with(|s| s.split = SplitOperation::Rig));
    let mark = w.mark();
    let tx_offset_hz = (LOW_HZ + STEP_HZ + 100) as f64;
    w.tune_at(A, true, Some(tx_offset_hz));
    w.until("the tone", 5000, |w| {
        w.happened(mark, &Event::AudioStarted(A)) == 1
    });
    let tones = w.since(mark, |_, e| match e {
        Event::Tone(A, hz) => Some(*hz),
        _ => None,
    });
    assert_eq!(tones, [(LOW_HZ + 100) as f64]);
}

// Factor: keyedFor=changedWhileKeyed
// Proves: TC-009-009-P
#[test]
fn a_message_that_changes_before_its_audio_gets_no_key_and_no_shift_of_its_own() {
    for split in [SplitOperation::NoSplit, SplitOperation::Rig] {
        let mut w = World::linked(Setup::cat().with(|s| s.split = split));
        let mark = w.mark();
        w.send(A);
        w.until("the key", 32_000, |w| w.count(mark, X::Key) == 1);
        assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0);
        w.message_changes(A, "K1ABC HB9BLA R-07", Some("K1ABC"));
        w.until("the audio", 2000, |w| {
            w.happened(mark, &Event::AudioStarted(A)) == 1
        });
        assert_eq!(w.count(mark, X::Key), 1, "{split:?}");
        assert_eq!(w.count(mark, X::Release), 0, "{split:?}");
        assert_eq!(w.approvals(mark, A).len(), 1, "{split:?}");
        let shifts = w.count(mark, X::SetSecondVfo);
        assert_eq!(shifts, usize::from(split == SplitOperation::Rig));
    }
}
