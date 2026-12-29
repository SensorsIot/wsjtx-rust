//! The product's Windows sound at a real output AudioEndpoint, the USB Audio CODEC of the real
//! IC-7300: it opens by its id, also after a close, the radio shows a message in its output power or
//! its ALC, the end of the sound is told on time, and what goes to the radio is each message unbroken
//! and at one level (the promises of 'CL-009-06', 'CL-009-08' and 'CL-009-15'). From an audio drive of
//! 0 dB the ALC is within its limit in the third message at the latest, and the audio drive goes no
//! farther down than the ALC asks for ('CL-044-12').
//!
//! The test runs in the suite hamlib-ic7300 alone. TC-008-006 and TC-008-008 are also proven at
//! AudioOutputSeam, which says nothing about WindowsAudio. How it keys stands in common::keying, how
//! it records the way to the radio in common::recorded.
//!
//! **What it does to the radio**: four keyings in the run, on 20, 15, 10 or 40 m, at RF POWER
//! `0012` (4.7 %, civ::keying_for_the_sound) at the most, which the product sets to the 4 percent
//! entered for every band: one of silence for some 5 s, then a steady tone in place of a message three
//! times for some 6 s, no QSO and no CQ. They are one test, so that nothing keys after one of them has
//! failed. An output power above 5 % ends the test at once. Before each keying the test listens on the
//! radio's receive audio, on one dial after another, until it has found a frequency free
//! (heard::heard_at), else it is inconclusive, as it is without the radio or its AudioEndpoints; its
//! output has a line for each dial. Every setting is put back and read back by civ::Kept.

mod common;

use common::civ;
use common::heard::{codec, tone_of};
use common::keying::{
    keyed_with, Codec, Course, ALC_OF_A_TONE, FIRST_DIAL_HZ, MESSAGE_MS, PO_OF_A_TONE, SILENCE_MS,
    TONE_HZ,
};
use wsjt_rust_settings::AudioDirection::{Input, Output};

/// The ALC limit on Hamlib's scale.
const ALC_LIMIT: f64 = 0.02;
/// The ALC of the real IC-7300 falls by 6 to 7 percent per dB of audio drive. A drive lowered by more
/// than 1 dB for each 4 percent, and the 1 dB of rounding, is far too low, on whatever band.
const LEAST_ALC_PER_DB: f64 = 4.0;
/// How far the last ALC may lie from each of the two before it: two steps of the radio's meter, each
/// 1/120. Farther off the meter still moves, and its reading judges nothing.
const SETTLED: f64 = 0.017;

/// The last ALC of a message, in whole percent on Hamlib's scale, as the product judges it. The
/// product reads it about once a second, so readings are counted here and not the time between them.
#[track_caller]
fn settled(alc: &[(u128, f64)]) -> f64 {
    let [.., (_, second_last_but_one), (_, last_but_one), (last_ms, last)] = *alc else {
        panic!("inconclusive: fewer than three readings of the ALC: {alc:?}");
    };
    let agrees = |before: f64| (last - before).abs() <= SETTLED;
    assert!(
        last_ms >= 5000 && agrees(last_but_one) && agrees(second_last_but_one),
        "inconclusive: the ALC has not settled: the last reading comes before 5000 ms or is not within \
         {SETTLED} of the two before it, ALC {alc:?}"
    );
    (last * 100.0).round() / 100.0
}

// The operator needs messages that reach the rig whole, disturb nobody beside their signal and end on
// time, also on a band he uses for the first time.
// Proves: TC-008-006, TC-008-008, TC-044-038
#[test]
#[ignore = "needs the real IC-7300 and keys it; runs in the suite hamlib-ic7300"]
fn messages_reach_the_radio_whole_end_on_time_and_have_the_alc_within_its_limit_at_the_third() {
    civ::the_real_radio_is_there_and_receives();
    let codec = Codec {
        input: codec(Input),
        output: codec(Output),
    };
    let _radio = civ::keying_for_the_sound();
    civ::set_dial_hz(FIRST_DIAL_HZ as u64);
    assert_eq!(civ::dial_hz(), FIRST_DIAL_HZ);

    let nothing = vec![0.0; SILENCE_MS * 48];
    let silence = keyed_with(&codec, Course::Opened, 0, &nothing);
    let silent_po = silence.first_po;
    let silent_alc = silence.alc.iter().map(|(_, alc)| *alc).fold(0.0, f64::max);

    let message = tone_of(TONE_HZ, MESSAGE_MS);
    let mut drive_db = 0;
    let mut was_within_limit = false;
    // The outputs that were closed play first, while the drive is high enough for the meters to show
    // the tone. In the third both meters may read as in silence: its recording is judged, and its ALC.
    for (number, output) in [
        (1, Course::ClosedWhileOpening),
        (2, Course::ClosedWhileOpen),
        (3, Course::Opened),
    ] {
        let played = keyed_with(&codec, output, drive_db, &message);
        if let Err(why) = &played.tone {
            panic!("{why}; message {number}, {output:?}, at {drive_db} dB on its way to the radio");
        }
        let po = played.first_po;
        let alc = settled(&played.alc);
        assert!(
            number == 3 || po - silent_po > PO_OF_A_TONE || alc - silent_alc > ALC_OF_A_TONE,
            "message {number}, {output:?}, at {drive_db} dB does not reach the radio: output power \
             {po} and ALC {alc}, in silence {silent_po} and {silent_alc}"
        );
        assert!(
            number != 1 || alc > ALC_LIMIT,
            "inconclusive: the radio is not overdriven at 0 dB: ALC {alc}"
        );
        // Once within the limit, the product tries 1 dB more.
        was_within_limit |= alc <= ALC_LIMIT;
        assert!(
            number != 3 || was_within_limit,
            "the ALC is within its limit in the third message at the latest, else the signal is \
             broad: ALC {alc} at {drive_db} dB"
        );
        let lower_by = drive_db - played.next_drive_db;
        assert!(
            lower_by as f64 <= alc * 100.0 / LEAST_ALC_PER_DB + 1.0,
            "the drive goes down no farther than the ALC asks for, else the signal is far too weak: \
             by {lower_by} dB from {drive_db} dB at ALC {alc}"
        );
        drive_db = played.next_drive_db;
    }
}
