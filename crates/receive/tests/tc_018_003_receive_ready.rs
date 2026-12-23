//! TC-018-003: whether receive is ready, with its reason, and whether it decodes (CL-006-02).
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::signal::*;
use common::*;
use wsjt_rust_receive::OperatingMode::Ft8;
use wsjt_rust_receive::{DecoderPoint, FT8DecoderRun, ReceiveNotReady};

/// Ready, why not, and decoding: the three states of receive's life.
type Life = (bool, Option<ReceiveNotReady>, bool);
const NOT_READY: Life = (false, Some(ReceiveNotReady::NoSliceAudio), false);
const WAITING: Life = (true, None, false);
const DECODING: Life = (true, None, true);

fn life(b: &Bench) -> Life {
    let r = &b.receive;
    (
        r.receive_ready(),
        r.not_ready_reason(),
        r.decoder_run_in_work(),
    )
}

/// The changes of receiveReady told since the last call.
fn told(b: &mut Bench) -> Vec<bool> {
    let events = b.take().into_iter();
    events
        .filter_map(|e| match e {
            Event::ReadyChanged(ready) => Some(ready),
            _ => None,
        })
        .collect()
}

/// A Bench whose first decoder run is held before it decodes anything.
fn decoding() -> Bench {
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(FT8DecoderRun::First, DecoderPoint::Begun));
    b.feed(&period(Ft8, &[], 1)[..samples_of_ms(12_000)]);
    b.assert_held();
    b
}

// Proves: TC-018-003-P
#[test]
fn slice_audio_makes_receive_ready_and_each_decoder_run_decoding() {
    let mut b = Bench::new();
    assert_eq!(life(&b), NOT_READY);
    b.take();

    b.pace.hold(hold(FT8DecoderRun::First, DecoderPoint::Begun));
    b.start_audio_at(T0);
    assert_eq!(life(&b), WAITING);
    assert_eq!(told(&mut b), [true]);

    b.feed(&period(Ft8, &[], 1)[..samples_of_ms(12_000)]);
    b.assert_held();
    assert_eq!(life(&b), DECODING);
    b.release();
    assert_eq!(life(&b), WAITING);
    assert!(
        told(&mut b).is_empty(),
        "no decoder run changes the readiness"
    );
}

// Factor: audioLoss=lossWhileWaiting
// Proves: TC-018-003-N
#[test]
fn waiting_audio_lost_is_not_ready_for_want_of_audio() {
    let mut b = Bench::at_t0(|_| ());
    b.feed_silence(samples_of_ms(1000));
    b.take();
    b.lose_audio();
    assert_eq!(life(&b), NOT_READY);
    assert_eq!(told(&mut b), [false]);
}

// Factor: audioLoss=lossWhileDecoding
// Proves: TC-018-003-N
#[test]
fn decoding_audio_lost_is_not_ready_at_once_while_the_run_is_still_in_work() {
    let mut b = decoding();
    b.take();
    b.lose_audio();
    let (ready, reason, _) = NOT_READY;
    assert_eq!(life(&b), (ready, reason, true));
    assert_eq!(told(&mut b), [false]);
    b.release();
    assert_eq!(life(&b), NOT_READY);
}

// Factor: audioLoss=lossWhileDecoding, the audio comes back before the withdrawn run ends; from
// the requirement
// Proves: TC-018-003-E
#[test]
fn audio_back_before_the_withdrawn_run_ends_is_decoding_until_it_ends() {
    let mut b = decoding();
    b.lose_audio();
    b.take();
    b.start_audio();
    assert_eq!(life(&b), DECODING);
    assert_eq!(told(&mut b), [true]);
    b.release();
    assert_eq!(life(&b), WAITING);
}
