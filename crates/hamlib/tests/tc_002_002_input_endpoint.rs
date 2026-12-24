//! TC-002-002 with a real input AudioEndpoint: it is opened by its id and its sound comes as the
//! slice audio ('CL-008-14'). What no cable gives stands in
//! crates/radiocontroller/tests/tc_002_002_packets.rs.
//!
//! These tests run only in the suite hamlib-simulator. Needed: the VB-Audio Virtual Cable, both
//! ends at 48000 Hz, not muted and at their full volume, and the FT-8 Band Simulator playing a
//! steady tone of 1000 Hz with a peak of -24 dBFS on both channels to "CABLE Input"
//! (`signal_generate` of kind tones with frequencies_hz [1000] and peak_dbfs -24, `signal_start`
//! to the WASAPI output of that name, repeated or started again until the tests have ended), and
//! nobody else on that cable. No radio: a TestFake stands at HamlibSeam and no serial port is
//! opened. Without the cable a test ends as inconclusive; a tone that is not heard fails it, as
//! only the input under test stands between. In a TestRun on the real IC-7300 (common::real) the
//! tests skip: no band simulator plays then.

mod common;

use common::real::{skips_on_the_real_radio, tester, TESTER_MS};

/// Why the tests skip on the real radio.
const ON_THE_CABLE: &str = "hears the tone of the FT-8 Band Simulator on CABLE";

use common::cables::{id_of, peak_of, samples_of, within_1_db, CABLE_OUT};
use common::shack::{Setup, World, A};
use wsjt_rust_radiocontroller::{AudioCondition, WindowsAudio};
use wsjt_rust_settings::AudioDirection;

const TONE_HZ: f64 = 1000.0;
const TONE_DBFS: f64 = -24.0;
/// 200 ms of the slice audio: whole turns of the tone.
const WINDOW: usize = 2400;

/// A shack that hears the cable, not yet in service, and the id of the input.
fn on_the_cable() -> (World, String) {
    let input = id_of(CABLE_OUT, AudioDirection::Input);
    let setup = Setup::cat().with(|s| s.input_audio_endpoint = Some(input.clone()));
    let setup = Setup {
        real_time: true,
        ..setup
    };
    let world = World::filled(setup, |seams| seams.audio_input = Box::new(WindowsAudio));
    (world, input)
}

/// The tone of the band simulator is in the slice audio from here on, at its pitch and level.
#[track_caller]
fn hears_the_tone(w: &mut World) {
    w.until("the slice audio", 10_000, |w| w.audio_ready(A));
    let condition = w.slice(A).audio_condition;
    assert_eq!(condition, AudioCondition::AudioRunning);
    let expected = 10_f64.powf(TONE_DBFS / 20.0);
    let mark = w.mark();
    w.run_ms(1000);
    tester("signal_start of the tone of 1000 Hz at -24 dBFS to CABLE Input, if it does not play");
    w.until("the tone of the band simulator", TESTER_MS, |w| {
        let samples = samples_of(&w.blocks(mark, A));
        let last = samples.len().saturating_sub(WINDOW);
        let peak = peak_of(&samples[last..], TONE_HZ);
        samples.len() >= WINDOW && within_1_db(peak, expected)
    });
}

/// No slice audio comes, and none is named.
#[track_caller]
fn hears_nothing(w: &mut World) {
    let condition = w.slice(A).audio_condition;
    assert_eq!(condition, AudioCondition::NoAudioEndpoint);
    let mark = w.mark();
    w.run_ms(3000);
    assert_eq!(w.blocks(mark, A), [], "no packet follows");
    assert!(!w.audio_ready(A));
}

// Proves: TC-002-002-P
#[test]
#[ignore = "needs the tone of the band simulator on CABLE; runs in the suite hamlib-simulator"]
fn the_input_named_by_its_id_is_heard() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, _) = on_the_cable();
    w.in_service();
    hears_the_tone(&mut w);
    let mark = w.mark();
    w.run_ms(10_000);
    let blocks = w.blocks(mark, A);
    let ms = common::cables::ms_of(&samples_of(&blocks));
    assert!((9800.0..10_200.0).contains(&ms), "{ms} ms of sound in 10 s");
    assert_eq!(blocks.iter().filter(|b| b.new_start).count(), 0);
}

// Factor: closeAt=whileOpening
// Proves: TC-002-002-P
#[test]
#[ignore = "needs the tone of the band simulator on CABLE; runs in the suite hamlib-simulator"]
fn an_input_closed_while_it_opens_gives_nothing_and_opens_again_when_named() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, input) = on_the_cable();
    w.in_service();
    w.name_input(None);
    hears_nothing(&mut w);
    w.name_input(Some(&input));
    hears_the_tone(&mut w);
}

// Factor: closeAt=whileOpen
// Proves: TC-002-002-P
#[test]
#[ignore = "needs the tone of the band simulator on CABLE; runs in the suite hamlib-simulator"]
fn an_open_input_is_closed_and_opens_again_when_named() {
    if skips_on_the_real_radio(ON_THE_CABLE) {
        return;
    }
    let (mut w, input) = on_the_cable();
    w.in_service();
    hears_the_tone(&mut w);
    w.name_input(None);
    hears_nothing(&mut w);
    let mark = w.mark();
    w.name_input(Some(&input));
    hears_the_tone(&mut w);
    assert!(w.blocks(mark, A)[0].new_start);
}
