//! TC-008-006 and TC-008-008 with a real output AudioEndpoint: it is opened by its id and plays
//! the audio of a transmission to its end ('CL-009-08', 'CL-009-15'). The encodings and the ends
//! no cable gives stand in crates/radiocontroller/tests/tc_008_006_output_formats.rs.
//!
//! These tests run only in the suite hamlib-simulator. Needed: the Hi-Fi Cable of VB-Audio, both
//! ends at 48000 Hz, not muted and at their full volume, and nobody else playing on it: no
//! station and no band simulator. No radio: a TestFake stands at HamlibSeam and no serial port is
//! opened. Without the cable the tests fail: the VerificationCase is inconclusive then.
//!
//! What is played is heard at the other end of the cable through the product's input
//! AudioEndpoint, which TC-002-002 proves with a sound the product did not make. In a TestRun on
//! the real IC-7300 (common::real) the tests skip: they hear what is transmitted on the cable.

mod common;

use common::real::skips_on_the_real_radio;

/// Why the tests skip on the real radio.
const ON_THE_CABLE: &str = "hears the transmitted audio on the Hi-Fi Cable";

use common::cables::{
    flaws_of, heard, id_of, ms_of, peak_of, played_peak, samples_of, tone_of, within_1_db, HIFI_IN,
    HIFI_OUT,
};
use common::shack::{Event, Setup, World, A};
use wsjt_rust_radiocontroller::{RadioNotReady, WindowsAudio};
use wsjt_rust_settings::AudioDirection::{Input, Output};
use wsjt_rust_transmit::TransmitterUse::ForMessage;
use wsjt_rust_transmit::Waveform;

/// Not 1500 Hz, which turns by whole turns in every 32 samples at 48 kHz: a stretch of a 1500 Hz
/// tone the cable plays twice or leaves out shows no splice (cables::flaws_of).
const TONE_HZ: f64 = 1561.8;
const TONE_MS: usize = 3000;
/// How far the length of the tone heard may be from TONE_MS.
const LENGTH_MS: f64 = 30.0;
/// How long after the audio was ended some of it may still be on its way through Windows and the
/// cable, or be missing at its start.
const ON_ITS_WAY_MS: f64 = 300.0;

/// A shack that plays on the cable and hears the cable's other end, not yet in service, and the
/// id of the output.
fn on_the_cable() -> (World, String) {
    let output = id_of(HIFI_IN, Output);
    let input = id_of(HIFI_OUT, Input);
    let setup = Setup::cat().direct().with(|s| {
        s.output_audio_endpoint = Some(output.clone());
        s.input_audio_endpoint = Some(input);
    });
    let setup = Setup {
        real_time: true,
        ..setup
    };
    let world = World::filled(setup, |seams| {
        seams.audio_output = Box::new(WindowsAudio);
        seams.audio_input = Box::new(WindowsAudio);
    });
    (world, output)
}

fn linked_on_the_cable() -> (World, String) {
    let (mut w, output) = on_the_cable();
    w.link();
    w.until("the cable heard", 5000, |w| w.audio_ready(A));
    (w, output)
}

/// The radio is keyed and a tone of TONE_MS given to play; from where on it is heard.
#[track_caller]
fn begins(w: &mut World) -> usize {
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let samples = tone_of(TONE_HZ, TONE_MS);
    let skip_samples = 0;
    w.rc.waveform(
        A,
        Waveform {
            samples,
            skip_samples,
        },
    );
    w.pump();
    w.until("the start of the audio", 1000, |w| {
        w.happened(mark, &Event::AudioStarted(A)) == 1
    });
    mark
}

fn peak(w: &World) -> f64 {
    played_peak(w.settings.kept_common_audio_drive)
}

/// The whole tone plays, at its pitch, its level and its length, and then its end is given.
#[track_caller]
fn plays_to_the_end(w: &mut World) {
    let expected = peak(w);
    let mark = begins(w);
    w.until("the end of the audio", 2 * TONE_MS as i64, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
    let ended = w.when(mark, &Event::AudioEnded(A))[0];
    let started = w.when(mark, &Event::AudioStarted(A))[0];
    assert!(ended - started >= TONE_MS as i64 - 50, "ended too soon");
    w.release(A, false);
    w.run_ms(1000);
    let blocks = w.blocks(mark, A);
    let samples = samples_of(&blocks);
    let tone = heard(&samples, expected);
    let length = ms_of(tone);
    if (length - TONE_MS as f64).abs() > LENGTH_MS {
        // A silence or a splice inside the tone, or a loss of the slice audio, is what the cable
        // makes when it resyncs; the product would make the same: no length can be judged.
        let flaws = flaws_of(&blocks, expected, TONE_HZ);
        assert!(
            flaws.is_empty(),
            "inconclusive: the tone heard is {length} ms of {TONE_MS}, and the recording has {flaws:?}"
        );
        panic!("the tone heard is {length} ms of {TONE_MS}, whole and without a splice");
    }
    // Before half of it, where the reading of the meters may move the level.
    let second = &tone[1200..13_200];
    assert!(
        within_1_db(peak_of(second, TONE_HZ), expected),
        "{} for {expected}",
        peak_of(second, TONE_HZ)
    );
}

/// The audio is ended so after a second: the sound stops at once, and no end is given.
#[track_caller]
fn stops_at(w: &mut World, end: impl FnOnce(&mut World)) {
    let expected = peak(w);
    let mark = begins(w);
    let started = w.clock.passed_ms();
    w.run_ms(1000);
    end(w);
    let played = (w.clock.passed_ms() - started) as f64;
    w.run_ms(TONE_MS as i64);
    let samples = samples_of(&w.blocks(mark, A));
    let tone = ms_of(heard(&samples, expected));
    assert!(
        (played - ON_ITS_WAY_MS..=played + ON_ITS_WAY_MS).contains(&tone),
        "{tone} ms of {played}"
    );
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
}

// Proves: TC-008-006-P
#[test]
#[ignore = "needs the Hi-Fi Cable, free; runs in the suite hamlib-simulator"]
fn the_output_named_by_its_id_plays_what_it_is_given() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, _) = linked_on_the_cable();
    plays_to_the_end(&mut w);
    assert_eq!(w.not_ready(), []);
}

// Factor: closeAt=whileOpening
// Proves: TC-008-006-P
#[test]
#[ignore = "needs the Hi-Fi Cable, free; runs in the suite hamlib-simulator"]
fn an_output_closed_while_it_opens_stays_closed_and_opens_again_when_named() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, output) = on_the_cable();
    w.in_service();
    w.name_output(None);
    w.run_ms(3000);
    assert!(w.not_ready().contains(&RadioNotReady::LinkMissing));
    w.name_output(Some(&output));
    w.until_ready();
    w.until("the cable heard", 5000, |w| w.audio_ready(A));
    plays_to_the_end(&mut w);
}

// Factor: closeAt=whileOpen
// Proves: TC-008-006-P
#[test]
#[ignore = "needs the Hi-Fi Cable, free; runs in the suite hamlib-simulator"]
fn an_open_output_is_closed_and_opens_again_when_named() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, output) = linked_on_the_cable();
    w.name_output(None);
    w.run_ms(1000);
    assert!(w.not_ready().contains(&RadioNotReady::LinkMissing));
    w.name_output(Some(&output));
    w.until_ready();
    plays_to_the_end(&mut w);
}

// Proves: TC-008-008-P
#[test]
#[ignore = "needs the Hi-Fi Cable, free; runs in the suite hamlib-simulator"]
fn two_transmissions_each_play_to_their_end() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, _) = linked_on_the_cable();
    plays_to_the_end(&mut w);
    w.until_released();
    plays_to_the_end(&mut w);
}

// Factor: ending=halted
// Proves: TC-008-008-P
#[test]
#[ignore = "needs the Hi-Fi Cable, free; runs in the suite hamlib-simulator"]
fn a_halt_ends_the_sound_at_once_without_an_end() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, _) = linked_on_the_cable();
    stops_at(&mut w, |w| {
        w.halt_audio(A);
        w.release(A, false);
    });
}

// Factor: ending=closed
// Proves: TC-008-008-P
#[test]
#[ignore = "needs the Hi-Fi Cable, free; runs in the suite hamlib-simulator"]
fn a_close_of_the_output_ends_the_sound_at_once_without_an_end() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, _) = linked_on_the_cable();
    stops_at(&mut w, |w| w.name_output(None));
}
