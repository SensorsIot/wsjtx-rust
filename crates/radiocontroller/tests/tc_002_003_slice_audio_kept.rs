//! TC-002-003: the condition of the slice audio, its loss and its reopening ('CL-008-08').

mod common;

use common::sound::{tone_buffer, Opens, FLOAT_STEREO};
use common::{Event, Setup, World, A, IN};
use wsjt_rust_radiocontroller::AudioCondition::{self, *};
use wsjt_rust_radiocontroller::{reopen_wait, AudioInputEvent, HaltCause, RadioNotReady};
use wsjt_rust_transmit::TransmitterUse::ForTune;

const OTHER: &str = "another input";
const NONE: [&str; 0] = [];

/// The condition of the slice audio, and with it whether receive gets audio.
#[track_caller]
fn is(w: &World, condition: AudioCondition) {
    assert_eq!(w.slice(A).audio_condition, condition);
    assert_eq!(w.audio_ready(A), condition == AudioRunning);
}

/// The shack in service, its link there, with an input that opens so.
#[track_caller]
fn linked(opens: Opens) -> World {
    let mut w = World::new(Setup::cat().direct());
    w.input.opens(IN, opens);
    w.in_service();
    w.run_ms(500);
    w
}

/// The input gives audio, and receive gets it.
#[track_caller]
fn audio_comes(w: &mut World) {
    is(w, AudioRunning);
    let mark = w.mark();
    for n in 0..10 {
        w.input
            .buffer(tone_buffer(FLOAT_STEREO, n * 480, 480, 1000.0, 0.5));
        w.step();
    }
    assert!(!w.blocks(mark, A).is_empty());
}

/// Its format was refused: a fault, a halt, and no opening by itself.
#[track_caller]
fn refused() -> World {
    let mut w = linked(Opens::Refused);
    w.run_ms(30_000);
    is(&w, AudioRefused);
    assert_eq!(w.input.openings(), [IN]);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkError]);
    assert_eq!(w.halt_causes(0), [HaltCause::RadioError]);
    w.input.opens(IN, Opens::With(FLOAT_STEREO));
    w.release(A, true);
    w
}

#[track_caller]
fn opened_again(w: &mut World) {
    w.until_ready();
    assert_eq!(w.input.openings(), [IN, IN]);
    w.run_ms(600);
    audio_comes(w);
}

// Proves: TC-002-003-P
#[test]
fn the_input_named_is_opened_in_service_and_gives_the_slice_audio() {
    let mut w = World::new(Setup::cat());
    is(&w, AudioMissing);
    assert_eq!(w.input.openings(), NONE);
    w.link();
    audio_comes(&mut w);
    w.run_ms(60_000);
    is(&w, AudioRunning);
    assert_eq!(w.input.openings(), [IN]);
    assert_eq!(w.halt_causes(0), []);
    w.shack_ends();
    w.run_ms(1000);
    is(&w, AudioMissing);
    assert_eq!(w.input.held(), NONE);
}

// Factor: source=daxStream
// Proves: TC-002-003-P
#[test]
fn a_flex_radio_gives_the_audio_of_its_session_and_opens_no_input() {
    let mut w = World::new(Setup::flex(1));
    is(&w, AudioMissing);
    w.link();
    is(&w, AudioRunning);
    assert_eq!(w.input.openings(), NONE);
}

// Factor: source=noSource
// Proves: TC-002-003-P
#[test]
fn with_no_input_named_there_is_no_audio_and_no_fault() {
    let mut w = World::new(Setup::cat().with(|s| s.input_audio_endpoint = None));
    w.in_service();
    w.run_ms(20_000);
    is(&w, NoAudioEndpoint);
    assert_eq!(w.input.openings(), NONE);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    assert_eq!(w.halt_causes(0), []);
}

// Factor: change=otherWhileRunning
// Proves: TC-002-003-P
#[test]
fn another_input_is_opened_in_place_of_the_running_one() {
    let mut w = World::linked(Setup::cat());
    w.input.opens(OTHER, Opens::Waits);
    w.name_input(Some(OTHER));
    is(&w, AudioOpening);
    assert_eq!(w.input.held(), [OTHER]);
    w.input.gives(AudioInputEvent::Opened(FLOAT_STEREO));
    w.step();
    audio_comes(&mut w);
    assert_eq!(w.input.openings(), [IN, OTHER]);
}

// Factor: change=noneWhileRunning
// Proves: TC-002-003-P
#[test]
fn no_input_named_closes_the_running_one() {
    let mut w = World::linked(Setup::cat());
    w.name_input(None);
    is(&w, NoAudioEndpoint);
    assert_eq!(w.input.held(), NONE);
    w.run_ms(20_000);
    assert_eq!(w.input.openings(), [IN]);
}

// Factor: change=otherWhileOpening
// Proves: TC-002-003-P
#[test]
fn the_answer_of_an_input_opening_before_the_change_counts_for_nothing() {
    for answer in [
        AudioInputEvent::Opened(FLOAT_STEREO),
        AudioInputEvent::Refused,
        AudioInputEvent::Missing,
    ] {
        let mut w = linked(Opens::Waits);
        is(&w, AudioOpening);
        w.input.opens(OTHER, Opens::Waits);
        w.name_input(Some(OTHER));
        w.input.gives_at(0, answer);
        w.run_ms(500);
        is(&w, AudioOpening);
        assert_eq!(w.input.openings(), [IN, OTHER]);
        assert_eq!(w.halt_causes(0), []);
        w.input.gives(AudioInputEvent::Opened(FLOAT_STEREO));
        w.step();
        is(&w, AudioRunning);
    }
}

// Factor: change=noneWhileOpening
// Proves: TC-002-003-P
#[test]
fn an_opening_whose_input_is_no_longer_named_gives_no_audio() {
    let mut w = linked(Opens::Waits);
    w.name_input(None);
    w.input.gives_at(0, AudioInputEvent::Opened(FLOAT_STEREO));
    w.run_ms(5000);
    is(&w, NoAudioEndpoint);
    assert_eq!(w.input.openings(), [IN]);
    assert_eq!(w.input.held(), NONE);
}

// Factor: change=otherWhileMissing
// Proves: TC-002-003-P
#[test]
fn another_input_is_opened_at_once_while_one_is_missing() {
    let mut w = linked(Opens::Missing);
    w.until("a longer wait", 10_000, |w| w.input.openings().len() == 3);
    w.run_ms(100);
    w.name_input(Some(OTHER));
    w.run_ms(50);
    assert_eq!(w.input.openings(), [IN, IN, IN, OTHER]);
    is(&w, AudioRunning);
}

// Factor: change=noneWhileMissing
// Proves: TC-002-003-P
#[test]
fn no_input_named_ends_the_openings_of_a_missing_one() {
    let mut w = linked(Opens::Missing);
    w.name_input(None);
    is(&w, NoAudioEndpoint);
    let openings = w.input.openings().len();
    w.run_ms(20_000);
    assert_eq!(w.input.openings().len(), openings);
}

// Factor: fault=missing
// Proves: TC-002-003-P
#[test]
fn a_missing_input_is_opened_again_after_longer_and_longer_waits() {
    let mut w = linked(Opens::Missing);
    is(&w, AudioMissing);
    w.until("six openings", 60_000, |w| w.input.openings().len() == 6);
    let times = w.when(0, &Event::InputOpens(IN.into()));
    let mut wait = reopen_wait::FIRST_RETRY_MS;
    for pair in times.windows(2) {
        let waited = pair[1] - pair[0];
        assert!((wait..=wait + 50).contains(&waited), "{times:?}");
        wait = (2 * wait).min(reopen_wait::MAX_RETRY_MS);
    }
    assert_eq!(w.halt_causes(0), []);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    w.input.opens(IN, Opens::With(FLOAT_STEREO));
    w.run_ms(reopen_wait::MAX_RETRY_MS + 100);
    audio_comes(&mut w);
    assert_eq!(w.not_ready(), []);
}

// Factor: fault=missing
// Proves: TC-002-003-P
#[test]
fn an_input_that_goes_missing_while_it_runs_is_opened_again() {
    let mut w = World::linked(Setup::cat());
    w.input.gives(AudioInputEvent::Missing);
    w.step();
    is(&w, AudioMissing);
    assert_eq!(w.input.held(), NONE);
    w.run_ms(reopen_wait::FIRST_RETRY_MS + 50);
    audio_comes(&mut w);
    assert_eq!(w.input.openings(), [IN, IN]);
    assert_eq!(w.halt_causes(0), []);
}

// Factor: fault=formatRefused
// Proves: TC-002-003-P
#[test]
fn a_refused_format_is_a_fault_that_trying_again_does_not_cure() {
    refused();
}

// Factor: fault=formatRefused attempt=tuneCheck
// Proves: TC-002-003-P
#[test]
fn a_tune_check_opens_a_refused_input_again() {
    let mut w = refused();
    let mark = w.mark();
    w.request(A, ForTune);
    w.until("the approval", 10_000, |w| !w.approvals(mark, A).is_empty());
    opened_again(&mut w);
}

// Factor: fault=formatRefused attempt=sameNamedAgain
// Proves: TC-002-003-P
#[test]
fn the_same_input_named_again_is_opened_again() {
    let mut w = refused();
    w.name_input(Some(IN));
    opened_again(&mut w);
}

// Factor: fault=formatRefused attempt=radioSettingsChanged
// Proves: TC-002-003-P
#[test]
fn a_change_of_the_radio_settings_opens_a_refused_input_again() {
    let mut w = refused();
    w.change_radio_settings();
    opened_again(&mut w);
}

// Factor: fault=formatRefused
// Proves: TC-002-003-N
#[test]
fn a_change_that_names_no_input_opens_a_refused_one_not_again() {
    let mut w = refused();
    w.change(|s| s.remember_tune_level = true);
    w.name_output(Some("another output"));
    w.run_ms(5000);
    is(&w, AudioRefused);
    assert_eq!(w.input.openings(), [IN]);
}

// Proves: TC-002-003-N
#[test]
fn the_input_in_use_named_again_runs_on() {
    let mut w = World::linked(Setup::cat());
    w.name_input(Some(IN));
    is(&w, AudioRunning);
    w.run_ms(1000);
    assert_eq!(w.input.openings(), [IN]);
}

// Factor: source=noSource fault=formatRefused
// Proves: TC-002-003-N
#[test]
fn no_input_named_goes_before_the_refusal_of_one() {
    let mut w = refused();
    w.name_input(None);
    is(&w, NoAudioEndpoint);
    w.run_ms(1000);
    let reasons = w.not_ready();
    let input_alone = [RadioNotReady::AudioInputMissing];
    assert_eq!(reasons, input_alone, "the fault of that audio has ended");
}
