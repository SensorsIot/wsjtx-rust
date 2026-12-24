//! TC-009-010: whether the radio can transmit for a station, why it cannot, and how long each
//! fault lasts ('CL-009-09').

mod common;

use common::flex::FlexDoes;
use common::radio::{Does, X};
use common::sound::{Opens, FLOAT_STEREO};
use common::{
    cat_choice, Event, Setup, World, A, B, DIAL_20M_FT8, DIAL_40M_FT8, IN, OUT, TRANSMISSION_MS,
};
use wsjt_rust_radiocontroller::{
    reopen_wait, AudioCondition, AudioInputEvent, AudioOutputState, ExchangeFailure, FlexCommand,
    FlexCommandFailure, HaltCause, HamlibAnswer, HamlibExchange, RadioAbility, RadioNotReady,
};
use wsjt_rust_settings::StationLetter;
use wsjt_rust_transmit::TransmitterRefusal::RadioNotReady as NotReady;
use wsjt_rust_transmit::TransmitterUse::{ForMessage, ForTune};

const REFUSED: Does = Does::Fails(ExchangeFailure::Rejected);

fn linked() -> World {
    World::linked(Setup::cat().direct())
}

/// The station has made its own halt, and asks for a message.
#[track_caller]
fn refused(w: &mut World, letter: StationLetter) {
    w.release(letter, true);
    message_refused(w, letter);
}

/// A request for a message is refused, with no act of the station before it.
#[track_caller]
fn message_refused(w: &mut World, letter: StationLetter) {
    let mark = w.mark();
    w.request(letter, ForMessage);
    assert_eq!(w.refusals(mark, letter), [NotReady]);
    assert!(w.approvals(mark, letter).is_empty());
}

#[track_caller]
fn message_approved(w: &mut World) {
    let mark = w.mark();
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), []);
    assert_eq!(w.approvals(mark, A).len(), 1);
}

/// The open input goes missing, and each opening after it is answered so.
fn input_goes_missing(w: &mut World, reopens: Opens) {
    w.input.opens(IN, reopens);
    w.input.gives(AudioInputEvent::Missing);
    w.step();
}

/// The shack in service with its link there and an input that is not open.
#[track_caller]
fn linked_without_input(setup: Setup, opens: Opens) -> World {
    let mut w = World::new(setup);
    w.input.opens(IN, opens);
    w.in_service();
    until_linked(&mut w);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    w
}

#[track_caller]
fn until_fault(w: &mut World, fault: RadioNotReady) {
    w.until("the fault", 35_000, |w| w.not_ready().contains(&fault));
}

#[track_caller]
fn until_closed(w: &mut World) {
    w.until("the link closed", 10_000, |w| w.rc.link_closed());
}

#[track_caller]
fn until_linked(w: &mut World) {
    w.until("the link there", 30_000, |w| {
        !w.not_ready().contains(&RadioNotReady::LinkMissing)
    });
    w.run_ms(1000);
}

fn fault_lasts(w: &mut World, fault: RadioNotReady) {
    w.radio.cure();
    w.run_ms(40_000);
    assert_eq!(w.not_ready(), [fault]);
    refused(w, A);
}

/// A linked radio that refused a key.
#[track_caller]
fn key_not_confirmed() -> World {
    let mut w = linked();
    w.radio.once(X::Key, REFUSED);
    let mark = w.mark();
    w.request(A, ForMessage);
    until_fault(&mut w, RadioNotReady::KeyNotConfirmed);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
    w.run_ms(500);
    w
}

/// A linked radio whose VOX is on and stays on.
#[track_caller]
fn value_not_set_back() -> World {
    let mut w = linked();
    let mark = w.mark();
    w.radio.set(|r| r.vox = true);
    w.radio.once(X::SetVox, REFUSED);
    until_fault(&mut w, RadioNotReady::ValueNotSetBack);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
    w
}

/// A linked radio whose output AudioEndpoint refused its format.
#[track_caller]
fn link_error() -> World {
    let mut w = World::new(Setup::cat().direct());
    w.output.opens(OUT, Opens::Refused);
    let mark = w.mark();
    w.in_service();
    until_fault(&mut w, RadioNotReady::LinkError);
    w.run_ms(3000);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
    w
}

// Proves: TC-009-010-P
#[test]
fn the_radio_is_ready_once_its_link_is_there_and_it_counts_as_released() {
    let mut w = World::new(Setup::cat().direct());
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    let mark = w.mark();
    w.in_service();
    refused(&mut w, A);
    while !w.not_ready().is_empty() {
        assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
        w.step();
        assert!(w.clock.passed_ms() < 1_030_000, "a link");
    }
    assert!(w.count(mark, X::ReadTransmitting) >= 1);
    w.request(A, ForMessage);
    assert_eq!(w.approvals(mark, A).len(), 1);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: fault=attemptFailed
// Proves: TC-009-010-P
#[test]
fn a_failed_attempt_leaves_the_link_missing_and_shows_the_wait() {
    let mut w = linked();
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.always(X::Open, port_failed);
    let mark = w.mark();
    w.until("a failed attempt", 20_000, |w| {
        w.count(mark, X::Open) >= 1 && w.rc.retry_after_ms().is_some()
    });
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    refused(&mut w, A);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: fault=linkMissing
// Proves: TC-009-010-P
#[test]
fn a_missing_link_takes_the_approval_back_and_is_no_fault() {
    let mut w = linked();
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    let mark = w.mark();
    w.until("the reading", 1000, |w| w.radio.in_work(X::ReadFrequency));
    w.request(A, ForMessage);
    until_fault(&mut w, RadioNotReady::LinkMissing);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    refused(&mut w, A);
    assert_eq!(w.halt_causes(mark), []);
    w.until_ready();
}

// Factor: fault=keyNotConfirmed
// Proves: TC-009-010-P
#[test]
fn a_key_not_confirmed_is_shown_and_lasts() {
    let mut w = key_not_confirmed();
    fault_lasts(&mut w, RadioNotReady::KeyNotConfirmed);
}

// Factor: fault=valueNotSetBack
// Proves: TC-009-010-P
#[test]
fn a_value_not_set_back_is_shown_and_lasts_also_when_its_cause_is_gone() {
    let mut w = value_not_set_back();
    w.radio.set(|r| r.vox = false);
    fault_lasts(&mut w, RadioNotReady::ValueNotSetBack);
}

// Factor: fault=linkError
// Proves: TC-009-010-P
#[test]
fn a_format_refused_is_shown_and_lasts() {
    let mut w = link_error();
    w.output.opens(OUT, Opens::With(FLOAT_STEREO));
    w.run_ms(40_000);
    assert!(w.not_ready().contains(&RadioNotReady::LinkError));
    refused(&mut w, A);
}

// Factor: fault=releaseRefusedAtChange
// Proves: TC-009-010-P
#[test]
fn a_release_refused_at_a_change_is_a_fault_the_next_link_does_not_end() {
    let mut w = linked();
    w.request(A, ForMessage);
    w.until_keyed();
    w.radio.always(X::Release, REFUSED);
    let mark = w.mark();
    w.release(A, false);
    w.change_radio_settings();
    until_closed(&mut w);
    w.step();
    assert!(w.not_ready().contains(&RadioNotReady::KeyNotConfirmed));
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
    assert!(w.radio.transmitting());
    w.radio.cure();
    until_linked(&mut w);
    assert!(!w.radio.transmitting());
    assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed]);
}

// Factor: fault=keyNotConfirmed clearedBy=tuneCheck
// Proves: TC-009-010-P
#[test]
fn a_tune_check_ends_a_key_not_confirmed() {
    let mut w = key_not_confirmed();
    w.release(A, true);
    let mark = w.mark();
    w.request(A, ForTune);
    w.until("the approval", 5000, |w| !w.approvals(mark, A).is_empty());
    assert_eq!(w.not_ready(), []);
}

// Factor: fault=linkError clearedBy=newLinkAfterChange
// Proves: TC-009-010-P
#[test]
fn the_new_link_to_another_radio_ends_a_link_error() {
    let mut w = link_error();
    w.output.opens(OUT, Opens::With(FLOAT_STEREO));
    w.name_radio(Some(cat_choice("IC-705")));
    until_linked(&mut w);
    assert_eq!(w.not_ready(), []);
}

// Factor: fault=valueNotSetBack clearedBy=newLinkAfterChange
// Proves: TC-009-010-P
#[test]
fn the_new_link_to_another_radio_ends_a_value_not_set_back() {
    let mut w = value_not_set_back();
    let mark = w.mark();
    w.name_radio(Some(cat_choice("IC-705")));
    until_closed(&mut w);
    until_linked(&mut w);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
    assert!(
        !w.radio.state.borrow().vox,
        "set back on the first poll of the new link"
    );
}

// Factor: fault=linkError clearedBy=refusedAgainAfterChange
// Proves: TC-009-010-P
#[test]
fn a_format_refused_again_after_the_change_is_a_new_fault() {
    let mut w = link_error();
    let mark = w.mark();
    w.name_radio(Some(cat_choice("IC-705")));
    w.until("the new link", 30_000, |w| {
        w.count(mark, X::ReadTransmitting) >= 1
    });
    w.run_ms(3000);
    assert!(w.not_ready().contains(&RadioNotReady::LinkError));
    refused(&mut w, A);
}

// Factor: fault=keyNotConfirmed clearedBy=newLinkKeyNotConfirmed
// Proves: TC-009-010-P
#[test]
fn the_new_link_to_another_radio_leaves_a_key_not_confirmed() {
    let mut w = linked();
    w.radio.always(X::Release, REFUSED);
    w.radio.once(X::Key, REFUSED);
    let mark = w.mark();
    w.request(A, ForMessage);
    until_fault(&mut w, RadioNotReady::KeyNotConfirmed);
    w.name_radio(Some(cat_choice("IC-705")));
    until_closed(&mut w);
    w.radio.cure();
    until_linked(&mut w);
    assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed]);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioError]);
    refused(&mut w, A);
}

// Factor: fault=keyNotConfirmed clearedBy=otherAudioEndpoint
// Proves: TC-009-010-P
#[test]
fn another_output_audio_endpoint_leaves_a_key_not_confirmed() {
    let mut w = key_not_confirmed();
    w.name_output(Some("another output"));
    w.run_ms(3000);
    assert_eq!(w.output.held(), ["another output"]);
    assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed]);
}

/// Two stations, of which A's slice has a new desired dial, of a band chosen, that the radio
/// rejects.
#[track_caller]
fn slice_fault_at_a() -> World {
    let mut w = World::linked(Setup::flex(2).direct());
    let tune = |c: &FlexCommand| matches!(c, FlexCommand::TuneSlice { .. });
    let rejected = FlexDoes::Fails(FlexCommandFailure::Rejected);
    w.flex.once(tune, rejected);
    let mark = w.mark();
    w.choose_band(A, "40m");
    assert_eq!(w.slice(A).desired_dial_frequency_hz, Some(DIAL_40M_FT8));
    w.until("the fault", 5000, |w| w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
    assert!(!w.slice(B).value_not_set_back);
    w.release(A, true);
    w.release(B, true);
    w.run_ms(1000);
    w
}

// Factor: fault=valueNotSetBack faultOf=askingStation
// Proves: TC-009-010-P
#[test]
fn a_fault_of_a_slice_refuses_its_own_station() {
    let mut w = slice_fault_at_a();
    refused(&mut w, A);
    assert_eq!(w.not_ready(), []);
}

// Factor: fault=valueNotSetBack faultOf=otherStation
// Proves: TC-009-010-P
#[test]
fn a_fault_of_a_slice_leaves_the_transmitter_to_another_station() {
    let mut w = slice_fault_at_a();
    let mark = w.mark();
    w.request(B, ForMessage);
    assert_eq!(w.refusals(mark, B), []);
    assert_eq!(w.approvals(mark, B).len(), 1);
    w.until_keyed();
}

// Factor: inputAudioEndpoint=missing
// Proves: TC-009-010-P
#[test]
fn a_missing_input_refuses_a_message_until_it_has_opened_again_by_itself() {
    let mut w = linked();
    let mark = w.mark();
    input_goes_missing(&mut w, Opens::Missing);
    let end = w.clock.passed_ms() + 10_000;
    while w.clock.passed_ms() < end {
        assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
        w.step();
    }
    message_refused(&mut w, A);
    assert_eq!(w.halt_causes(mark), []);
    w.input.opens(IN, Opens::With(FLOAT_STEREO));
    w.until(
        "the input open again",
        reopen_wait::MAX_RETRY_MS + 50,
        |w| w.not_ready().is_empty(),
    );
    message_approved(&mut w);
    w.until_keyed();
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: inputAudioEndpoint=beingOpened
// Proves: TC-009-010-P
#[test]
fn an_input_being_opened_refuses_a_message_until_it_is_open() {
    let mut w = linked_without_input(Setup::cat().direct(), Opens::Waits);
    assert_eq!(w.slice(A).audio_condition, AudioCondition::AudioOpening);
    message_refused(&mut w, A);
    w.input.gives(AudioInputEvent::Opened(FLOAT_STEREO));
    w.step();
    assert_eq!(w.not_ready(), []);
    message_approved(&mut w);
    assert_eq!(w.halt_causes(0), []);
}

// Factor: inputAudioEndpoint=noneNamed
// Proves: TC-009-010-P
#[test]
fn with_no_input_named_a_message_is_refused_until_one_is() {
    let setup = Setup::cat().with(|s| s.input_audio_endpoint = None);
    let mut w = linked_without_input(setup.direct(), Opens::With(FLOAT_STEREO));
    message_refused(&mut w, A);
    assert_eq!(w.halt_causes(0), []);
    w.name_input(Some(IN));
    w.run_ms(50);
    assert_eq!(w.not_ready(), []);
    message_approved(&mut w);
}

// Factor: inputAudioEndpoint=missingDuringTransmission
// Proves: TC-009-010-P
#[test]
fn a_transmission_plays_to_its_last_sample_when_its_input_goes_missing() {
    let mut w = linked();
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let samples = w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(500);
    input_goes_missing(&mut w, Opens::Missing);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    w.until("the end of the audio", 2 * TRANSMISSION_MS, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
    w.run_ms(200);
    assert_eq!(w.refusals(mark, A), []);
    assert_eq!(w.count(mark, X::Release), 0, "the approval holds");
    assert!(w.radio.transmitting());
    let mut heard = w.output.at(0, |s| s.heard(0));
    heard.retain(|s| *s != 0.0);
    assert_eq!(heard.len(), samples.len(), "no sample of it is 0");

    w.release(A, false);
    w.until_released();
    message_refused(&mut w, A);
    assert_eq!(w.halt_causes(mark), []);
}

/// The tone meets every condition in which the station hears nothing.
// Factor: inputAudioEndpoint=missingDuringTuneTone
// Proves: TC-009-010-P
#[test]
fn a_tune_tone_plays_on_until_it_is_switched_off_when_its_input_goes_missing() {
    let mut w = linked();
    w.tone_for(A, ForTune);
    let mark = w.mark();
    w.name_input(None);
    w.run_ms(1000);
    assert_eq!(w.slice(A).audio_condition, AudioCondition::NoAudioEndpoint);
    w.input.opens(IN, Opens::Waits);
    w.name_input(Some(IN));
    w.run_ms(2000);
    assert_eq!(w.slice(A).audio_condition, AudioCondition::AudioOpening);
    input_goes_missing(&mut w, Opens::Missing);
    w.run_ms(5000);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    let from = w.output.last(|s| s.played as usize);
    w.run_ms(1000);
    let tone = w.output.last(|s| s.heard(0)).split_off(from);
    let silent = tone.iter().filter(|s| **s == 0.0).count();
    assert!(tone.len() > 40_000 && silent < tone.len() / 8, "{silent}");
    assert_eq!(w.refusals(mark, A), []);
    assert_eq!(w.count(mark, X::Release), 0);

    w.tone_off(A);
    let mark = w.mark();
    w.request(A, ForTune);
    w.until("the refusal", 2000, |w| !w.refusals(mark, A).is_empty());
    assert_eq!(w.refusals(mark, A), [NotReady]);
    w.run_ms(1000);
    assert_eq!(w.count(mark, X::Key), 0);
    assert_eq!(w.halt_causes(0), []);
}

/// The output is lost with the input, or while the input is missing already.
// Factor: inputAudioEndpoint=missingDuringTransmission
// Proves: TC-009-010-N
#[test]
fn an_output_lost_too_ends_the_transmission() {
    for input_first_ms in [0, 500] {
        let mut w = linked();
        w.keyed_for(A, ForMessage);
        let mark = w.mark();
        w.waveform(A, TRANSMISSION_MS, 0);
        w.run_ms(500);
        w.input.opens(IN, Opens::Missing);
        w.input.gives(AudioInputEvent::Missing);
        w.run_ms(input_first_ms);
        assert_eq!(w.refusals(mark, A), []);
        w.output.opens(OUT, Opens::Missing);
        w.output.last(|s| s.state = AudioOutputState::Missing);
        w.run_ms(50);
        assert_eq!(w.refusals(mark, A), [NotReady], "{input_first_ms}");
        assert!(w.not_ready().contains(&RadioNotReady::LinkMissing));
        w.until_released();
        assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
        assert_eq!(w.halt_causes(mark), []);
    }
}

/// The new link is there when the radio has reported a dial frequency ('CL-008-04').
fn dial_reported(w: &World, mark: usize) -> bool {
    let read = Event::ExchangeEnd(
        HamlibExchange::ReadFrequency,
        Ok(HamlibAnswer::Frequency(DIAL_20M_FT8)),
    );
    w.happened(mark, &read) > 0
}

/// Both reasons apply, and no other; their order says nothing.
#[track_caller]
fn both_shown(w: &World, both: [RadioNotReady; 2]) {
    let reasons = w.not_ready();
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(both.iter().all(|r| reasons.contains(r)), "{reasons:?}");
}

/// The link is there and the output is not open: linkMissing does not hide the other reason, until
/// the radio controller is closing.
// Factor: fault=linkMissing inputAudioEndpoint=missing
// Proves: TC-009-010-P
#[test]
fn a_missing_output_is_shown_together_with_cannot_key_and_with_a_missing_input() {
    for reason in [RadioNotReady::CannotKey, RadioNotReady::AudioInputMissing] {
        let mut w = World::new(Setup::cat().direct());
        w.output.opens(OUT, Opens::Missing);
        if reason == RadioNotReady::CannotKey {
            w.radio.set(|r| {
                let abilities = &mut r.capabilities.abilities;
                abilities.retain(|a| *a != RadioAbility::KeyOverLink);
            });
        } else {
            w.input.opens(IN, Opens::Missing);
        }
        w.in_service();
        w.run_ms(5000);
        both_shown(&w, [RadioNotReady::LinkMissing, reason]);

        w.output.opens(OUT, Opens::With(FLOAT_STEREO));
        w.until("the output open", reopen_wait::MAX_RETRY_MS + 50, |w| {
            w.not_ready() == [reason]
        });
        w.change_radio_settings();
        assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
        assert_eq!(w.halt_causes(0), []);
    }
}

// Factor: fault=linkMissing inputAudioEndpoint=missing
// Proves: TC-009-010-P
#[test]
fn a_missing_input_is_shown_from_the_dial_reported_on_before_the_radio_counts_as_released() {
    let mut w = World::new(Setup::cat().direct());
    w.input.opens(IN, Opens::Missing);
    w.radio.once(X::ReadTransmitting, Does::AnswersAfter(500));
    w.in_service();
    while !dial_reported(&w, 0) {
        assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
        w.step();
        assert!(w.clock.passed_ms() < 1_030_000, "a link");
    }
    let linked = w.clock.passed_ms();
    // The radio thread takes the answer up in its next run.
    w.until("the input named", 50, |w| {
        w.not_ready().contains(&RadioNotReady::AudioInputMissing)
    });
    while w.not_ready().contains(&RadioNotReady::LinkMissing) {
        both_shown(
            &w,
            [RadioNotReady::LinkMissing, RadioNotReady::AudioInputMissing],
        );
        w.step();
        assert!(w.clock.passed_ms() < linked + 5000, "released");
    }
    assert!(w.clock.passed_ms() - linked >= 400, "it waited to be read");
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
}

// Factor: fault=linkMissing inputAudioEndpoint=missing
// Proves: TC-009-010-N
#[test]
fn without_a_link_a_missing_input_is_not_named() {
    let mut w = linked();
    input_goes_missing(&mut w, Opens::Missing);
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.once(X::Open, port_failed);
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    until_fault(&mut w, RadioNotReady::LinkMissing);
    let mark = w.mark();
    while !dial_reported(&w, mark) {
        assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
        w.step();
        assert!(w.clock.passed_ms() < 1_060_000, "a link");
    }
    assert!(w.count(mark, X::Open) >= 2, "a failed attempt before it");
    until_linked(&mut w);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
}

// Factor: fault=keyNotConfirmed inputAudioEndpoint=missing
// Proves: TC-009-010-N
#[test]
fn a_missing_input_and_a_fault_are_both_shown() {
    let mut w = key_not_confirmed();
    input_goes_missing(&mut w, Opens::Missing);
    both_shown(
        &w,
        [
            RadioNotReady::KeyNotConfirmed,
            RadioNotReady::AudioInputMissing,
        ],
    );
}

// Proves: TC-009-010-N
#[test]
fn an_open_input_that_gives_no_buffers_refuses_nothing() {
    let mut w = linked();
    w.run_ms(60_000);
    assert_eq!(w.not_ready(), []);
    message_approved(&mut w);
}

/// audioInputMissing is a reason on a radio through CAT alone.
// Proves: TC-009-010-N
#[test]
fn a_flex_slice_without_its_stream_leaves_the_radio_ready() {
    let mut w = World::new(Setup::flex(1).direct());
    let streams = |c: &FlexCommand| matches!(c, FlexCommand::OpenAudioStreams);
    w.flex.always(streams, FlexDoes::TakesOnly);
    w.link();
    assert_eq!(w.slice(A).audio_condition, AudioCondition::AudioMissing);
    assert_eq!(w.not_ready(), []);
    message_approved(&mut w);
}

// Factor: fault=keyNotConfirmed
// Proves: TC-009-010-N
#[test]
fn a_fault_outlasts_a_link_made_anew_by_itself_and_a_release_confirmed_later() {
    let mut w = key_not_confirmed();
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    until_closed(&mut w);
    until_linked(&mut w);
    assert_eq!(w.twin().transmitting, Some(false));
    assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed]);
}

// Factor: fault=valueNotSetBack
// Proves: TC-009-010-N
#[test]
fn a_change_of_an_audio_endpoint_leaves_a_value_not_set_back() {
    let mut w = value_not_set_back();
    w.radio.cure();
    w.name_output(Some("another output"));
    w.choose_band(A, "40m");
    w.run_ms(3000);
    assert_eq!(w.not_ready(), [RadioNotReady::ValueNotSetBack]);
}
