//! The product's Windows sound at a real input AudioEndpoint, the USB Audio CODEC of the real
//! IC-7300: it opens by its id, the radio's receive audio is heard for as long as time passes, and
//! a closed one gives nothing (the promise of 'CL-008-14').
//!
//! The tests run in the suite hamlib-ic7300 alone and key nothing. TC-002-002 is also proven at
//! AudioInputSeam, which says nothing about WindowsAudio. The radio is asked by the test itself (common::civ); a TestFake stands at HamlibSeam. Without the
//! radio, its AudioEndpoint or its receive audio the TestRun is inconclusive.

mod common;

use common::civ;
use common::heard::{codec, ms_of, samples_of};
use common::shack::{Setup, World, A};
use wsjt_rust_radiocontroller::{AudioCondition, WindowsAudio};
use wsjt_rust_settings::AudioDirection;

/// The guard of the radio, to be held until the end of the test, a shack that hears the radio and
/// is not yet in service, and the id of the input.
#[track_caller]
fn at_the_radio() -> (civ::Kept, World, String) {
    civ::the_real_radio_is_there_and_receives();
    let radio = civ::kept();
    let input = codec(AudioDirection::Input);
    let setup = Setup::cat().with(|s| s.input_audio_endpoint = Some(input.clone()));
    let setup = Setup {
        real_time: true,
        ..setup
    };
    let world = World::filled(setup, |seams| seams.audio_input = Box::new(WindowsAudio));
    (radio, world, input)
}

/// The radio is heard for `ms`: as much sound as time passes, without a new start and in no second
/// of it digital silence, which no receiver gives.
#[track_caller]
fn hears_the_radio(w: &mut World, ms: i64) {
    w.until("the slice audio", 10_000, |w| w.audio_ready(A));
    let condition = w.slice(A).audio_condition;
    assert_eq!(condition, AudioCondition::AudioRunning);
    w.run_ms(1000);
    let mark = w.mark();
    w.run_ms(ms);
    let blocks = w.blocks(mark, A);
    let samples = samples_of(&blocks);
    let heard = ms_of(&samples);
    let expected = ms as f64;
    assert!(
        (expected - 200.0..=expected + 200.0).contains(&heard),
        "{heard} ms of sound in {ms} ms"
    );
    assert_eq!(blocks.iter().filter(|b| b.new_start).count(), 0);
    for (second, samples) in samples.chunks(12_000).enumerate() {
        let silent = samples.iter().all(|s| *s == 0.0);
        assert!(!silent, "digital silence in second {second}");
    }
}

/// No input is named: no SliceAudio comes.
#[track_caller]
fn hears_nothing(w: &mut World) {
    let condition = w.slice(A).audio_condition;
    assert_eq!(condition, AudioCondition::NoAudioEndpoint);
    let mark = w.mark();
    w.run_ms(3000);
    assert_eq!(w.blocks(mark, A), [], "no packet follows");
    assert!(!w.audio_ready(A));
}

// The named input must deliver the radio's audio so the OwnStation hears callers on its own
// receiver.
// Proves: TC-002-002
#[test]
#[ignore = "needs the real IC-7300; runs in the suite hamlib-ic7300"]
fn the_input_named_by_its_id_gives_the_sound_of_the_radio_as_time_passes() {
    let (_radio, mut w, _) = at_the_radio();
    w.in_service();
    hears_the_radio(&mut w, 10_000);
}

// Cancelling an opening must discard stale audio so a different receiver cannot feed the
// OwnStation.
// Proves: TC-002-002
#[test]
#[ignore = "needs the real IC-7300; runs in the suite hamlib-ic7300"]
fn an_input_closed_while_it_opens_gives_nothing_and_is_heard_when_named_again() {
    let (_radio, mut w, input) = at_the_radio();
    w.in_service();
    w.until("the opening", 1000, |w| {
        w.slice(A).audio_condition == AudioCondition::AudioOpening
    });
    w.name_input(None);
    hears_nothing(&mut w);
    w.name_input(Some(&input));
    hears_the_radio(&mut w, 2000);
}

// Reopening a closed input must start fresh so the decoder cannot join samples from two
// sessions.
// Proves: TC-002-002
#[test]
#[ignore = "needs the real IC-7300; runs in the suite hamlib-ic7300"]
fn an_input_closed_while_open_gives_nothing_and_is_heard_when_named_again() {
    let (_radio, mut w, input) = at_the_radio();
    w.in_service();
    hears_the_radio(&mut w, 2000);
    w.name_input(None);
    hears_nothing(&mut w);
    let mark = w.mark();
    w.name_input(Some(&input));
    hears_the_radio(&mut w, 2000);
    assert!(w.blocks(mark, A)[0].new_start);
}
