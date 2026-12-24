//! TC-008-003 "The life of transmit and a message on the air". Base run: an FT8 message of a QSO,
//! there before its period and kept, approved, its audio started and ended in time, no halt, and
//! the PC clock left alone.

mod common;

use common::real_qso::RealQso;
use common::*;
use wsjt_rust_qso::{MoveToFreeSlot, SetTxOffset, StartCQ};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_transmit::*;

const OFFSET: f64 = STORED_HZ as f64;

fn refusals(b: &Bench) -> (Option<TransmissionRefusal>, Option<TransmitterRefusal>) {
    (b.transmit.refusal(), b.transmit.transmitter_refusal())
}

#[track_caller]
fn no_audio(b: &Bench) {
    assert!(b.waveforms().is_empty(), "no Waveform is given");
}

/// Two own periods in a row, each with the whole course of its transmission.
fn the_whole_course(mode: OperatingMode) {
    let mut b = Bench::sending(mode);
    for period_start in [0, 2 * period_ms(mode)] {
        b.to(period_start);
        assert_eq!(b.take_course(), [request(OFFSET)]);
        assert!(!b.transmit.on_air(), "not before the approval");
        b.approve(0);
        assert!(b.transmit.on_air());
        b.to(period_start + audio_delay_ms(mode));
        assert_eq!(b.take_course(), [Call::Waveform { skip_samples: 0 }]);
        b.tell(|t| t.audio_started(AudioStarted));
        let message = sent(TEXT, OFFSET, period_start);
        let mut told = b.take_course();
        told.sort_by_key(|c| matches!(c, Call::Sent(_)));
        assert_eq!(told, [Call::Started(message.clone()), Call::Sent(message)]);
        b.to(period_start + audio_delay_ms(mode) + waveform_ms(mode));
        assert!(b.transmit.on_air(), "until the release");
        assert_eq!(b.take_course(), []);
        b.end_audio();
        assert_eq!(b.take_course(), [RELEASE]);
        assert!(!b.transmit.on_air());
        assert_eq!(refusals(&b), (None, None));
    }
}

// Proves: TC-008-003-P
#[test]
fn a_kept_message_goes_out_in_each_own_period_from_the_request_to_the_release() {
    the_whole_course(Ft8);
}

// Factor: stationOperatingMode=ft4
// Proves: TC-008-003-P
#[test]
fn a_kept_ft4_message_goes_out_in_each_own_period() {
    the_whole_course(Ft4);
}

/// The text of the next transmission of this Bench, which has asked for the transmitter.
fn next_text(b: &mut Bench, period_start: i64) -> String {
    b.approve(0);
    b.to(period_start + audio_delay_ms(b.mode));
    b.tell(|t| t.audio_started(AudioStarted));
    let sent = b.take().into_iter().find_map(|c| match c {
        Call::Sent(message) => Some(message.content),
        _ => None,
    });
    sent.expect("a transmission has started")
}

// Factor: messageChangeAt=beforePeriodStart
// Proves: TC-008-003-P
#[test]
fn a_message_changed_before_the_period_start_goes_out_as_changed() {
    let mut b = Bench::sending(Ft8);
    b.message(NEXT_TEXT);
    b.to(0);
    assert_eq!(next_text(&mut b, 0), NEXT_TEXT);
}

/// Asked for and approved in the period at T0, 1 ms before transmit gives the waveform.
fn approved_before_the_waveform() -> Bench {
    let mut b = Bench::sending(Ft8);
    b.to(0);
    b.approve(0);
    b.to(audio_delay_ms(Ft8) - 1);
    b.take();
    no_audio(&b);
    b
}

/// The same 1 ms later: the waveform of TEXT is given, and AudioStarted has not come, as while
/// the transmitter twin waits for the key.
fn waveform_given_not_started() -> Bench {
    let mut b = approved_before_the_waveform();
    b.to(audio_delay_ms(Ft8));
    assert_eq!(b.take_course(), [Call::Waveform { skip_samples: 0 }]);
    b
}

/// The content of the Message transmit gives at AudioStarted.
#[track_caller]
fn sent_at_audio_started(b: &mut Bench) -> String {
    b.tell(|t| t.audio_started(AudioStarted));
    let sent = b.take().into_iter().find_map(|c| match c {
        Call::Sent(message) => Some(message.content),
        _ => None,
    });
    sent.expect("a transmission has started")
}

// Factor: messageChangeAt=beforeAudioStart
// Proves: TC-008-003-E
#[test]
fn a_message_changed_just_before_the_waveform_is_given_goes_out_as_changed_without_a_new_request() {
    let mut b = approved_before_the_waveform();
    b.message(NEXT_TEXT);
    assert_eq!(b.take_course(), [], "no new request");
    b.to(audio_delay_ms(Ft8));
    assert_eq!(b.take_course(), [Call::Waveform { skip_samples: 0 }]);
    let given = &b.waveforms()[0].samples;
    audio::assert_same_audio(
        given,
        &expected_audio(NEXT_TEXT, OFFSET),
        "the changed text",
    );
    assert_eq!(sent_at_audio_started(&mut b), NEXT_TEXT);
}

// Factor: messageChangeAt=afterAudioStart
// Proves: TC-008-003-E
#[test]
fn a_message_changed_once_the_waveform_is_given_leaves_it_and_goes_out_in_the_next_own_period() {
    let mut b = waveform_given_not_started();
    b.message(NEXT_TEXT);
    assert_eq!(
        b.take_course(),
        [],
        "neither a halt nor another waveform while the twin waits for the key"
    );
    assert_eq!(sent_at_audio_started(&mut b), TEXT);
    b.to(audio_delay_ms(Ft8) + waveform_ms(Ft8));
    assert_eq!(b.take_course(), [], "the running transmission is left");
    b.end_audio();
    assert_eq!(b.take_course(), [RELEASE]);
    b.to(2 * period_ms(Ft8));
    assert_eq!(next_text(&mut b, 2 * period_ms(Ft8)), NEXT_TEXT);
}

// Factor: takenAwayAt=whileAsking
// Proves: TC-008-003-E
#[test]
fn a_message_taken_away_just_before_the_waveform_is_given_gives_the_transmitter_back_unsent() {
    let mut b = approved_before_the_waveform();
    b.no_message();
    let calls = b.take_course();
    assert!(calls.contains(&Call::Need(None)), "{calls:?}");
    assert!(calls.contains(&RELEASE), "{calls:?}");
    b.to(period_ms(Ft8));
    assert_eq!(b.take_course(), []);
    no_audio(&b);
    assert!(!b.transmit.on_air());
}

// Factor: takenAwayAt=whileSending
// Proves: TC-008-003-E
#[test]
fn a_message_taken_away_once_the_waveform_is_given_leaves_the_transmission_to_its_end() {
    let mut b = waveform_given_not_started();
    b.no_message();
    assert_eq!(b.take_course(), [Call::Need(None)], "no halt, no release");
    assert!(b.transmit.on_air());
    assert_eq!(sent_at_audio_started(&mut b), TEXT);
    b.to(audio_delay_ms(Ft8) + waveform_ms(Ft8));
    assert_eq!(b.take_course(), []);
    b.end_audio();
    assert_eq!(b.take_course(), [RELEASE]);
}

// Factor: takenAwayAt=whileAwaitingPeriod
// Proves: TC-008-003-N
#[test]
fn a_message_taken_away_before_its_period_is_not_asked_for() {
    let mut b = Bench::sending(Ft8);
    b.no_message();
    b.to(period_ms(Ft8));
    assert_eq!(b.take_course(), [Call::Need(None)]);
}

// Factor: takenAwayAt=whileAsking
// Proves: TC-008-003-N
#[test]
fn a_message_taken_away_before_its_audio_gives_the_transmitter_back_unsent() {
    for approved in [false, true] {
        let mut b = Bench::sending(Ft8);
        b.to(0);
        if approved {
            b.approve(0);
        }
        b.take();
        b.no_message();
        let calls = b.take_course();
        assert!(calls.contains(&Call::Need(None)), "{calls:?}");
        assert!(calls.contains(&RELEASE), "{calls:?}");
        b.to(period_ms(Ft8));
        assert_eq!(b.take_course(), []);
        no_audio(&b);
        assert!(!b.transmit.on_air());
    }
}

// Factor: takenAwayAt=whileSending
// Proves: TC-008-003-P
#[test]
fn a_message_taken_away_during_its_audio_leaves_the_transmission_to_its_end() {
    let mut b = Bench::on_the_air(Ft8);
    b.take();
    b.no_message();
    b.to(audio_delay_ms(Ft8) + waveform_ms(Ft8));
    assert_eq!(b.take_course(), [Call::Need(None)]);
    assert!(b.transmit.on_air());
    b.end_audio();
    assert_eq!(b.take_course(), [RELEASE]);
}

// Factor: takenAwayAt=nextQSOAtOnce
// Proves: TC-008-003-P
#[test]
fn the_next_qso_s_message_at_once_shows_the_end_of_the_need_between_both() {
    let mut b = Bench::new(Ft8);
    b.only(|t| t.message_to_send_changed(Some(TEXT.into()), Some(HIS.into())));
    b.only(|t| t.message_to_send_changed(None, None));
    b.only(|t| t.message_to_send_changed(Some("W9XYZ HB9BLA JN47".into()), Some("W9XYZ".into())));
    let for_qso = Call::Need(Some(TransmitterNeed::ForQso));
    assert_eq!(
        b.take_course(),
        [for_qso.clone(), Call::Need(None), for_qso]
    );
}

// Factor: callingCQ=true
// Proves: TC-008-003-P
#[test]
fn the_cq_of_the_real_qso_goes_out_and_the_qso_learns_of_it() {
    let mut b = Bench::new(Ft8);
    let mut station = RealQso::new(&b);
    station.qso.start_cq(StartCQ);
    station.hand_on(&mut b);
    let for_cq = Call::Need(Some(TransmitterNeed::ForCq));
    assert_eq!(b.take_course(), [for_cq]);
    b.to(0);
    b.approve(0);
    b.to(audio_delay_ms(Ft8));
    b.tell(|t| t.audio_started(AudioStarted));
    let message = sent("CQ HB9BLA JN47", OFFSET, 0);
    assert!(b.take().contains(&Call::Sent(message.clone())));
    station.hand_on(&mut b);
    let dialogue = station.qso.dialogue();
    assert_eq!(dialogue.len(), 1);
    assert_eq!(dialogue[0].text, message.content);
    assert_eq!(dialogue[0].period_start_ms, message.period_start_ms);
}

// Factor: callingCQ=true; a Tx offset changed during the transmission, from the requirement
// Proves: TC-008-003-P
#[test]
fn free_pressed_during_a_transmission_leaves_it_and_counts_from_the_next_one() {
    const FREE: i64 = 1800;
    const CQ: &str = "CQ HB9BLA JN47";
    let mut b = Bench::new(Ft8);
    let mut station = RealQso::new(&b);
    station.qso.start_cq(StartCQ);
    station.hand_on(&mut b);
    b.to(0);
    b.approve(0);
    b.to(audio_delay_ms(Ft8));
    b.tell(|t| t.audio_started(AudioStarted));
    station.hand_on(&mut b);
    b.to(4000);
    b.take();

    station.one_free_slot(FREE);
    assert_eq!(station.qso.move_to_free_slot(MoveToFreeSlot), Ok(()));
    station.hand_on(&mut b);
    assert_eq!(b.transmit.tx_offset_hz(), FREE as f64, "asked for at once");
    b.to(audio_delay_ms(Ft8) + waveform_ms(Ft8));
    assert_eq!(b.take_course(), [], "neither a halt nor another waveform");
    assert!(b.transmit.on_air());
    let waveforms = b.waveforms();
    assert_eq!(waveforms.len(), 1);
    let on_the_air = expected_audio(CQ, OFFSET);
    audio::assert_same_audio(&waveforms[0].samples, &on_the_air, "the CQ on the air");
    b.end_audio();
    assert_eq!(b.take_course(), [RELEASE]);

    let next = 2 * period_ms(Ft8);
    b.to(next);
    assert_eq!(b.take_course(), [request(FREE as f64)]);
    b.approve(0);
    b.to(next + audio_delay_ms(Ft8));
    b.tell(|t| t.audio_started(AudioStarted));
    assert!(b.take().contains(&Call::Sent(sent(CQ, FREE as f64, next))));
}

/// The transmitter twin refuses the request: nothing is sent, and the next own period asks anew.
fn refused_when_asked(reason: TransmitterRefusal) {
    let mut b = Bench::sending(Ft8);
    b.to(0);
    b.take();
    b.refuse(reason);
    let refused = (Some(TransmissionRefusal::NotApproved), Some(reason));
    assert_eq!(refusals(&b), refused);
    b.to(2 * period_ms(Ft8) - 1);
    no_audio(&b);
    assert_eq!(refusals(&b), refused, "until the next start");
    b.take();
    b.to(2 * period_ms(Ft8));
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.approve(0);
    assert_eq!(b.transmit.transmitter_refusal(), None, "from the approval");
    b.to(2 * period_ms(Ft8) + audio_delay_ms(Ft8));
    b.tell(|t| t.audio_started(AudioStarted));
    assert_eq!(b.transmit.refusal(), None, "from the next start");
}

// Factor: refusalCause=byOtherStation, refusedAt=whenAsked
// Proves: TC-008-003-N
#[test]
fn a_request_refused_for_another_station_sends_nothing_and_is_repeated() {
    refused_when_asked(TransmitterRefusal::OtherStationTransmits);
}

// Factor: refusalCause=bySwrFault, refusedAt=whenAsked
// Proves: TC-008-003-N
#[test]
fn a_request_refused_for_an_swr_fault_sends_nothing_and_is_repeated() {
    refused_when_asked(TransmitterRefusal::SwrFaultLasts);
}

/// The approval is taken back while the audio plays.
fn refused_during_the_audio(reason: TransmitterRefusal) {
    let mut b = Bench::on_the_air(Ft8);
    b.to(3000);
    b.take();
    b.only(|t| t.transmitter_refused(TransmitterRefused { reason }));
    assert!(b.take_course().contains(&Call::HaltAudio), "in the call");
    assert!(!b.transmit.on_air());
    assert_eq!(b.transmit.transmitter_refusal(), Some(reason));
    assert_eq!(b.transmit.refusal(), None, "this transmission had started");
    b.to(2 * period_ms(Ft8) - 1);
    assert!(!b.take_course().contains(&request(OFFSET)));
}

// Factor: refusalCause=byRadio
// Proves: TC-008-003-N
#[test]
fn a_radio_fault_during_the_audio_halts_it_at_once() {
    refused_during_the_audio(TransmitterRefusal::RadioNotReady);
}

// Factor: refusalCause=bySwrFault
// Proves: TC-008-003-N
#[test]
fn an_swr_fault_during_the_audio_halts_it_at_once() {
    refused_during_the_audio(TransmitterRefusal::SwrFaultLasts);
}

// Factor: refusalCause=byRadio, refusedAt=beforeAudio
// Proves: TC-008-003-N
#[test]
fn an_approval_taken_back_before_the_audio_refuses_the_transmission() {
    let mut b = Bench::sending(Ft8);
    b.to(0);
    b.approve(0);
    b.to(audio_delay_ms(Ft8) - 1);
    b.refuse(TransmitterRefusal::RadioNotReady);
    assert!(!b.transmit.on_air());
    b.to(period_ms(Ft8));
    no_audio(&b);
    let reason = Some(TransmitterRefusal::RadioNotReady);
    assert_eq!(
        refusals(&b),
        (Some(TransmissionRefusal::NotApproved), reason)
    );
}

/// What stands in the way of a message due at T0, in the order in which a transmission is refused
/// with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Obstacle {
    Tune,
    ShackTime,
    Text,
    Offset,
    Twin,
}

impl Obstacle {
    fn refusal(self) -> TransmissionRefusal {
        match self {
            Obstacle::Tune => TransmissionRefusal::Busy,
            Obstacle::ShackTime => TransmissionRefusal::ShackTimeNotSynchronized,
            Obstacle::Text => TransmissionRefusal::PackRefused,
            Obstacle::Offset => TransmissionRefusal::FrequencyOutOfRange,
            Obstacle::Twin => TransmissionRefusal::NotApproved,
        }
    }
}

/// The station at the end of the period at T0, its message due there under these obstacles.
fn due_under(obstacles: &[Obstacle]) -> Bench {
    let has = |o| obstacles.contains(&o);
    // Only the StationRecord can hold an offset outside the range; no SetTxOffset gives one.
    let below = tx_offset_range::MINIMUM_HZ - 100;
    let stored = if has(Obstacle::Offset) {
        below
    } else {
        STORED_HZ
    };
    let mut b = Bench::at_start(Ft8, Some(stored));
    b.tell(|t| t.slice_live_changed(true));
    b.tell(|t| t.own_parity_changed(wsjt_rust_qso::PeriodParity::Even));
    b.tell(|t| t.transmit_allowed_changed(true));
    if has(Obstacle::Tune) {
        b.tone_plays();
    }
    if has(Obstacle::ShackTime) {
        b.unsynchronize();
    }
    // A DXpedition message is not packed ('CL-009-10').
    let text = if has(Obstacle::Text) {
        "K1ABC RR73; W9XYZ <HB9BLA> -08"
    } else {
        TEXT
    };
    b.message(text);
    b.to(0);
    if has(Obstacle::Twin) && !has(Obstacle::Tune) && b.take().contains(&request(stored as f64)) {
        b.refuse(TransmitterRefusal::RadioNotReady);
    } else if !has(Obstacle::Tune) && b.take().contains(&request(stored as f64)) {
        b.approve(0);
    }
    b.to(period_ms(Ft8) - 1);
    b
}

#[track_caller]
fn refused_with(obstacles: &[Obstacle]) {
    let b = due_under(obstacles);
    let first = obstacles.iter().min().expect("an obstacle");
    assert_eq!(b.transmit.refusal(), Some(first.refusal()), "{obstacles:?}");
    no_audio(&b);
    let calls = b.take();
    assert!(
        !calls
            .iter()
            .any(|c| matches!(c, Call::Started(_) | Call::Sent(_))),
        "{calls:?}"
    );
}

// Factor: refusalCause=byShackTime, refusedAt=whenAsked
// Proves: TC-008-003-N
#[test]
fn a_message_due_while_the_shack_time_is_unsynchronized_is_refused() {
    refused_with(&[Obstacle::ShackTime]);
}

// Factor: refusalCause=byText, refusedAt=whenAsked
// Proves: TC-008-003-N
#[test]
fn a_text_that_is_not_packed_is_refused_unsent() {
    refused_with(&[Obstacle::Text]);
}

// Factor: refusalCause=byTune, refusedAt=whenAsked
// Proves: TC-008-003-N
#[test]
fn a_message_due_during_a_tune_is_refused_and_the_tone_goes_on() {
    refused_with(&[Obstacle::Tune]);
    let b = due_under(&[Obstacle::Tune]);
    assert!(b.transmit.tune_on());
    assert!(b.transmit.on_air());
    assert!(!b.take_course().contains(&Call::HaltAudio));
}

// Factor: refusalCause=byTune, refusedAt=whenAsked; from the requirement
// Proves: TC-008-003-N
#[test]
fn of_two_refusals_that_both_apply_the_first_in_their_order_decides() {
    use Obstacle::*;
    for pair in [
        [Tune, ShackTime],
        [ShackTime, Text],
        [Text, Offset],
        [Offset, Twin],
    ] {
        refused_with(&pair);
    }
}

// Factor: haltAt=underWay
// Proves: TC-008-003-P
#[test]
fn a_halt_during_the_audio_halts_it_and_gives_the_transmitter_back_in_the_call() {
    let mut b = Bench::on_the_air(Ft8);
    b.to(4000);
    b.take();
    b.only(|t| t.transmit_allowed_changed(false));
    assert_eq!(b.take_course(), [Call::HaltAudio, HALT_RELEASE]);
    assert!(!b.transmit.on_air());
    b.to(3 * period_ms(Ft8));
    assert_eq!(b.take_course(), [], "nothing transmits by itself");
}

// Factor: haltAt=underWay; from the requirement
// Proves: TC-008-003-P
#[test]
fn a_halt_ends_a_transmission_that_waits_for_its_period_approval_or_audio() {
    for (at, approved) in [(-500, false), (0, false), (200, true)] {
        let mut b = Bench::sending(Ft8);
        b.to(at);
        if approved {
            b.approve(0);
        }
        b.take();
        b.only(|t| t.transmit_allowed_changed(false));
        assert_eq!(b.take_course(), [Call::HaltAudio, HALT_RELEASE], "at {at}");
        b.to(period_ms(Ft8));
        assert_eq!(b.take_course(), []);
        no_audio(&b);
    }
}

// Factor: haltAt=nothingHeld
// Proves: TC-008-003-P
#[test]
fn each_halt_halts_the_audio_and_gives_the_transmitter_back_also_when_nothing_is_held() {
    let mut b = Bench::new(Ft8);
    for nth in ["the first", "the second"] {
        b.only(|t| t.transmit_allowed_changed(false));
        assert_eq!(b.take_course(), [Call::HaltAudio, HALT_RELEASE], "{nth}");
    }
}

/// The audio has ended in time, and Transmit takes the AudioEnded `late_ms` after the deadline.
// Factor: audioEnd=takenAfterDeadline
// Proves: TC-008-003-P
#[test]
fn an_audio_that_ended_in_time_completes_however_late_its_end_is_taken() {
    let mut b = Bench::on_the_air(Ft8);
    b.to(audio_delay_ms(Ft8) + waveform_ms(Ft8) - 10);
    b.take();
    b.pass(5000);
    b.only(|t| t.audio_ended(AudioEnded));
    b.only(Transmit::run);
    let calls = b.take_course();
    assert_eq!(calls, [RELEASE], "no halt of the audio");
}

/// No AudioEnded comes: nothing until 1 ms before the release deadline, and the end at it.
fn ended_at_the_deadline(b: &mut Bench, deadline: i64) {
    b.take();
    b.to(deadline - 1);
    assert_eq!(b.take_course(), [], "before the deadline");
    b.to(deadline);
    assert_eq!(b.take_course(), [Call::HaltAudio, RELEASE]);
    assert!(!b.transmit.on_air());
}

// Factor: audioEnd=notEndedByDeadline
// Proves: TC-008-003-E
#[test]
fn an_audio_not_ended_by_the_release_deadline_is_ended_there() {
    ended_at_the_deadline(&mut Bench::on_the_air(Ft8), deadline_ms(Ft8));
}

// Factor: audioEnd=notEndedByDeadline; from the requirement
// Proves: TC-008-003-E
#[test]
fn the_release_deadline_counts_from_the_waveform_given_not_from_a_late_audio_started() {
    let mut b = waveform_given_not_started();
    b.to(audio_delay_ms(Ft8) + 300);
    b.tell(|t| t.audio_started(AudioStarted));
    ended_at_the_deadline(&mut b, deadline_ms(Ft8));
}

// Factor: stationOperatingMode=ft4, audioEnd=notEndedByDeadline; from the requirement
// Proves: TC-008-003-E
#[test]
fn an_ft4_audio_not_ended_by_the_release_deadline_is_ended_there() {
    ended_at_the_deadline(&mut Bench::on_the_air(Ft4), deadline_ms(Ft4));
}

// Factor: audioEnd=notEndedByDeadline, messageAt=presentAfterAudioDelay; from the requirement
// Proves: TC-008-003-E
#[test]
fn the_release_deadline_of_a_late_start_counts_the_samples_still_to_play() {
    // Asked for at 2000 ms and sounding 400 ms later: the margin counts from the waveform given.
    let mut b = Bench::new(Ft4);
    b.to(2000);
    b.message(TEXT);
    b.to(2400);
    b.approve(0);
    b.tell(|t| t.audio_started(AudioStarted));
    let left_ms = audio_delay_ms(Ft4) + waveform_ms(Ft4) - 2400;
    let deadline = 2400 + left_ms + release_limits::RELEASE_MARGIN_MS;
    ended_at_the_deadline(&mut b, deadline);
}

// Factor: messageAt=presentAfterAudioDelay
// Proves: TC-008-003-P
#[test]
fn a_late_start_tells_the_same_message_as_one_on_time() {
    let mut b = Bench::new(Ft8);
    b.to(3000);
    b.message(TEXT);
    b.approve(0);
    b.tell(|t| t.audio_started(AudioStarted));
    let calls = b.take();
    let skip_samples = ((3000 - audio_delay_ms(Ft8)) * SAMPLES_PER_MS) as usize;
    let expected = [
        Call::Waveform { skip_samples },
        Call::Started(sent(TEXT, OFFSET, 0)),
        Call::Sent(sent(TEXT, OFFSET, 0)),
    ];
    for call in expected {
        assert!(calls.contains(&call), "{call:?} in {calls:?}");
    }
}

// Factor: pcClockSetBack=whileAsking
// Proves: TC-008-003-P
#[test]
fn a_pc_clock_set_back_after_the_request_leaves_the_audio_at_its_planned_time() {
    let mut b = Bench::sending(Ft8);
    b.to(50);
    b.set_pc_clock_back();
    b.approve(0);
    b.take();
    b.to(audio_delay_ms(Ft8) - 1);
    assert_eq!(b.take_course(), []);
    b.to(audio_delay_ms(Ft8));
    assert_eq!(b.take_course(), [Call::Waveform { skip_samples: 0 }]);
    b.tell(|t| t.audio_started(AudioStarted));
    assert!(b.take().contains(&Call::Sent(sent(TEXT, OFFSET, 0))));
}

// Factor: audioEnd=notEndedByDeadline, pcClockSetBack=whileSending
// Proves: TC-008-003-P
#[test]
fn a_pc_clock_set_back_during_the_audio_leaves_the_release_deadline() {
    let mut b = Bench::on_the_air(Ft8);
    b.to(5000);
    b.set_pc_clock_back();
    ended_at_the_deadline(&mut b, deadline_ms(Ft8));
}

// Factor: messageChangeAt=beforeAudioStart; from the requirement
// Proves: TC-008-003-P
#[test]
fn without_a_shift_the_offset_in_force_at_the_audio_counts_and_with_one_the_offset_asked_for() {
    const LATER: f64 = 1800.0;
    for (shift_hz, frequency_hz) in [(0, LATER), (-500, OFFSET), (500, OFFSET)] {
        let mut b = Bench::sending(Ft8);
        b.to(0);
        b.approve(shift_hz);
        let frequency = SetTxOffset {
            frequency_hz: LATER,
        };
        b.tell(|t| t.set_tx_offset_by_qso(frequency));
        b.take();
        b.to(audio_delay_ms(Ft8));
        b.tell(|t| t.audio_started(AudioStarted));
        let message = sent(TEXT, frequency_hz, 0);
        assert!(b.take().contains(&Call::Sent(message)), "shift {shift_hz}");
        let played = frequency_hz - shift_hz as f64;
        let expected = expected_audio(TEXT, played);
        let given = &b.waveforms()[0].samples;
        audio::assert_same_audio(given, &expected, &format!("shift {shift_hz}"));
        b.end_audio();
        b.take();
        b.to(2 * period_ms(Ft8));
        assert_eq!(b.take_course(), [request(LATER)]);
    }
}

/// The audio of an FT8 text at this played frequency, by receive's packer and waveform maker.
fn expected_audio(text: &str, tone_zero_hz: f64) -> Vec<f32> {
    let empty = wsjt_rust_receive::HashedCallsignTable {
        hashed_callsigns: Vec::new(),
    };
    let packed = wsjt_rust_receive::pack_text(text, &empty).expect("the test's text");
    let tones = wsjt_rust_receive::tones(of_receive(Ft8), &packed.bits);
    audio::samples_of(Ft8, &tones, tone_zero_hz)
}

// Factor: messageAt=presentBeforePeriod; from the requirement
// Proves: TC-008-003-E
#[test]
fn a_tx_offset_is_taken_within_its_range_and_kept_for_one_outside() {
    type Ask = fn(&mut Transmit, SetTxOffset);
    let asked: [(&str, Ask); 3] = [
        ("the QSO", Transmit::set_tx_offset_by_qso),
        ("the waterfall", Transmit::set_tx_offset_by_waterfall),
        ("Auto", Transmit::set_tx_offset_by_auto),
    ];
    let (low, high) = (
        tx_offset_range::MINIMUM_HZ as f64,
        tx_offset_range::MAXIMUM_HZ as f64,
    );
    for (who, ask) in asked {
        let mut b = Bench::new(Ft8);
        for (frequency_hz, expected) in [
            (low - 1.0, OFFSET),
            (low, low),
            (high + 1.0, low),
            (high, high),
        ] {
            b.only(|t| ask(t, SetTxOffset { frequency_hz }));
            assert_eq!(b.transmit.tx_offset_hz(), expected, "{who}: {frequency_hz}");
        }
    }
}

// Factor: messageAt=presentBeforePeriod; from the requirement
// Proves: TC-008-003-N
#[test]
fn the_waterfall_moves_no_tx_offset_while_auto_is_on() {
    let mut b = Bench::new(Ft8);
    b.tell(|t| t.auto_on_changed(true));
    let frequency = SetTxOffset {
        frequency_hz: 1800.0,
    };
    b.tell(|t| t.set_tx_offset_by_waterfall(frequency));
    assert_eq!(b.transmit.tx_offset_hz(), OFFSET);
    b.tell(|t| t.set_tx_offset_by_auto(frequency));
    assert_eq!(b.transmit.tx_offset_hz(), 1800.0);
}

// Factor: messageAt=presentBeforePeriod; from the requirement
// Proves: TC-008-003-P
#[test]
fn at_the_shack_s_start_transmit_is_idle_with_the_offset_of_its_record() {
    for (stored, expected) in [(None, 1500.0), (Some(STORED_HZ), OFFSET)] {
        let mut b = Bench::at_start(Ft8, stored);
        assert_eq!(b.transmit.tx_offset_hz(), expected);
        assert!(!b.transmit.on_air());
        assert!(!b.transmit.tune_on());
        assert_eq!(refusals(&b), (None, None));
        b.to(2 * period_ms(Ft8));
        assert_eq!(b.take(), []);
    }
}
