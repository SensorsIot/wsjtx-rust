//! Tune and LevelFinding share the transmitter with the OwnStation's messages.

mod common;

use common::*;
use wsjt_rust_transmit::TransmissionRefusal::*;
use wsjt_rust_transmit::TransmitEndCause::*;
use wsjt_rust_transmit::TransmitterUse::*;
use wsjt_rust_transmit::*;

const LOWEST_HZ: f64 = tx_offset_range::MINIMUM_HZ as f64;

fn tune(tx_offset_hz: Option<f64>) -> SetTune {
    SetTune {
        enabled: true,
        tx_offset_hz,
    }
}

fn off(t: &mut Transmit) {
    t.set_tune(SetTune {
        enabled: false,
        tx_offset_hz: None,
    });
}

// A rejected Tune must leave the OwnStation silent and tell the operator which obstacle to clear.
// Proves: TC-111-025
#[test]
fn only_a_live_free_station_can_start_a_tone_in_range() {
    let mut b = Bench::new(Ft4);
    let highest_hz = tx_offset_range::MAXIMUM_HZ as f64;
    let outside = tune(Some(highest_hz + 1.0));
    b.tell(|t| t.auto_on_changed(true));
    b.tell(|t| t.qso_active_changed(true));
    b.message(TEXT);
    assert_eq!(b.take(), [Call::Need(Some(TransmitterNeed::ForQso))]);
    b.tell(|t| t.set_tune(outside));
    assert_eq!(b.transmit.refusal(), Some(AutoOn));
    assert_eq!(b.journal(), [refused(ForTune, AutoOn)]);
    b.tell(|t| t.auto_on_changed(false));
    b.tell(|t| t.find_level(FindLevel));
    assert_eq!(b.transmit.refusal(), Some(QsoActive));
    assert_eq!(b.journal(), [refused(ForLevelFinding, QsoActive)]);
    b.tell(|t| t.qso_active_changed(false));
    b.tell(|t| t.set_tune(outside));
    assert_eq!(b.transmit.refusal(), Some(Busy));
    assert_eq!(b.journal(), [refused(ForTune, Busy)]);
    b.tell(|t| t.message_to_send_changed(None, false, None));
    assert_eq!(b.take(), [Call::Need(None)]);
    b.tell(|t| t.set_tune(outside));
    assert_eq!(b.transmit.refusal(), Some(FrequencyOutOfRange));
    assert_eq!(b.journal(), [refused(ForTune, FrequencyOutOfRange)]);
    b.tell(|t| t.slice_live_changed(false));
    b.tell(|t| t.set_tune(tune(None)));
    b.tell(|t| t.find_level(FindLevel));
    assert_eq!(
        b.journal(),
        [
            ended(ForTune, SliceNotLive),
            ended(ForLevelFinding, SliceNotLive)
        ]
    );
    assert_eq!(b.transmit.refusal(), Some(FrequencyOutOfRange));
    b.tell(|t| t.slice_live_changed(true));
    assert!(!b.transmit.tune_on());
    assert!(b.take().is_empty());
    b.tell(|t| t.set_tune(tune(Some(highest_hz))));
    assert_eq!(b.take(), [request_for(highest_hz, ForTune)]);
}

// A halt or switch-off during the TuneCheck must prevent a late approval from keying a tone.
// Proves: TC-111-025
#[test]
fn a_waiting_tune_can_be_cancelled_before_permission_or_approval() {
    let mut b = Bench::new(Ft8);
    b.tell(|t| t.transmit_allowed_changed(false));
    assert_eq!(b.take(), [Call::HaltAudio, Call::Release { at_halt: true }]);
    b.tell(|t| t.find_level(FindLevel));
    assert!(b.transmit.tune_on());
    assert!(b.take().is_empty());
    b.only(|t| t.transmit_allowed_changed(false));
    assert_eq!(b.take(), [Call::HaltAudio, Call::Release { at_halt: true }]);
    assert!(!b.transmit.tune_on());
    assert_eq!(b.journal(), [ended(ForLevelFinding, Halted)]);
    b.tell(|t| t.set_tune(tune(None)));
    assert!(b.transmit.tune_on());
    assert!(b.take().is_empty());
    b.tell(|t| t.transmit_allowed_changed(true));
    assert_eq!(b.take(), [request_for(1500.0, ForTune)]);
    b.tell(off);
    assert_eq!(b.take(), [Call::HaltAudio, RELEASE]);
    b.approve(0);
    assert_eq!(b.take(), [RELEASE]);
    b.tell(off);
    assert!(b.take().is_empty());
    assert!(!b.transmit.tune_on());
    assert_eq!(b.journal(), [ended(ForTune, SwitchedOff)]);
}

// A forgotten Tune must stop after 90 seconds of sound even if the PC clock moves backwards.
// Proves: TC-111-025
#[test]
fn the_watchdog_counts_from_audio_start_and_keeps_the_frequency_fixed() {
    let mut b = Bench::new(Ft8);
    b.tell(|t| t.set_tune(tune(Some(2100.0))));
    assert_eq!(b.take(), [request_for(2100.0, ForTune)]);
    b.pass(91_000);
    b.only(Transmit::run);
    assert_eq!(b.transmit.tune_remaining_seconds(), 0);
    assert!(b.transmit.tune_on() && !b.transmit.on_air());
    b.approve(500);
    b.pass(2000);
    b.only(Transmit::run);
    assert_eq!(b.take(), [Call::Tone { hz: 1600.0 }]);
    assert_eq!(b.transmit.tune_remaining_seconds(), 0);
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(b.transmit.tune_remaining_seconds(), 90);
    b.pass(1001);
    b.adjust_clock(-60_000);
    b.tell(|t| {
        t.set_tx_offset_by_waterfall(SetTxOffset {
            frequency_hz: LOWEST_HZ,
        })
    });
    assert_eq!(b.transmit.tx_offset_hz(), LOWEST_HZ);
    b.tell(|t| t.set_tune(tune(None)));
    assert_eq!(b.transmit.refusal(), Some(Busy));
    assert_eq!(b.transmit.tune_remaining_seconds(), 89);
    b.pass(88_998);
    b.only(Transmit::run);
    assert!(b.transmit.tune_on() && b.transmit.on_air());
    assert_eq!(b.transmit.tune_remaining_seconds(), 1);
    assert!(b.take().is_empty());
    b.pass(1);
    b.only(Transmit::run);
    assert_eq!(b.take(), [Call::HaltAudio, RELEASE]);
    assert_eq!(b.transmit.tune_remaining_seconds(), 0);
    assert!(!b.transmit.tune_on() && !b.transmit.on_air());
    assert_eq!(
        b.journal(),
        [
            Entry::Approved(ForTune),
            refused(ForTune, Busy),
            ended(ForTune, TimeLimit)
        ]
    );
}

// A failed check or an SWRFault must end the tone immediately and identify the cause.
// Proves: TC-111-025
#[test]
fn the_twin_can_refuse_before_sound_or_end_a_running_level_finding() {
    let mut b = Bench::new(Ft8);
    b.tell(|t| t.set_tune(tune(None)));
    assert_eq!(b.take(), [request_for(1500.0, ForTune)]);
    let reason = TransmitterRefusal::RadioNotReady;
    b.only(|t| t.transmitter_refused(TransmitterRefused { reason }));
    assert_eq!(b.take(), [Call::HaltAudio, RELEASE]);
    assert_eq!(b.transmit.refusal(), Some(NotApproved));
    assert_eq!(b.transmit.transmitter_refusal(), Some(reason));
    assert!(!b.transmit.tune_on());
    assert_eq!(b.journal(), [denied(ForTune, reason)]);
    b.tell(|t| t.find_level(FindLevel));
    assert_eq!(b.take(), [request_for(1500.0, ForLevelFinding)]);
    b.approve(0);
    assert_eq!(b.take(), [Call::Tone { hz: 1500.0 }]);
    assert_eq!(b.transmit.transmitter_refusal(), None);
    assert_eq!(b.transmit.refusal(), Some(NotApproved));
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(b.transmit.refusal(), None);
    let reason = TransmitterRefusal::SwrFaultLasts;
    b.only(|t| t.transmitter_refused(TransmitterRefused { reason }));
    assert_eq!(b.take(), [Call::HaltAudio, RELEASE]);
    assert!(!b.transmit.tune_on() && !b.transmit.on_air());
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(b.transmit.transmitter_refusal(), Some(reason));
    assert_eq!(
        b.journal(),
        [
            Entry::Approved(ForLevelFinding),
            denied(ForLevelFinding, reason)
        ]
    );
}

// A message due during Tune must miss that turn so switching the tone off cannot start a call.
// Proves: TC-111-025
#[test]
fn a_running_tone_takes_precedence_over_an_unsynchronized_message() {
    let mut b = Bench::new(Ft4);
    b.tell(|t| t.set_tune(tune(Some(LOWEST_HZ))));
    b.approve(0);
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(
        b.take(),
        [
            request_for(LOWEST_HZ, ForTune),
            Call::Tone { hz: LOWEST_HZ }
        ]
    );
    b.message(TEXT);
    b.unsynchronize();
    b.to(0);
    assert_eq!(b.take(), [Call::Need(Some(TransmitterNeed::ForQso))]);
    assert_eq!(b.transmit.refusal(), Some(Busy));
    assert!(b.transmit.tune_on() && b.transmit.on_air());
    b.tell(off);
    assert_eq!(b.take(), [Call::HaltAudio, RELEASE]);
    assert!(!b.transmit.tune_on() && !b.transmit.on_air());
    b.to(5000);
    assert!(b.take().is_empty());
    assert_eq!(
        b.journal(),
        [
            Entry::Approved(ForTune),
            refused(ForMessage, Busy),
            ended(ForTune, SwitchedOff)
        ]
    );
}

// An operator halt must silence a playing tone before any further clock tick or radio reply.
// Proves: TC-111-025
#[test]
fn a_halt_during_tune_stops_the_countdown_and_releases_at_once() {
    let mut b = Bench::new(Ft8);
    b.tell(|t| t.set_tune(tune(None)));
    b.approve(0);
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(
        b.take(),
        [request_for(1500.0, ForTune), Call::Tone { hz: 1500.0 }]
    );
    assert_eq!(b.transmit.tune_remaining_seconds(), 90);
    b.only(|t| t.transmit_allowed_changed(false));
    assert_eq!(b.take(), [Call::HaltAudio, Call::Release { at_halt: true }]);
    assert!(!b.transmit.tune_on() && !b.transmit.on_air());
    assert_eq!(b.transmit.tune_remaining_seconds(), 0);
    b.tell(|t| t.audio_started(AudioStarted));
    b.tell(|t| t.transmit_allowed_changed(true));
    assert!(b.take().is_empty());
    assert_eq!(
        b.journal(),
        [Entry::Approved(ForTune), ended(ForTune, Halted)]
    );
}
