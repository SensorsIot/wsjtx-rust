//! The product's Windows sound at a real output AudioEndpoint, the USB Audio CODEC of the real
//! IC-7300: it opens by its id, also after a close, the radio gives output power while a tone
//! plays and none in silence, and the end of the sound is told on time (the promises of
//! 'CL-009-08' and 'CL-009-15'); from an audio drive of 0 dB the ALC is within its limit before a
//! tone as long as an FT4 message, 4.48 s, ends, and the audio drive is not far too low then
//! ('CL-044-12').
//!
//! The test runs in the suite hamlib-ic7300 alone. TC-008-006 and TC-008-008 are also proven at
//! AudioOutputSeam, which says nothing about WindowsAudio. How it keys stands in common::keying.
//!
//! **What it does to the radio**: four keyings in the run, on 20, 15, 10 or 40 m, at RF POWER
//! `0012` (4.7 %, civ::keying_for_the_sound) at the most, which the product sets to the 4 percent
//! entered for every band: one of silence for some 3 s, then a steady tone once for some 4.5 s and
//! twice for some 3 s, no QSO and no CQ. They are one test, so that nothing keys after one of them
//! has failed. An output power above 5 % ends the test at once. Before each keying the test listens
//! on the radio's receive audio, on one dial after another, until it has found a frequency free
//! (heard::heard_at), else it is inconclusive, as it is without the radio or its AudioEndpoints; its
//! output has a line for each dial. Every setting is put back and read back by civ::Kept.

mod common;

use common::civ;
use common::heard::{codec, tone_of};
use common::keying::{
    keyed_with, Codec, Course, Metered, ALC_TONE_MS, FIRST_DIAL_HZ, PO_OF_A_TONE, TONE_HZ, TONE_MS,
};
use wsjt_rust_radiocontroller::level_monitor;
use wsjt_rust_settings::AudioDirection::{Input, Output};

/// The lowest audio drive in dB the shack may find from 0 dB at the real IC-7300.
const LOWEST_FOUND_DB: i64 = -25;

/// Hamlib's level in whole percent, as the product judges it.
fn rounded(level: f64) -> f64 {
    (level * 100.0).round() / 100.0
}

/// The operator's sound reaches his radio, ends when it should, and is in order at the radio before
/// the transmission ends, from an audio drive that is far too high: else his signal is not on the
/// air, or is a broad one, or far weaker than it need be.
// Proves: TC-008-006, TC-008-008, TC-044-032
#[test]
#[ignore = "needs the real IC-7300 and keys it; runs in the suite hamlib-ic7300"]
fn a_tone_to_the_output_named_by_its_id_gives_output_power_and_ends_on_time() {
    civ::the_real_radio_is_there_and_receives();
    let codec = Codec {
        input: codec(Input),
        output: codec(Output),
    };
    let _radio = civ::keying_for_the_sound();
    civ::set_dial_hz(FIRST_DIAL_HZ as u64);
    assert_eq!(civ::dial_hz(), FIRST_DIAL_HZ);

    let silence = keyed_with(&codec, Course::Opened, &vec![0.0; TONE_MS * 48]).first_po;
    let with_a_tone = |output: Course, ms: usize| -> Metered {
        let metered = keyed_with(&codec, output, &tone_of(TONE_HZ, ms));
        let po = metered.first_po;
        assert!(
            po - silence >= PO_OF_A_TONE,
            "{output:?}: output power {po} with the tone, {silence} in silence"
        );
        metered
    };

    let Metered {
        alc,
        lowest_drive_db,
        ..
    } = with_a_tone(Course::Opened, ALC_TONE_MS);
    let limit = level_monitor::ALC_LIMIT_PCT as f64 / 100.0;
    assert!(
        alc.first().is_some_and(|first| rounded(*first) > limit),
        "inconclusive: the radio is not overdriven at 0 dB: ALC {alc:?}"
    );
    assert!(
        alc.last().is_some_and(|last| rounded(*last) <= limit),
        "the ALC is within its limit before the tone ends: ALC {alc:?}"
    );
    assert!(
        lowest_drive_db >= LOWEST_FOUND_DB,
        "the drive found is not below {LOWEST_FOUND_DB} dB, else the signal is far too weak: \
         {lowest_drive_db} dB, ALC {alc:?}"
    );

    for output in [Course::ClosedWhileOpening, Course::ClosedWhileOpen] {
        with_a_tone(output, TONE_MS);
    }
}
