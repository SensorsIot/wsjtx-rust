//! The real controller with a controlled clock, radio and audio endpoints.
mod common;

use common::radio::{Does, X};
use common::{power, Event, Setup, World, A, B, C, DIAL_20M_FT8, IN, OUT};
use wsjt_rust_radiocontroller::{
    BandRefusal, ExchangeFailure, HaltCause, LevelMode, LevelWarning, RadioNotReady, SetAudioDrive,
    SetTxPower, SplitOperation,
};
use wsjt_rust_transmit::TransmitterNeed::ForQso;
use wsjt_rust_transmit::TransmitterRefusal::{
    OtherStationTransmits, RadioNotReady as NotReady, SwrFaultLasts,
};
use wsjt_rust_transmit::TransmitterUse::{ForMessage, ForTune};

fn shifted() -> World {
    let setup = Setup::cat().with(|s| s.split = SplitOperation::FakeIt);
    let mut w = World::linked(setup.direct());
    let mark = w.mark();
    w.request_at(A, ForMessage, 2400.0);
    assert_eq!(w.approvals(mark, A), [500]);
    w.until_keyed();
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_20M_FT8 + 500.0);
    assert_eq!(w.slice(A).actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    w
}

// After a refused release the dial must stay put until PTT is off or the signal moves on air.
// Proves: TC-009-024
#[test]
fn fake_it_waits_for_the_second_release() {
    let mut w = shifted();
    let mark = w.mark();
    w.radio
        .once(X::Release, Does::Fails(ExchangeFailure::Rejected));
    w.release(A, false);
    w.until("the second release", 1000, |w| {
        w.count(mark, X::Release) == 2
    });
    assert_eq!(w.count(mark, X::SetFrequency), 0);
    w.until_released();
    w.until("restored dial", 1000, |w| {
        w.radio.state.borrow().dial_hz == DIAL_20M_FT8
    });
    assert_eq!(
        w.kinds_of(mark, &[X::Release, X::ReadTransmitting, X::SetFrequency]),
        [X::Release, X::Release, X::ReadTransmitting, X::SetFrequency]
    );
    assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed]);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
}

// A refused key must return the receiver to the frequency where the operator was listening.
// Proves: TC-009-024
#[test]
fn a_failed_key_undoes_the_shift() {
    let mut w = World::linked(
        Setup::cat()
            .with(|s| s.split = SplitOperation::FakeIt)
            .direct(),
    );
    w.radio.once(X::Key, Does::Fails(ExchangeFailure::Rejected));
    let mark = w.mark();
    w.request_at(A, ForMessage, 2400.0);
    // Check before the next ordinary poll could hide a missed restoration.
    w.run_ms(350);
    assert_eq!(
        w.kinds_of(mark, &[X::SetFrequency, X::Key, X::Release]),
        [X::SetFrequency, X::Key, X::Release, X::SetFrequency]
    );
    assert!(!w.radio.transmitting());
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_20M_FT8);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
}

// Closing during a shifted message must release first and leave the radio on the receive dial.
// Proves: TC-009-024
#[test]
fn shutdown_restores_the_dial_before_closing() {
    let mut w = shifted();
    let mark = w.mark();
    w.shack_ends();
    w.until("closed link", 2000, |w| w.rc.link_closed());
    assert_eq!(w.kinds(mark), [X::Release, X::SetFrequency, X::Close]);
    assert!(!w.radio.transmitting());
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_20M_FT8);
    for x in [X::Release, X::SetFrequency] {
        let bounds = w.bounds_of(mark, x)[0];
        assert_eq!(bounds.exchange_max_ms, 250);
        assert!(bounds.answer_max_ms <= 250);
    }
}

fn power_request(w: &mut World, power_pct: i64) {
    w.rc.set_tx_power(SetTxPower {
        band: "20m".into(),
        power_pct,
    });
    w.pump();
}

// An invalid power entry must leave both the radio and the next start at the chosen safe power.
// Proves: TC-044-036
#[test]
fn invalid_power_never_reaches_the_radio_or_settings() {
    let mut w = World::linked(Setup::cat().direct());
    power_request(&mut w, 10);
    w.until("ten percent", 1000, |w| {
        w.twin().actual_power_pct == Some(10)
    });
    let mark = w.mark();
    for pct in [0, 101] {
        power_request(&mut w, pct);
        w.run_ms(600);
        assert_eq!(w.settings.kept_tx_powers, [power("20m", 10)]);
        assert!(w.twin().tx_powers.contains(&power("20m", 10)));
        assert_eq!(w.count(mark, X::SetOutputPower), 0);
        assert_eq!(w.radio.state.borrow().output_power, 0.1);
    }
}

// A radio that acknowledges a lower power but stays at full power must never get the waiting key.
// Proves: TC-044-036
#[test]
fn unconfirmed_power_blocks_a_waiting_message() {
    let mut w = World::linked(Setup::cat().direct());
    let mark = w.mark();
    w.radio.once(X::SetOutputPower, Does::TakesOnly);
    power_request(&mut w, 10);
    w.until("power change", 1000, |w| w.radio.in_work(X::SetOutputPower));
    w.request(A, ForMessage);
    assert!(w.approved(A));
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::Key), 0);
    assert_eq!(w.twin().actual_power_pct, Some(100));
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
    assert_eq!(w.not_ready(), [RadioNotReady::ValueNotSetBack]);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert!(!w.radio.transmitting());
}

// Drive outside the manual range must neither overdrive the radio nor silence the next message.
// Proves: TC-044-036
#[test]
fn manual_drive_stays_within_full_scale_and_the_lower_limit() {
    let mut w = World::linked(Setup::cat().direct());
    w.radio.set(|r| r.alc = None);
    w.tone_for(A, ForTune);
    w.until("manual drive", 1000, |w| {
        w.twin().level_mode == LevelMode::Manual
    });
    w.release(A, false);
    w.until_released();
    for (drive_db, kept) in [(-40, -40), (1, -40), (0, 0), (-41, 0)] {
        w.rc.set_audio_drive(SetAudioDrive {
            band: "20m".into(),
            drive_db,
        });
        w.pump();
        assert_eq!(w.settings.kept_common_audio_drive, kept);
        assert_eq!(
            w.twin()
                .audio_drives
                .iter()
                .find(|d| d.band == "20m")
                .unwrap()
                .drive_db,
            kept
        );
    }
}

// Losing receive audio lets the current message finish but must prevent a new blind transmission.
// Proves: TC-009-025
#[test]
fn missing_input_blocks_the_next_message() {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    w.waveform(A, 1000, 0);
    w.name_input(None);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    assert!(w.approved(A));
    w.until("end of the message", 1500, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
    w.release(A, false);
    w.until_released();
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.count(mark, X::Key), 0);
    w.name_input(Some(IN));
    w.until_ready();
    assert_eq!(w.halt_causes(mark), []);
}

// A disconnected output must release PTT and must never replay the unfinished message on return.
// Proves: TC-009-025
#[test]
fn output_loss_revokes_approval_and_discards_audio() {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    w.waveform(A, 2000, 0);
    w.run_ms(200);
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 1);
    w.name_output(None);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.until_released();
    assert!(!w.radio.transmitting());
    w.name_output(Some(OUT));
    w.until_ready();
    w.run_ms(2100);
    assert_eq!(w.count(mark, X::Key), 0);
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
    w.output.last(|s| {
        let heard = s.heard(0);
        assert!(!heard.is_empty() && heard.iter().all(|x| *x == 0.0));
    });
}

// A listening QSO must keep its turn and the next caller must not be overtaken by another
// OwnStation.
// Proves: TC-009-026
#[test]
fn a_qso_holds_the_transmitter_then_waiters_go_in_order() {
    let mut w = World::linked(Setup::flex(3).direct());
    for own_station in [A, B, C] {
        w.need(own_station, Some(ForQso));
    }
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    w.request(B, ForMessage);
    assert_eq!(w.refusals(mark, B), [OtherStationTransmits]);
    w.release(A, false);
    w.until_released();
    w.request(C, ForMessage);
    assert_eq!(w.refusals(mark, C), [OtherStationTransmits]);
    w.need(A, None);
    w.request(C, ForMessage);
    assert_eq!(w.refusals(mark, C), [OtherStationTransmits; 2]);
    w.keyed_for(B, ForMessage);
    assert_eq!(w.twin().current_slice, Some(B));
    w.release(B, false);
    w.until_released();
    w.need(B, None);
    w.keyed_for(C, ForMessage);
    assert_eq!(w.twin().current_slice, Some(C));
    w.release(C, false);
    w.until_released();
}

// A halt before PTT confirmation must leave no queued signal that could escape after the halt.
// Proves: TC-009-027
#[test]
fn audio_waiting_for_a_key_is_cancelled_by_halt() {
    let mut w = World::linked(Setup::cat().direct());
    let mark = w.mark();
    w.request(A, ForMessage);
    w.waveform(A, 1500, 0);
    w.until("key command", 1000, |w| w.radio.in_work(X::Key));
    w.run_ms(50);
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0);
    w.halt_transmitter();
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::Release), 1);
    assert!(!w.radio.transmitting());
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0);
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
    w.output
        .last(|s| assert!(s.heard(0).iter().all(|x| *x == 0.0)));
}

// After high SWR the operator must prove the requested level safe before any band can send again.
// Proves: TC-044-037
#[test]
fn swr_recovery_needs_a_clean_reading_at_the_requested_level() {
    let mut w = World::linked(
        Setup::cat()
            .with(|s| s.kept_common_audio_drive = -28)
            .direct(),
    );
    w.radio.set(|r| {
        r.swr = Some(3.0);
        r.alc = None;
    });
    let mark = w.mark();
    w.tone_for(A, ForTune);
    w.until("SWR halt", 1000, |w| {
        w.twin().warnings.contains(&LevelWarning::SwrFault)
    });
    w.until_released();
    assert_eq!(w.halt_causes(mark), [HaltCause::SwrFault]);
    assert!(!w.radio.transmitting());
    w.release(A, true);
    w.choose_band(A, "40m");
    assert_eq!(w.slice(A).band.as_deref(), Some("40m"));
    let blocked = w.mark();
    w.request(A, ForMessage);
    assert_eq!(w.refusals(blocked, A), [SwrFaultLasts]);
    w.radio.set(|r| r.swr = None);
    w.tone_for(A, ForTune);
    w.run_ms(900);
    assert_eq!(w.twin().tone_level, Some(-30));
    assert!(w.twin().warnings.contains(&LevelWarning::SwrFault));
    w.radio.set(|r| r.swr = Some(2.9));
    for level in [-29, -28] {
        w.until("safe step", 1000, |w| w.twin().tone_level == Some(level));
        assert!(w.twin().warnings.contains(&LevelWarning::SwrFault));
    }
    w.until("safe at the requested level", 1000, |w| {
        !w.twin().warnings.contains(&LevelWarning::SwrFault)
    });
    assert!(w.radio.transmitting());
    w.release(A, false);
    w.until_released();
    w.keyed_for(A, ForMessage);
    w.release(A, false);
    w.until_released();
}

// A lost meter reading during recovery must stop the tone before it can rise into a bad load.
// Proves: TC-044-037
#[test]
fn a_failed_recovery_reading_releases_ptt() {
    let mut w = World::linked(Setup::cat().direct());
    w.radio.set(|r| r.swr = Some(3.0));
    w.tone_for(A, ForTune);
    w.until_released();
    assert!(w.twin().warnings.contains(&LevelWarning::SwrFault));
    w.release(A, true);
    w.radio.once(X::ReadMeter, Does::NoAnswer);
    let mark = w.mark();
    w.tone_for(A, ForTune);
    w.until("meter failure", 1000, |w| w.twin().meter_read_failed);
    assert_eq!(w.refusals(mark, A), [SwrFaultLasts]);
    assert_eq!(w.twin().tone_level, None);
    w.until_released();
    assert!(w.twin().warnings.contains(&LevelWarning::SwrFault));
    assert!(!w.radio.transmitting());
}

// A band click during the TuneCheck or release must never move an about-to-be-keyed or keyed radio.
// Proves: TC-008-010
#[test]
fn a_band_change_waits_for_the_end_of_release() {
    let mut w = World::linked(Setup::cat().direct());
    w.request(A, ForTune);
    w.choose_band(A, "40m");
    assert_eq!(w.slice(A).band_refusal, Some(BandRefusal::OnAir));
    w.until_keyed();
    w.release(A, false);
    w.choose_band(A, "40m");
    assert_eq!(w.slice(A).band_refusal, Some(BandRefusal::OnAir));
    assert_eq!(w.slice(A).desired_dial_frequency_hz, Some(DIAL_20M_FT8));
    w.until_released();
    w.choose_band(A, "40m");
    assert_eq!(w.slice(A).band_refusal, None);
    assert_eq!(w.slice(A).band.as_deref(), Some("40m"));
}

// A message at the SWR limit must stop immediately even if the ALC reading is missing.
// Proves: TC-044-037
#[test]
fn unsafe_swr_during_a_message_cuts_the_audio_and_releases() {
    let mut w = World::linked(Setup::cat().direct());
    w.radio.set(|r| {
        r.alc = None;
        r.swr = Some(3.0);
    });
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    w.waveform(A, 4000, 0);
    w.until("SWR halt", 1000, |w| {
        w.halt_causes(mark) == [HaltCause::SwrFault]
    });
    assert_eq!(w.refusals(mark, A), [SwrFaultLasts]);
    let cutoff = w.output.last(|s| s.heard(0).len());
    w.until_released();
    w.run_ms(300);
    w.output.last(|s| {
        let samples = s.heard(0);
        assert!(samples[..cutoff].iter().any(|x| *x != 0.0));
        assert!(samples.len() > cutoff && samples[cutoff..].iter().all(|x| *x == 0.0));
    });
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
    assert!(!w.radio.transmitting());
}

// Persistent high ALC and SWR must warn the operator without driving the signal below its floor.
// Proves: TC-044-037
#[test]
fn warnings_count_transmissions_and_drive_stops_at_its_floor() {
    let mut w = World::linked(
        Setup::cat()
            .with(|s| s.kept_common_audio_drive = -39)
            .direct(),
    );
    w.radio.set(|r| {
        r.alc = Some(0.5);
        r.swr = Some(2.0);
    });
    for _ in 0..2 {
        w.transmission(A);
        assert_eq!(w.twin().common_audio_drive, -40);
        assert!(w.twin().warnings.is_empty());
    }
    w.transmission(A);
    assert!(w.twin().warnings.contains(&LevelWarning::AlcHigh));
    assert!(w.twin().warnings.contains(&LevelWarning::SwrHigh));
    w.radio.set(|r| {
        r.alc = Some(0.02);
        r.swr = Some(1.9);
    });
    w.transmission(A);
    assert!(w.twin().warnings.is_empty());
    assert_eq!(w.twin().common_audio_drive, -40);
}

// If the dial cannot return after release the operator must know before another message can go out.
// Proves: TC-009-024
#[test]
fn a_refused_restoration_blocks_the_next_key() {
    let mut w = shifted();
    w.radio
        .once(X::SetFrequency, Does::Fails(ExchangeFailure::Rejected));
    let mark = w.mark();
    w.release(A, false);
    w.until_released();
    w.run_ms(300);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
    assert!(w.slice(A).value_not_set_back);
    w.release(A, true);
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.run_ms(1000);
    assert_eq!(w.count(mark, X::Key), 0);
    assert!(!w.radio.transmitting());
}

// The second VFO must carry the approved shift before PTT so the signal lands on the chosen frequency.
// Proves: TC-009-017
#[test]
fn rig_split_confirms_the_second_vfo_before_ptt() {
    let mut w = World::linked(
        Setup::cat()
            .with(|s| s.split = SplitOperation::Rig)
            .direct(),
    );
    let mark = w.mark();
    w.request_at(A, ForMessage, 999.0);
    assert_eq!(w.approvals(mark, A), [-1000]);
    w.until_keyed();
    assert_eq!(
        w.kinds_of(
            mark,
            &[
                X::ReadSecondVfo,
                X::SetSecondVfo,
                X::SetSecondVfoRadioMode,
                X::Key
            ]
        ),
        [
            X::ReadSecondVfo,
            X::SetSecondVfo,
            X::ReadSecondVfo,
            X::SetSecondVfoRadioMode,
            X::Key
        ]
    );
    assert_eq!(w.radio.state.borrow().second_vfo_hz, DIAL_20M_FT8 - 1000.0);
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_20M_FT8);
    w.release(A, false);
    w.until_released();
    assert!(!w.radio.transmitting());
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_20M_FT8);
}

// A stalled output must release PTT so the radio does not remain keyed without a signal.
// Proves: TC-009-025
#[test]
fn a_stalled_tone_loses_its_approval() {
    let mut w = World::linked(Setup::cat().direct());
    w.tone_for(A, ForTune);
    let mark = w.mark();
    // Advance the controller's clock while the audio endpoint plays no frames.
    w.clock.goes_on(500);
    w.rc.run();
    w.pump();
    assert!(w.approved(A));
    w.clock.goes_on(1);
    w.rc.run();
    w.pump();
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.twin().tone_level, None);
    w.until_released();
    assert!(!w.radio.transmitting());
}
