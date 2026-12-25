//! TC-008-008 at AudioOutputSeam: the end of a waveform, given when its last frame has played, and
//! no end of one that is halted or closed ('CL-009-15').

mod common;

use common::sound::{same, scale};
use common::{waveform_of, Event, Setup, World, A, OUT, STEP_MS, TRANSMISSION_MS};
use wsjt_rust_transmit::TransmitterUse::ForMessage;
use wsjt_rust_transmit::Waveform;

/// The level of common::cat_settings.
const KEPT_DB: i64 = -10;

#[track_caller]
fn keyed() -> World {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    w
}

fn ends(w: &World, mark: usize) -> usize {
    w.happened(mark, &Event::AudioEnded(A))
}

/// The samples of the sound played so far on the first opening.
fn heard(w: &World) -> Vec<f32> {
    w.output.sound(0, 0)
}

// Proves: TC-008-008-P
#[test]
fn two_waveforms_in_a_row_play_whole_and_each_ends_with_its_last_sample() {
    let mut w = keyed();
    let first = waveform_of(TRANSMISSION_MS);
    // Another length and other samples, so that neither can stand for the other.
    let second: Vec<f32> = waveform_of(2000).iter().rev().map(|s| -s).collect();
    let mut before = 0;
    for samples in [first, second] {
        let mark = w.mark();
        let waveform = Waveform {
            samples: samples.clone(),
            skip_samples: 0,
        };
        w.rc.waveform(A, waveform);
        w.pump();
        // Up to its last sample no end is given, and at the latest two steps after it one is.
        while heard(&w).len() - before < samples.len() {
            assert_eq!(ends(&w, mark), 0, "before its last sample has played");
            w.step();
            let started = w.when(mark, &Event::AudioStarted(A))[0];
            assert!(w.clock.passed_ms() - started < 2 * TRANSMISSION_MS);
        }
        w.run_ms(2 * STEP_MS);
        assert_eq!(ends(&w, mark), 1, "at its last sample");
        // The radio stays keyed for a while, and nothing more plays and no second end comes.
        w.run_ms(200);
        assert_eq!(ends(&w, mark), 1);
        same(&heard(&w)[before..], &samples, scale(KEPT_DB));
        before = heard(&w).len();
    }
    assert_eq!(w.output.openings(), [OUT], "on one output kept open");
}

/// A waveform has played for a second, and more of it is written than has played.
#[track_caller]
fn playing() -> (World, usize, Vec<f32>) {
    let mut w = keyed();
    let mark = w.mark();
    let samples = w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(1000);
    assert!(w.output.last(|s| s.frames() > s.played));
    (w, mark, samples)
}

/// Nothing of the waveform plays from now on, on any opening, and no end is given.
#[track_caller]
fn plays_no_more(w: &mut World, mark: usize, samples: &[f32]) {
    let played = heard(w);
    assert!(!played.is_empty() && played.len() < samples.len());
    same(&played, &samples[..played.len()], scale(KEPT_DB));
    w.run_ms(2 * TRANSMISSION_MS);
    assert_eq!(heard(w).len(), played.len(), "nothing plays after");
    for opening in 1..w.output.openings().len() {
        assert!(w.output.sound(opening, 0).is_empty(), "opening {opening}");
    }
    assert_eq!(ends(w, mark), 0, "no end is given");
}

// Factor: ending=halted
// Proves: TC-008-008-P
#[test]
fn a_waveform_halted_plays_no_more_and_gives_no_end() {
    let (mut w, mark, samples) = playing();
    w.halt_audio(A);
    plays_no_more(&mut w, mark, &samples);
    assert_eq!(w.output.openings(), [OUT], "the output stays open");
}

// Factor: ending=closed
// Proves: TC-008-008-P
#[test]
fn a_waveform_whose_output_is_closed_plays_no_more_and_gives_no_end() {
    let (mut w, mark, samples) = playing();
    w.name_output(None);
    w.run_ms(100);
    assert_eq!(w.output.held(), [""; 0]);
    w.name_output(Some(OUT));
    w.run_ms(100);
    assert_eq!(w.output.held(), [OUT], "opened again");
    plays_no_more(&mut w, mark, &samples);
}
