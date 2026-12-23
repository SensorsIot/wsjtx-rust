//! TC-111-010 "The Tune tone on request". Base run: a SetTune without an offset while transmitting
//! is not allowed yet, nothing runs at the station and the transmitter twin approves; the tone is
//! switched off while it plays.

mod common;

use common::*;
use wsjt_rust_qso::SetTxOffset;
use wsjt_rust_transmit::*;

const TONE: f64 = tune_tone::TONE_HZ as f64;
const ASK: Call = Call::Request(RequestTransmitter {
    tx_offset_hz: TONE,
    transmitter_use: TransmitterUse::ForTune,
});

/// A station at rest: its slice live, transmitting not allowed, as at the Tune of the base run.
fn at_rest() -> Bench {
    let mut b = Bench::at_start(Ft8, Some(STORED_HZ));
    b.tell(|t| t.slice_live_changed(true));
    b.take();
    b
}

fn allowed(b: &mut Bench) {
    b.tell(|t| t.transmit_allowed_changed(true));
}

#[track_caller]
fn idle(b: &Bench) {
    assert!(!b.transmit.tune_on(), "the Tune is off");
    assert!(!b.transmit.on_air(), "the approval is over");
    assert_eq!(b.transmit.tune_remaining_seconds(), 0);
}

/// The tone has ended: it is halted and the transmitter given back.
#[track_caller]
fn ended(b: &Bench) {
    assert_eq!(b.take_course(), [Call::HaltAudio, RELEASE]);
    idle(b);
}

// Proves: TC-111-010-P
#[test]
fn a_tune_waits_to_be_allowed_then_plays_its_tone_until_it_is_switched_off() {
    let mut b = at_rest();
    b.tune(true, None);
    assert!(b.transmit.tune_on(), "from the Tune taken");
    b.to(500);
    assert_eq!(b.take_course(), [], "not allowed yet");
    allowed(&mut b);
    assert_eq!(b.take_course(), [ASK]);
    b.to(4000);
    assert_eq!(b.take_course(), [], "the check has no limit here");
    assert_eq!(b.transmit.tune_remaining_seconds(), 0, "during the check");
    b.approve(0);
    assert_eq!(b.take_course(), [Call::Tone { hz: TONE }]);
    b.tell(|t| t.audio_started(AudioStarted));
    assert!(b.transmit.on_air());
    let whole = tune_tone::LIMIT_SECONDS;
    assert_eq!(b.transmit.tune_remaining_seconds(), whole);
    b.to(6000);
    b.tune(false, None);
    ended(&b);
    assert_eq!(b.transmit.refusal(), None);
}

// Factor: allowedAtTune=true
// Proves: TC-111-010-P
#[test]
fn a_tune_while_transmitting_is_allowed_asks_for_the_transmitter_at_once() {
    let mut b = Bench::new(Ft8);
    b.only(|t| {
        t.set_tune(SetTune {
            enabled: true,
            tx_offset_hz: None,
        })
    });
    b.only(Transmit::run);
    assert_eq!(b.take_course(), [ASK]);
}

// Factor: sliceLiveAtTune=false
// Proves: TC-111-010-N
#[test]
fn a_tune_or_level_finding_without_a_live_slice_changes_nothing_then_or_later() {
    for find_level in [false, true] {
        let mut b = Bench::new(Ft8);
        b.tell(|t| t.slice_live_changed(false));
        b.take();
        match find_level {
            false => b.tune(true, None),
            true => b.tell(|t| t.find_level(FindLevel)),
        }
        idle(&b);
        assert_eq!(b.transmit.refusal(), None);
        b.tell(|t| t.slice_live_changed(true));
        b.to(1000);
        assert_eq!(b.take_course(), [], "find_level {find_level}");
        idle(&b);
    }
}

/// A Tune that is not taken names this reason, and the station asks for nothing.
#[track_caller]
fn not_taken(b: &mut Bench, tx_offset_hz: Option<f64>, reason: TransmissionRefusal) {
    b.take();
    b.tune(true, tx_offset_hz);
    assert_eq!(b.transmit.refusal(), Some(reason));
    assert!(!b.transmit.tune_on());
    assert_eq!(b.take_course(), []);
}

// Factor: runningAtTune=autoRuns
// Proves: TC-111-010-N
#[test]
fn a_tune_while_auto_is_on_is_not_taken() {
    let mut b = at_rest();
    b.tell(|t| t.auto_on_changed(true));
    not_taken(&mut b, None, TransmissionRefusal::AutoOn);
}

// Factor: runningAtTune=qsoRuns
// Proves: TC-111-010-N
#[test]
fn a_tune_while_a_qso_is_active_is_not_taken() {
    let mut b = at_rest();
    b.tell(|t| t.qso_active_changed(true));
    not_taken(&mut b, None, TransmissionRefusal::QsoActive);
}

// Factor: allowedAtTune=true, runningAtTune=nothingRuns; from the requirement
// Proves: TC-111-010-N
#[test]
fn a_tune_while_a_message_waits_asks_or_sends_is_busy() {
    type InState = fn() -> Bench;
    let states: [(&str, InState); 3] = [
        ("awaitingPeriod", || Bench::sending(Ft8)),
        ("asking", || {
            let mut b = Bench::sending(Ft8);
            b.to(0);
            b
        }),
        ("sending", || Bench::on_the_air(Ft8)),
    ];
    for (state, make) in states {
        let mut b = make();
        let on_air = b.transmit.on_air();
        not_taken(&mut b, None, TransmissionRefusal::Busy);
        assert_eq!(b.transmit.on_air(), on_air, "{state}");
    }
}

// Factor: toneOffset=offsetWithin; from the requirement
// Proves: TC-111-010-E
#[test]
fn a_tune_takes_an_offset_at_the_edges_of_the_range_and_none_outside() {
    let low = tx_offset_range::MINIMUM_HZ as f64;
    let high = tx_offset_range::MAXIMUM_HZ as f64;
    for outside in [low - 1.0, high + 1.0] {
        let mut b = Bench::new(Ft8);
        let reason = TransmissionRefusal::FrequencyOutOfRange;
        not_taken(&mut b, Some(outside), reason);
    }
    for within in [low, high] {
        let mut b = Bench::new(Ft8);
        b.tune(true, Some(within));
        let asked = request_for(within, TransmitterUse::ForTune);
        assert_eq!(b.take_course(), [asked]);
    }
}

// Factor: runningAtTune=autoRuns; from the requirement
// Proves: TC-111-010-N
#[test]
fn of_two_reasons_not_to_take_a_tune_the_first_in_their_order_decides() {
    let outside = Some(tx_offset_range::MAXIMUM_HZ as f64 + 1.0);
    let mut b = at_rest();
    b.tell(|t| t.auto_on_changed(true));
    b.tell(|t| t.qso_active_changed(true));
    not_taken(&mut b, None, TransmissionRefusal::AutoOn);

    let mut b = Bench::sending(Ft8);
    b.tell(|t| t.qso_active_changed(true));
    not_taken(&mut b, None, TransmissionRefusal::QsoActive);

    let mut b = Bench::sending(Ft8);
    not_taken(&mut b, outside, TransmissionRefusal::Busy);
}

// Factor: twinAtTune=underSwrFault
// Proves: TC-111-010-P
#[test]
fn a_tune_is_taken_after_a_message_was_refused_for_an_swr_fault() {
    let mut b = Bench::sending(Ft8);
    b.to(0);
    b.refuse(TransmitterRefusal::SwrFaultLasts);
    b.no_message();
    b.take();
    b.tune(true, None);
    assert_eq!(b.take_course(), [ASK]);
    b.approve(0);
    assert_eq!(b.take_course(), [Call::Tone { hz: TONE }]);
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(b.transmit.transmitter_refusal(), None);
}

// Factor: twinAtTune=underRadioFault
// Proves: TC-111-010-N
#[test]
fn a_tune_whose_check_fails_plays_no_tone_and_names_why() {
    let mut b = Bench::new(Ft8);
    b.tune(true, None);
    b.refuse(TransmitterRefusal::RadioNotReady);
    let calls = b.take_course();
    assert!(
        !calls.iter().any(|c| matches!(c, Call::Tone { .. })),
        "{calls:?}"
    );
    idle(&b);
    assert_eq!(b.transmit.refusal(), Some(TransmissionRefusal::NotApproved));
    assert_eq!(
        b.transmit.transmitter_refusal(),
        Some(TransmitterRefusal::RadioNotReady)
    );
}

/// A tone that began at the Bench's start plays until its limit has passed, and ends there.
fn ends_at_its_limit(b: &mut Bench, started: i64) {
    let limit = started + tune_tone::LIMIT_SECONDS * 1000;
    b.take();
    b.to(limit - 1);
    assert_eq!(b.take_course(), [], "before the limit");
    assert_eq!(b.transmit.tune_remaining_seconds(), 1, "rounded up");
    b.to(limit);
    ended(b);
}

// Factor: toneEnd=toneLimit
// Proves: TC-111-010-E
#[test]
fn a_tone_switches_off_by_itself_at_its_limit() {
    let mut b = Bench::new(Ft8);
    b.to(0);
    b.tone_plays();
    ends_at_its_limit(&mut b, 0);
}

// Factor: toneEnd=toneLimit, pcClockDuringTone=setBack
// Proves: TC-111-010-P
#[test]
fn a_pc_clock_set_back_leaves_the_limit_of_the_tone() {
    let mut b = Bench::new(Ft8);
    b.to(0);
    b.tone_plays();
    b.to(30_000);
    b.set_pc_clock_back();
    ends_at_its_limit(&mut b, 0);
}

// Factor: toneEnd=toneLimit; from the requirement
// Proves: TC-111-010-E
#[test]
fn the_seconds_left_of_a_tone_are_rounded_up() {
    let mut b = Bench::new(Ft8);
    b.to(0);
    b.tone_plays();
    let whole = tune_tone::LIMIT_SECONDS;
    for (at, left) in [
        (1, whole),
        (999, whole),
        (1000, whole - 1),
        (1001, whole - 1),
    ] {
        b.to(at);
        assert_eq!(b.transmit.tune_remaining_seconds(), left, "{at} ms");
    }
}

// Factor: toneEnd=halted
// Proves: TC-111-010-P
#[test]
fn a_halt_ends_the_tone_in_the_call() {
    let mut b = Bench::new(Ft8);
    b.tone_plays();
    b.take();
    b.only(|t| t.transmit_allowed_changed(false));
    assert_eq!(b.take_course(), [Call::HaltAudio, HALT_RELEASE]);
    idle(&b);
}

// Factor: toneEnd=approvalTakenBack
// Proves: TC-111-010-P
#[test]
fn an_approval_taken_back_ends_the_tone_in_the_call() {
    let mut b = Bench::new(Ft8);
    b.tone_plays();
    b.take();
    let reason = TransmitterRefusal::SwrFaultLasts;
    b.only(|t| t.transmitter_refused(TransmitterRefused { reason }));
    assert!(b.take_course().contains(&Call::HaltAudio));
    idle(&b);
    assert_eq!(b.transmit.transmitter_refusal(), Some(reason));
}

// Factor: endAt=duringCheck
// Proves: TC-111-010-P
#[test]
fn a_tune_switched_off_during_the_check_gives_the_transmitter_back_without_a_tone() {
    let mut b = Bench::new(Ft8);
    b.tune(true, None);
    b.take();
    b.tune(false, None);
    ended(&b);
    b.to(1000);
    assert_eq!(b.take_course(), []);
}

// Factor: toneEnd=halted, endAt=beforeAllowed
// Proves: TC-111-010-N
#[test]
fn a_halt_before_transmitting_is_allowed_ends_the_tune_unasked() {
    let mut b = at_rest();
    b.tune(true, None);
    b.only(|t| t.transmit_allowed_changed(false));
    idle(&b);
    b.take();
    allowed(&mut b);
    b.to(1000);
    assert_eq!(b.take_course(), [], "nothing transmits by itself");
}

// Factor: toneOffset=offsetWithin
// Proves: TC-111-010-P
#[test]
fn a_tune_that_names_an_offset_plays_there_less_the_shift() {
    for shift_hz in [0, 500] {
        let mut b = Bench::new(Ft8);
        b.tune(true, Some(1200.0));
        let asked = request_for(1200.0, TransmitterUse::ForTune);
        assert_eq!(b.take_course(), [asked]);
        b.approve(shift_hz);
        let hz = 1200.0 - shift_hz as f64;
        assert_eq!(b.take_course(), [Call::Tone { hz }]);
        let stored = STORED_HZ as f64;
        assert_eq!(b.transmit.tx_offset_hz(), stored, "the Tx offset stays");
    }
}

// Factor: qsoAsksTxOffset=true
// Proves: TC-111-010-P
#[test]
fn the_qso_moves_the_tx_offset_while_a_tune_is_under_way_and_the_tone_stays() {
    let mut b = Bench::new(Ft8);
    b.tone_plays();
    let frequency = SetTxOffset {
        frequency_hz: 1800.0,
    };
    b.tell(|t| t.set_tx_offset_by_qso(frequency));
    assert_eq!(b.transmit.tx_offset_hz(), 1800.0, "taken during the tone");
    assert_eq!(b.take_course(), [], "the tone keeps its frequency");
    assert!(
        b.transmit.tune_on() && b.transmit.on_air(),
        "the tone goes on"
    );
    b.tune(false, None);
    ended(&b);
    assert_eq!(
        b.transmit.tx_offset_hz(),
        1800.0,
        "for the next transmission"
    );
}

// Factor: allowedAtTune=true; from the requirement
// Proves: TC-111-010-P
#[test]
fn a_level_finding_asks_for_the_transmitter_for_that_and_ends_with_the_finding() {
    let mut b = Bench::new(Ft8);
    b.tell(|t| t.find_level(FindLevel));
    assert!(b.transmit.tune_on());
    let asked = request_for(TONE, TransmitterUse::ForLevelFinding);
    assert_eq!(b.take_course(), [asked]);
    b.approve(0);
    assert_eq!(b.take_course(), [Call::Tone { hz: TONE }]);
    b.tell(|t| t.audio_started(AudioStarted));
    b.refuse(TransmitterRefusal::FindingEnded);
    assert!(b.take_course().contains(&Call::HaltAudio));
    idle(&b);
}

// Factor: runningAtTune=autoRuns; from the requirement
// Proves: TC-111-010-N
#[test]
fn a_level_finding_is_refused_as_a_tune_is() {
    let mut b = at_rest();
    b.tell(|t| t.auto_on_changed(true));
    b.tell(|t| t.find_level(FindLevel));
    assert_eq!(b.transmit.refusal(), Some(TransmissionRefusal::AutoOn));
    b.tell(|t| t.auto_on_changed(false));
    b.tell(|t| t.qso_active_changed(true));
    b.tell(|t| t.find_level(FindLevel));
    assert_eq!(b.transmit.refusal(), Some(TransmissionRefusal::QsoActive));
    assert_eq!(b.take_course(), []);
}
