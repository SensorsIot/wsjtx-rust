//! TC-044-028: a level found on the operator's request, with the radio and the output
//! AudioEndpoint real ('CL-044-23').
//!
//! It runs only in the suite hamlib-simulator, with what tc_009_019_exchanges.rs needs, and:
//! - the Hi-Fi Cable of VB-Audio, its "Hi-Fi Cable Input" not muted and at its full volume, is
//!   the sound input of the simulated radio;
//! - the ALC of the simulator is 0 while the audio on that cable is at a level of
//!   levelFinding::startDb and above 0 from some level below txLevel::levelMaxDb on, either as it
//!   follows the audio or set by the tester when the test says so;
//! - its output power stays at 100 % or below and its SWR below 3.
//!
//! Without them the test fails: the VerificationCase is inconclusive then.
//!
//! On the real IC-7300 (common::real) the product plays to the radio's USB Audio CODEC, and the
//! ALC is the radio's own: it must stay 0 at levelFinding::startDb and rise above 0 below
//! txLevel::levelMaxDb with the radio's USB MOD level.

mod common;

use common::cables::{id_of, HIFI_IN};
use common::real::{on_the_real_radio, play_endpoint};
use common::shack::radio::X;
use common::shack::{Setup, World, A};
use common::{civ, ends, on_the_radio, tester, until_linked, until_slice_live};
use wstx_radiocontroller::{
    level_finding, tx_level, HamlibAnswer, HamlibExchange, LevelResult, Meter, WindowsAudio,
};
use wstx_settings::AudioDirection;

/// The radio linked, its sound input fed by the cable or, on the real radio, by its CODEC.
fn linked_with_the_cable() -> (World, common::Log) {
    let output = if on_the_real_radio() {
        play_endpoint()
    } else {
        id_of(HIFI_IN, AudioDirection::Output)
    };
    let setup = Setup::cat().with(|s| s.output_audio_endpoint = Some(output));
    let (mut w, log) = on_the_radio(setup, None, |seams| {
        seams.audio_output = Box::new(WindowsAudio);
    });
    w.in_service();
    until_linked(&mut w);
    until_slice_live(&mut w, A);
    (w, log)
}

// Proves: TC-044-028-P
#[test]
#[ignore = "needs the IC-7300 simulator and the Hi-Fi Cable, or the real IC-7300; see common::real"]
fn the_level_below_the_first_alc_of_the_radio_is_found_and_set() {
    let _radio = civ::keying();
    let (mut w, log) = linked_with_the_cable();
    let mark = log.mark();
    w.find_level(A);
    w.until("the finding", 10_000, |w| w.twin().finding);
    // The ALC at levelFinding::startDb is read before the tester raises it: the first step's
    // reading is that of startDb.
    let alc_read = |log: &common::Log| {
        log.of(mark, X::ReadMeter)
            .iter()
            .any(|e| e.exchange == HamlibExchange::ReadMeter(Meter::Alc))
    };
    w.until("the first ALC reading", 10_000, |_| alc_read(&log));
    if !on_the_real_radio() {
        tester("raise the ALC of the simulator above 0 now, if it does not follow the audio");
    }
    w.until("the end of the finding", 60_000, |w| !w.twin().finding);
    w.until_released();

    assert_eq!(w.twin().result, Some(LevelResult::LevelSet));
    let alc: Vec<HamlibAnswer> = log
        .of(mark, X::ReadMeter)
        .iter()
        .filter(|e| e.exchange == HamlibExchange::ReadMeter(Meter::Alc))
        .map(|e| e.answer().expect("the ALC of each step").clone())
        .collect();
    let steps = alc.len() as i64;
    assert!(steps >= 2, "{alc:?}");
    let last_db = level_finding::START_DB + (steps - 1) * tx_level::STEP_DB;
    assert_eq!(w.twin().common_tx_level, last_db - tx_level::STEP_DB);
    let (last, before) = alc.split_last().expect("readings");
    let none = |a: &HamlibAnswer| matches!(a, HamlibAnswer::Level(l) if (l * 100.0).round() == 0.0);
    assert!(before.iter().all(none), "{alc:?}");
    assert!(!none(last), "{alc:?}");
    ends(w);
    assert!(!civ::transmitting());
}
