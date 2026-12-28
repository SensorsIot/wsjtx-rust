//! TC-044-031: the LevelMode follows the ALC of the last reading ('CL-044-12').

mod common;

use common::radio::{Does, X};
use common::{Setup, World, A};
use wsjt_rust_radiocontroller::LevelMode;
use wsjt_rust_transmit::TransmitterUse::ForTune;

/// The longest wait for a reading of the tone's meters, one that gets no answer included.
const READING_MAX_MS: i64 = 10_000;

/// Whether the last reading that succeeded gave an ALC; none before the first.
fn alc_read(w: &World) -> Option<bool> {
    w.twin().meters.map(|m| m.alc.is_some())
}

/// The audio drive is the operator's while the radio gives no ALC, and the shack's again as soon as
/// it gives one: with a wrong levelMode the wrong one of them sets the signal that goes out. A
/// reading that fails says nothing of the ALC and takes the audio drive from nobody.
// Proves: TC-044-031
#[test]
fn a_reading_without_an_alc_makes_the_level_mode_manual_and_one_with_it_automatic_again() {
    let mut w = World::linked(Setup::cat().direct());
    w.radio.set(|r| r.alc = None);
    assert_eq!(alc_read(&w), None, "no reading yet");
    w.tone_for(A, ForTune);

    w.until("a reading without an ALC", READING_MAX_MS, |w| {
        alc_read(w) == Some(false)
    });
    assert_eq!(
        w.twin().level_mode,
        LevelMode::Manual,
        "without an ALC the operator sets the audio drive"
    );

    w.radio.set(|r| r.alc = Some(0.01));
    w.until("a reading with an ALC", READING_MAX_MS, |w| {
        alc_read(w) == Some(true)
    });
    assert_eq!(
        w.twin().level_mode,
        LevelMode::Automatic,
        "with an ALC the shack sets the audio drive again"
    );

    w.radio.always(X::ReadMeter, Does::NoAnswer);
    w.until("a reading that fails", READING_MAX_MS, |w| {
        w.twin().meter_read_failed
    });
    assert_eq!(
        w.twin().level_mode,
        LevelMode::Automatic,
        "a reading that fails leaves the audio drive with the shack"
    );
}
