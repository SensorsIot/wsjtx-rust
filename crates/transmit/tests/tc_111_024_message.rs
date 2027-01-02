//! The message, permission and approval arrive independently on the radio thread.

mod common;

use common::audio::{assert_same_audio, samples_of, vector};
use common::*;
use wsjt_rust_qso::{Message, PeriodParity};
use wsjt_rust_transmit::TransmissionRefusal::*;
use wsjt_rust_transmit::TransmitEndCause::*;
use wsjt_rust_transmit::TransmitterUse::ForMessage;
use wsjt_rust_transmit::*;

const OFFSET: f64 = STORED_HZ as f64;
const LOWEST_HZ: i64 = tx_offset_range::MINIMUM_HZ;
const HIGHEST_HZ: i64 = tx_offset_range::MAXIMUM_HZ;
const CQ: &str = "CQ K1ABC FN42";
const HALT: Call = Call::Release { at_halt: true };

fn offset(frequency_hz: f64) -> SetTxOffset {
    SetTxOffset { frequency_hz }
}

// A saved frequency and a waiting CQ must never put a fresh OwnStation on the air by themselves.
// Proves: TC-111-024
#[test]
fn a_message_needs_permission_and_approval() {
    let mut b = Bench::at_start(Ft8, None);
    assert_eq!(b.transmit.tx_offset_hz(), 1500.0);
    assert!(!b.transmit.on_air() && !b.transmit.tune_on());
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(b.transmit.transmitter_refusal(), None);
    b.tell(|t| t.own_parity_changed(PeriodParity::Even));
    b.tell(|t| t.slice_live_changed(true));
    b.to(0);
    b.tell(|t| t.message_to_send_changed(Some(CQ.into()), false, None));
    b.to(500);
    assert_eq!(b.take(), [Call::Need(Some(TransmitterNeed::ForCq))]);
    b.message(TEXT);
    assert_eq!(b.take(), [Call::Need(Some(TransmitterNeed::ForQso))]);
    b.tell(|t| t.transmit_allowed_changed(true));
    b.to(1000);
    assert_eq!(b.take_course(), [request(1500.0)]);
    b.tell(|t| t.message_to_send_changed(None, false, None));
    assert_eq!(b.take(), [Call::Need(None), RELEASE]);
    b.approve(0);
    assert_eq!(b.take(), [RELEASE]);
    assert!(!b.transmit.on_air());
    b.to(30_500);
    assert!(b.take().is_empty());
    assert_eq!(b.journal(), [ended(ForMessage, MessageGone)]);
}

// A change of turn or OperatingMode must cancel the old plan before it can collide with a reply.
// Proves: TC-111-024
#[test]
fn a_changed_period_returns_even_an_approved_request() {
    let mut b = Bench::sending(Ft8);
    b.to(0);
    b.approve(0);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.tell(|t| t.own_parity_changed(PeriodParity::Odd));
    assert_eq!(b.take(), [RELEASE]);
    assert!(!b.transmit.on_air());
    b.to(15_000);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.tell(|t| t.operating_mode_changed(Ft4));
    b.to(15_500);
    assert_eq!(b.take(), [RELEASE]);
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(
        b.journal(),
        [
            Entry::Approved(ForMessage),
            ended(ForMessage, MessageGone),
            ended(ForMessage, MessageGone)
        ]
    );
}

// The listener, QSO and journal must agree on the message even when the operator changes it.
// Proves: TC-111-024
#[test]
fn handoff_fixes_the_message_and_an_end_waiting_before_timeout_counts_once() {
    let mut b = Bench::sending(Ft8);
    b.to(0);
    b.approve(0);
    assert!(b.transmit.on_air());
    assert_eq!(b.take_course(), [request(OFFSET)]);
    assert_eq!(b.journal(), [Entry::Approved(ForMessage)]);
    b.message(CQ);
    b.tell(|t| t.set_tx_offset_by_qso(offset(LOWEST_HZ as f64)));
    b.to(499);
    assert!(b.take().is_empty());
    b.to(500);
    assert_eq!(
        b.take(),
        [Call::Packed(CQ.into()), Call::Waveform { skip_samples: 0 }]
    );
    let waveform = b.waveforms().pop().unwrap();
    assert_same_audio(
        &waveform.samples,
        &samples_of(Ft8, &vector(Ft8, CQ).tones, LOWEST_HZ as f64),
        CQ,
    );

    b.message(TEXT);
    b.tell(|t| t.message_to_send_changed(None, false, None));
    b.tell(|t| t.own_parity_changed(PeriodParity::Odd));
    b.tell(|t| t.operating_mode_changed(Ft4));
    assert_eq!(b.take(), [Call::Need(None)]);
    let sent = Message {
        content: CQ.into(),
        frequency_hz: LOWEST_HZ as f64,
        period_start_ms: T0,
        snr_db: None,
    };
    b.tell(|t| t.audio_started(AudioStarted));
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(
        b.take(),
        [Call::Started(sent.clone()), Call::Sent(sent.clone())]
    );
    assert_eq!(b.journal(), [Entry::Sent(sent)]);
    b.pass(14_000);
    b.tell(|t| t.audio_ended(AudioEnded));
    b.tell(|t| t.audio_ended(AudioEnded));
    assert_eq!(b.take(), [RELEASE]);
    assert_eq!(b.journal(), [ended(ForMessage, RanToEnd)]);
    assert!(!b.transmit.on_air());
}

// While the OwnStation listens for what can end its QSO (the Fox's RR73, or the answer to its last
// call), no other OwnStation may transmit over it, and its own transmitter must stay off until it
// is known what to send.
// Proves: TC-111-024
#[test]
fn a_message_withdrawn_while_the_end_is_pending_keeps_the_need_and_asks_for_nothing() {
    let mut b = Bench::on_the_air(Ft8);
    b.take();
    b.journal();
    b.tell(|t| t.message_to_send_changed(None, true, Some(HIS.into())));
    b.to(13_140);
    assert!(
        b.transmit.on_air(),
        "what is on the air goes out to its end"
    );
    b.tell(|t| t.audio_ended(AudioEnded));
    assert_eq!(
        b.take(),
        [RELEASE],
        "the transmission ends as every other, and the need stays"
    );
    assert_eq!(b.journal(), [ended(ForMessage, RanToEnd)]);

    // His whole period and the start of the next own one.
    b.to(31_000);
    assert_eq!(
        b.take(),
        [],
        "it still needs the transmitter for the QSO and does not ask for it"
    );
    b.tell(|t| t.message_to_send_changed(None, false, None));
    assert_eq!(
        b.take(),
        [Call::Need(None)],
        "with the QSO ended, it leaves the transmitter to the others"
    );
}

// A split already set at the radio must keep the message on frequency through an offset change, and
// the operator must get off a disturbed frequency with the next one, also while Auto is on.
// Proves: TC-111-024
#[test]
fn split_uses_the_requested_offset_and_the_next_call_uses_the_new_one() {
    const OPERATORS_HZ: f64 = 1200.0;
    let mut b = Bench::sending(Ft8);
    b.tell(|t| t.auto_on_changed(true));
    b.tell(|t| t.set_tx_offset_by_waterfall(offset(2400.0)));
    b.to(0);
    assert_eq!(b.take_course(), [request(2400.0)]);
    b.tell(|t| t.set_tx_offset_by_auto(offset(HIGHEST_HZ as f64)));
    b.tell(|t| t.set_tx_offset_by_qso(offset(HIGHEST_HZ as f64 + 1.0)));
    b.tell(|t| t.set_tx_offset_by_auto(offset(LOWEST_HZ as f64 - 1.0)));
    assert_eq!(b.transmit.tx_offset_hz(), HIGHEST_HZ as f64);
    b.tell(|t| t.set_tx_offset_by_waterfall(offset(OPERATORS_HZ)));
    assert_eq!(
        b.transmit.tx_offset_hz(),
        OPERATORS_HZ,
        "with Auto on the operator moves it from the waterfall"
    );
    b.approve(500);
    b.to(500);
    assert_eq!(b.take_course(), [Call::Waveform { skip_samples: 0 }]);
    let packed = wsjt_rust_receive::pack_text(TEXT, &b.table()).unwrap();
    let tones = wsjt_rust_receive::tones(Ft8, &packed.bits);
    assert_same_audio(
        &b.waveforms()[0].samples,
        &samples_of(Ft8, &tones, 1900.0),
        TEXT,
    );
    b.tell(|t| t.audio_started(AudioStarted));
    let sent = Message {
        content: TEXT.into(),
        frequency_hz: 2400.0,
        period_start_ms: T0,
        snr_db: None,
    };
    assert_eq!(b.take(), [Call::Started(sent.clone()), Call::Sent(sent)]);
    b.to(13_140);
    b.tell(|t| t.audio_ended(AudioEnded));
    assert_eq!(b.take(), [RELEASE]);
    b.to(30_000);
    assert_eq!(b.take_course(), [request(OPERATORS_HZ)]);
}

// A saved offset above the range must still get the OwnStation on the air, where others hear it.
// Proves: TC-111-024
#[test]
fn a_saved_offset_above_the_range_starts_and_transmits_at_its_upper_end() {
    let mut b = Bench::at_start(Ft8, Some(5000));
    assert_eq!(b.transmit.tx_offset_hz(), HIGHEST_HZ as f64);
    b.tell(|t| t.slice_live_changed(true));
    b.tell(|t| t.own_parity_changed(PeriodParity::Even));
    b.tell(|t| t.transmit_allowed_changed(true));
    b.message(CQ);
    b.take();
    b.to(0);
    b.approve(0);
    b.to(500);
    assert_eq!(
        b.take_course(),
        [
            request(HIGHEST_HZ as f64),
            Call::Waveform { skip_samples: 0 }
        ]
    );
    assert_same_audio(
        &b.waveforms()[0].samples,
        &samples_of(Ft8, &vector(Ft8, CQ).tones, HIGHEST_HZ as f64),
        CQ,
    );
}

// A shift outside the passband must release the transmitter without sending even one sample.
// Proves: TC-111-024
#[test]
fn a_bad_shift_is_refused_and_the_next_own_period_can_recover() {
    let mut b = Bench::sending(Ft4);
    b.to(0);
    b.approve(STORED_HZ - (LOWEST_HZ - 1));
    b.to(300);
    assert_eq!(b.take_course(), [request(OFFSET), RELEASE]);
    assert_eq!(b.transmit.refusal(), Some(FrequencyOutOfRange));
    assert!(!b.transmit.on_air());
    assert_eq!(
        b.journal(),
        [
            Entry::Approved(ForMessage),
            refused(ForMessage, FrequencyOutOfRange)
        ]
    );
    b.to(15_000);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.approve(STORED_HZ - (HIGHEST_HZ + 1));
    b.to(15_300);
    assert_eq!(b.take(), [RELEASE]);
    assert_eq!(b.transmit.refusal(), Some(FrequencyOutOfRange));
    b.to(30_000);
    b.approve(STORED_HZ - LOWEST_HZ);
    b.to(30_300);
    assert_eq!(
        b.take_course(),
        [request(OFFSET), Call::Waveform { skip_samples: 0 }]
    );
    assert_eq!(b.transmit.refusal(), Some(FrequencyOutOfRange));
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(b.transmit.refusal(), None);
}

// A bad edit must silence the prepared message and show the operator the packing error first.
// Proves: TC-111-024
#[test]
fn an_unencodable_edit_precedes_a_bad_shift() {
    let mut b = Bench::sending(Ft8);
    b.to(0);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.message("<INVALID!");
    b.approve(STORED_HZ);
    b.to(500);
    assert_eq!(b.take(), [RELEASE]);
    assert_eq!(b.transmit.refusal(), Some(PackRefused));
    assert_eq!(
        b.journal(),
        [
            Entry::Approved(ForMessage),
            refused(ForMessage, PackRefused)
        ]
    );
}

// Loss of synchronization after approval must still stop the call before audio leaves the
// OwnStation.
// Proves: TC-111-024
#[test]
fn the_last_time_check_precedes_packing_and_frequency_checks() {
    let mut b = Bench::sending(Ft4);
    b.to(0);
    b.approve(0);
    b.message("<INVALID!");
    b.unsynchronize();
    b.to(300);
    assert_eq!(b.take_course(), [request(OFFSET), RELEASE]);
    assert_eq!(b.transmit.refusal(), Some(ShackTimeNotSynchronized));
    assert_eq!(
        b.journal(),
        [
            Entry::Approved(ForMessage),
            refused(ForMessage, ShackTimeNotSynchronized)
        ]
    );
}

// A halt must silence even queued audio and repeat the release if the radio may still be keyed.
// Proves: TC-111-024
#[test]
fn a_halt_discards_pending_audio_and_late_callbacks() {
    let mut b = Bench::sending(Ft4);
    b.to(0);
    b.approve(0);
    b.to(300);
    assert_eq!(
        b.take_course(),
        [request(OFFSET), Call::Waveform { skip_samples: 0 }]
    );
    b.only(|t| t.transmit_allowed_changed(false));
    assert_eq!(b.take(), [Call::HaltAudio, HALT]);
    assert!(!b.transmit.on_air());
    b.only(|t| t.transmit_allowed_changed(false));
    assert_eq!(b.take(), [Call::HaltAudio, HALT]);
    b.tell(|t| {
        t.transmitter_refused(TransmitterRefused {
            reason: TransmitterRefusal::RadioNotReady,
        })
    });
    b.tell(|t| t.audio_started(AudioStarted));
    b.tell(|t| t.audio_ended(AudioEnded));
    b.to(15_000);
    assert!(b.take().is_empty());
    assert_eq!(
        b.journal(),
        [Entry::Approved(ForMessage), ended(ForMessage, Halted)]
    );
}

// A fault must stop a playing message immediately, and the operator must see its reason.
// Proves: TC-111-024
#[test]
fn refusal_before_and_after_the_first_sample_has_distinct_consequences() {
    let mut b = Bench::sending(Ft4);
    b.to(0);
    let reason = TransmitterRefusal::RadioNotReady;
    b.only(|t| t.transmitter_refused(TransmitterRefused { reason }));
    assert_eq!(b.take_course(), [request(OFFSET), Call::HaltAudio]);
    assert_eq!(b.transmit.refusal(), Some(NotApproved));
    assert_eq!(b.transmit.transmitter_refusal(), Some(reason));
    assert_eq!(b.journal(), [denied(ForMessage, reason)]);
    b.to(15_000);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.approve(0);
    assert_eq!(b.transmit.transmitter_refusal(), None);
    assert_eq!(b.transmit.refusal(), Some(NotApproved));
    b.to(15_300);
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(b.transmit.refusal(), None);
    assert!(matches!(
        b.take().as_slice(),
        [Call::Waveform { .. }, Call::Started(_), Call::Sent(_)]
    ));
    let reason = TransmitterRefusal::SwrFaultLasts;
    b.only(|t| t.transmitter_refused(TransmitterRefused { reason }));
    assert_eq!(b.take(), [Call::HaltAudio]);
    assert!(!b.transmit.on_air());
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(b.transmit.transmitter_refusal(), Some(reason));
    b.tell(|t| t.audio_ended(AudioEnded));
    assert!(b.take().is_empty());
    assert!(
        matches!(b.journal().as_slice(), [Entry::Approved(ForMessage), Entry::Sent(_), end] if *end == denied(ForMessage, reason))
    );
}

// A missing audio callback must never hold the transmitter past the original release deadline.
// Proves: TC-111-024
#[test]
fn late_approval_and_clock_changes_cannot_extend_either_release_deadline() {
    for mode in [Ft8, Ft4] {
        let mut b = Bench::sending(mode);
        b.to(0);
        b.adjust_clock(-100);
        let (delay, deadline) = if mode == Ft8 {
            (500, 14_140)
        } else {
            (300, 6340)
        };
        b.to(delay + 100);
        b.approve(0);
        assert_eq!(
            b.take_course(),
            [request(OFFSET), Call::Waveform { skip_samples: 4800 }]
        );
        if mode == Ft8 {
            b.to(delay + 200);
            b.tell(|t| t.audio_started(AudioStarted));
            assert!(matches!(
                b.take().as_slice(),
                [Call::Started(_), Call::Sent(_)]
            ));
            assert!(matches!(
                b.journal().as_slice(),
                [Entry::Approved(ForMessage), Entry::Sent(_)]
            ));
        } else {
            assert_eq!(b.journal(), [Entry::Approved(ForMessage)]);
        }
        b.to(deadline - 1);
        assert!(b.take().is_empty());
        assert!(b.transmit.on_air());
        b.to(deadline);
        assert_eq!(b.take(), [Call::HaltAudio, RELEASE]);
        assert!(!b.transmit.on_air());
        b.tell(|t| t.audio_started(AudioStarted));
        b.tell(|t| t.audio_ended(AudioEnded));
        assert!(b.take().is_empty());
        assert_eq!(b.journal(), [ended(ForMessage, TimeLimit)]);
    }
}

// A halt during playback must cut the message at once and count as a halt, also when the end of its
// audio is told afterwards; the OwnStation must be able to transmit again in its next own period.
// Proves: TC-111-024
#[test]
fn a_halt_during_playback_cuts_the_message_and_the_late_end_of_its_audio_changes_nothing() {
    let mut b = Bench::on_the_air(Ft8);
    assert!(matches!(
        b.take().as_slice(),
        [Call::Started(_), Call::Sent(_)]
    ));
    assert!(matches!(
        b.journal().as_slice(),
        [Entry::Approved(ForMessage), Entry::Sent(_)]
    ));
    b.only(|t| t.transmit_allowed_changed(false));
    assert_eq!(b.take(), [Call::HaltAudio, HALT]);
    assert!(!b.transmit.on_air());
    b.tell(|t| t.audio_ended(AudioEnded));
    b.tell(|t| t.operating_mode_changed(Ft4));
    b.tell(|t| t.transmit_allowed_changed(true));
    b.to(14_999);
    assert!(b.take().is_empty());
    assert_eq!(b.journal(), [ended(ForMessage, Halted)]);
    b.to(15_000);
    assert_eq!(b.take_course(), [request(OFFSET)]);
}

// A late approval must miss the whole turn even if the clock steps back into the StartWindow.
// Proves: TC-111-024
#[test]
fn the_ft8_cutoff_cannot_be_reopened_by_a_clock_correction() {
    let mut b = Bench::sending(Ft8);
    b.to(0);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.to(11_250);
    b.approve(0);
    assert_eq!(b.take(), [RELEASE]);
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(
        b.journal(),
        [Entry::Approved(ForMessage), ended(ForMessage, TooLate)]
    );
    b.adjust_clock(-1000);
    b.only(Transmit::run);
    assert!(b.take().is_empty());
    b.to(31_000);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.to(42_249);
    b.approve(0);
    assert_eq!(
        b.take(),
        [Call::Waveform {
            skip_samples: 10_749 * 48
        }]
    );
}

// A slow waveform calculation must never send an empty FT4 frame after its last sample is gone.
// Proves: TC-111-024
#[test]
fn rebuilding_for_split_can_use_up_the_last_sample() {
    let mut b = Bench::sending(Ft4);
    b.to(5339);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.approve_with_work(-500, 1);
    assert_eq!(b.take(), [RELEASE]);
    assert!(!b.transmit.on_air());
    assert_eq!(b.transmit.refusal(), None);
    assert_eq!(
        b.journal(),
        [Entry::Approved(ForMessage), ended(ForMessage, TooLate)]
    );
    b.to(15_000);
    assert_eq!(b.take_course(), [request(OFFSET)]);
}
