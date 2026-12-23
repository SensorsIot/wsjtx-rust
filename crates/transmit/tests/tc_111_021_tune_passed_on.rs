//! TC-111-021 "A Tune passed on": what the controls read of a Tune they asked for. Base run: the
//! Tune is switched on and its tone plays.

mod common;

use common::*;
use wsjt_rust_transmit::*;

/// What the controls read: tuneOn, tuneRemainingSeconds, refusal and transmitterRefusal.
type Shown = (
    bool,
    i64,
    Option<TransmissionRefusal>,
    Option<TransmitterRefusal>,
);

fn shown(b: &Bench) -> Shown {
    let t = &b.transmit;
    (
        t.tune_on(),
        t.tune_remaining_seconds(),
        t.refusal(),
        t.transmitter_refusal(),
    )
}

const WHOLE: i64 = tune_tone::LIMIT_SECONDS;
const NOTHING: Shown = (false, 0, None, None);

// Proves: TC-111-021-P
#[test]
fn a_tune_switched_on_shows_on_at_once_and_its_seconds_once_the_tone_plays() {
    let mut b = Bench::new(Ft8);
    b.tune(true, None);
    assert_eq!(shown(&b), (true, 0, None, None), "during the check");
    b.approve(0);
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(shown(&b), (true, WHOLE, None, None));
}

// Factor: tuneAsked=switchOnWhileTuning
// Proves: TC-111-021-N
#[test]
fn a_second_tune_is_busy_and_the_first_goes_on() {
    let mut b = Bench::new(Ft8);
    b.tone_plays();
    b.take();
    b.tune(true, Some(1200.0));
    let busy = Some(TransmissionRefusal::Busy);
    assert_eq!(shown(&b), (true, WHOLE, busy, None));
    assert_eq!(b.take_course(), [], "no second request and no other tone");
}

// Factor: tuneAsked=switchOff
// Proves: TC-111-021-P
#[test]
fn a_tune_switched_off_shows_off() {
    let mut b = Bench::new(Ft8);
    b.tone_plays();
    b.tune(false, None);
    assert_eq!(shown(&b), NOTHING);
}

// Factor: tuneAsked=switchOffWithoutTune
// Proves: TC-111-021-N
#[test]
fn a_switch_off_without_a_tune_changes_nothing() {
    let mut b = Bench::new(Ft8);
    b.tune(false, None);
    assert_eq!(shown(&b), NOTHING);
    assert_eq!(b.take_course(), []);

    let mut b = Bench::on_the_air(Ft8);
    b.take();
    b.tune(false, None);
    assert_eq!(b.take_course(), [], "the transmission goes on");
    assert!(b.transmit.on_air());
}

// Factor: tuneOutcome=notTaken
// Proves: TC-111-021-N
#[test]
fn a_tune_not_taken_shows_why() {
    let mut b = Bench::new(Ft8);
    b.tell(|t| t.auto_on_changed(true));
    b.tune(true, None);
    let reason = Some(TransmissionRefusal::AutoOn);
    assert_eq!(shown(&b), (false, 0, reason, None));
}

// Factor: tuneOutcome=endedBeforeTone
// Proves: TC-111-021-N
#[test]
fn a_tune_ended_before_its_tone_shows_the_transmitter_twin_s_reason() {
    let mut b = Bench::new(Ft8);
    b.tune(true, None);
    b.refuse(TransmitterRefusal::SwrFaultLasts);
    let (refusal, reason) = (
        Some(TransmissionRefusal::NotApproved),
        Some(TransmitterRefusal::SwrFaultLasts),
    );
    assert_eq!(shown(&b), (false, 0, refusal, reason));
}
