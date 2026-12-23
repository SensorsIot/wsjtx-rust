//! TC-009-010: whether the radio can transmit for a station, why it cannot, and how long each
//! fault lasts ('CL-009-09').

mod common;

use common::flex::FlexDoes;
use common::radio::{Does, X};
use common::sound::{Opens, FLOAT_STEREO};
use common::{cat_choice, Setup, World, A, B, DIAL_40M_FT8, OUT};
use wsjt_rust_radiocontroller::{
    ExchangeFailure, FlexCommand, FlexCommandFailure, HaltCause, RadioNotReady,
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
    let mark = w.mark();
    w.request(letter, ForMessage);
    assert_eq!(w.refusals(mark, letter), [NotReady]);
    assert!(w.approvals(mark, letter).is_empty());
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
