//! The product's Windows sound at a real output AudioEndpoint, the USB Audio CODEC of the real
//! IC-7300: it opens by its id, also after a close, the radio gives output power while a tone
//! plays and none in silence, and the end of the sound is told on time (the promises of
//! 'CL-009-08' and 'CL-009-15').
//!
//! The test runs in the suite hamlib-ic7300 alone. It carries no TestTag on purpose: TC-008-006 and
//! TC-008-008 are proven at AudioOutputSeam, which says nothing about WindowsAudio.
//!
//! **What it does to the radio**: four keyings of about 3 s in the run, on 20 m, at RF POWER `0012`
//! (5 %, civ::keying_for_the_sound), one of silence and three of a steady tone: no QSO and no CQ.
//! They are one test, so that nothing keys after one of them has failed. An output power above 5 %
//! ends the test at once. Before each keying the test listens on the radio's receive audio until it
//! has found a frequency free (heard::not_free), else it is inconclusive, as it is without the
//! radio or its AudioEndpoints. Every setting is put back and read back by civ::Kept.

mod common;

use std::io::{stderr, Write};

use common::heard::{codec, not_free, samples_of, tone_of, LISTEN_MS};
use common::shack::radio::X;
use common::shack::{working_frequency, Event, Setup, World, A, DIAL_20M_FT4, DIAL_20M_FT8};
use common::{civ, ends, on_the_radio, until_linked, Log};
use wsjt_rust_radiocontroller::{
    HamlibAnswer, HamlibExchange, Meter, RadioControllerSeams, RadioNotReady, WindowsAudio,
};
use wsjt_rust_settings::AudioDirection::{Input, Output};
use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_transmit::TransmitterUse::ForMessage;
use wsjt_rust_transmit::Waveform;

const TONE_HZ: f64 = 1561.8;
const TONE_MS: usize = 3000;
const TX_LEVEL_DB: i64 = -6;
/// How much sooner and later than its length the end of the sound may be told.
const SOONER_MS: i64 = 50;
const LATER_MS: i64 = 1000;

/// As Hamlib's level: 5 % of the full output power, raw 21 of the radio's meter.
const PO_LIMIT: f64 = 0.05;
/// How much more a tone reads than silence, at least.
const PO_OF_A_TONE: f64 = 0.012;

/// The dials in Hz the test keys at: where all modes are allowed on 20 m, above the working
/// frequencies of FT8 and FT4, WSPR and the beacons at 14.100 MHz.
const DIALS_HZ: [f64; 5] = [
    14_110_000.0,
    14_113_000.0,
    14_116_000.0,
    14_119_000.0,
    14_122_000.0,
];

/// What happens to the output before the keying.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Course {
    /// It opens and stays open.
    Opened,
    ClosedWhileOpening,
    ClosedWhileOpen,
}

/// The radio's two AudioEndpoints.
struct Codec {
    input: String,
    output: String,
}

/// A new radio controller at the radio, its output opened so, at rest and with TX_LEVEL_DB.
#[track_caller]
fn linked(codec: &Codec, output: Course) -> (World, Log) {
    let setup = Setup::cat().direct().with(|s| {
        s.input_audio_endpoint = Some(codec.input.clone());
        s.output_audio_endpoint = Some(codec.output.clone());
        s.kept_common_tx_level = TX_LEVEL_DB;
        assert!(s.kept_tx_levels.is_empty(), "no entry for the band");
        let dials = DIALS_HZ.map(|hz| working_frequency(Ft8, "20m", hz));
        s.working_frequencies.extend(dials);
    });
    let windows = |seams: &mut RadioControllerSeams| {
        seams.audio_input = Box::new(WindowsAudio);
        seams.audio_output = Box::new(WindowsAudio);
    };
    let (mut w, log) = on_the_radio(setup, None, windows);
    w.in_service();
    if output == Course::ClosedWhileOpening {
        closed_and_named_again(&mut w, codec);
    }
    until_linked(&mut w);
    if output == Course::ClosedWhileOpen {
        closed_and_named_again(&mut w, codec);
        w.until_ready();
    }
    w.until("the receive audio", 10_000, |w| w.audio_ready(A));
    assert_eq!(w.twin().common_tx_level, TX_LEVEL_DB);
    (w, log)
}

#[track_caller]
fn closed_and_named_again(w: &mut World, codec: &Codec) {
    w.name_output(None);
    w.run_ms(3000);
    assert!(w.not_ready().contains(&RadioNotReady::LinkMissing));
    w.name_output(Some(&codec.output));
}

/// Sets the dial where the frequency of the tone is free in the receive audio of LISTEN_MS, the
/// present dial first.
#[track_caller]
fn on_a_free_frequency(w: &mut World) {
    let dial = |w: &World| w.slice(A).actual_dial_frequency_hz;
    let mut dials = DIALS_HZ.to_vec();
    dials.sort_by_key(|hz| dial(w) != Some(*hz));
    let mut heard = Vec::new();
    for hz in dials {
        if dial(w) != Some(hz) {
            w.choose_frequency(A, "20m", hz);
            w.until("the dial", 5000, |w| dial(w) == Some(hz));
        }
        // The receiver's gain settles on the new frequency.
        w.run_ms(1000);
        let mark = w.mark();
        w.run_ms(LISTEN_MS);
        match not_free(&samples_of(&w.blocks(mark, A)), TONE_HZ) {
            None => return,
            Some(why) => heard.push(format!("{hz} Hz: {why}")),
        }
    }
    panic!("inconclusive: no free frequency on 20 m: {heard:?}");
}

/// The output power read since `mark`, as Hamlib's level.
fn output_power(log: &Log, mark: usize) -> Vec<f64> {
    let read = log.of(mark, X::ReadMeter);
    let po = read
        .iter()
        .filter(|e| e.exchange == HamlibExchange::ReadMeter(Meter::Po));
    po.filter_map(|e| match e.answer() {
        Some(HamlibAnswer::Level(level)) => Some(*level),
        _ => None,
    })
    .collect()
}

/// One keying with this sound of TONE_MS: the output power read in it. The end of the sound is told
/// once and on time.
#[track_caller]
fn keyed_with(codec: &Codec, output: Course, sound: &[f32]) -> f64 {
    let (mut w, log) = linked(codec, output);
    on_a_free_frequency(&mut w);
    let (exchanges, mark) = (log.mark(), w.mark());
    w.keyed_for(A, ForMessage);
    w.rc.waveform(
        A,
        Waveform {
            samples: sound.to_vec(),
            skip_samples: 0,
        },
    );
    w.pump();
    let ended = Event::AudioEnded(A);
    let given_up = w.clock.passed_ms() + TONE_MS as i64 + LATER_MS + 500;
    while w.happened(mark, &ended) == 0 && w.clock.passed_ms() < given_up {
        w.step();
        let power = output_power(&log, exchanges);
        if power.iter().any(|po| *po > PO_LIMIT) {
            w.halt_audio(A);
            w.release(A, true);
            w.until_released();
            ends(w);
            panic!("SAFETY: the output power {power:?} is above {PO_LIMIT}; {output:?}");
        }
    }
    w.release(A, false);
    w.until_released();
    w.run_ms(1000);
    let started = w.when(mark, &Event::AudioStarted(A));
    let told = w.when(mark, &ended);
    let power = output_power(&log, exchanges);
    let faults = (w.refusals(mark, A), w.halt_causes(mark), w.not_ready());
    let dial = w.slice(A).actual_dial_frequency_hz;
    ends(w);
    assert!(!civ::transmitting(), "the key is released");
    assert_eq!(Some(civ::dial_hz()), dial);
    let _ = writeln!(
        stderr(),
        "{output:?}: at {dial:?} Hz, output power {power:?}, audio {started:?} to {told:?} ms"
    );
    assert_eq!(faults, (vec![], vec![], vec![]), "{output:?}");
    let ([started], [told]) = (&started[..], &told[..]) else {
        panic!("{output:?}: started {started:?}, ended {told:?}, each once");
    };
    let length = TONE_MS as i64;
    let on_time = length - SOONER_MS..=length + LATER_MS;
    let after = told - started;
    assert!(on_time.contains(&after), "{output:?}: {after} ms");
    let [po] = power[..] else {
        panic!("{output:?}: the output power read once: {power:?}");
    };
    po
}

#[test]
#[ignore = "needs the real IC-7300 and keys it; runs in the suite hamlib-ic7300"]
fn a_tone_to_the_output_named_by_its_id_gives_output_power_and_ends_on_time() {
    civ::the_real_radio_is_there_and_receives();
    let codec = Codec {
        input: codec(Input),
        output: codec(Output),
    };
    let _radio = civ::keying_for_the_sound();
    civ::set_dial_hz(DIALS_HZ[0] as u64);
    assert_eq!(civ::dial_hz(), DIALS_HZ[0]);

    let silence = keyed_with(&codec, Course::Opened, &vec![0.0; TONE_MS * 48]);
    let tone = tone_of(TONE_HZ, TONE_MS);
    for output in [
        Course::Opened,
        Course::ClosedWhileOpening,
        Course::ClosedWhileOpen,
    ] {
        let po = keyed_with(&codec, output, &tone);
        assert!(
            po - silence >= PO_OF_A_TONE,
            "{output:?}: output power {po} with the tone, {silence} in silence"
        );
    }
}

/// The dials are on 20 m where a test may key, each 10 kHz or more from the working frequencies of
/// FT8 and FT4, and the tone at one of them is not at another.
#[test]
fn the_dials_of_the_test_are_away_from_the_working_frequencies() {
    for (n, hz) in DIALS_HZ.iter().enumerate() {
        assert!(common::real::keying_allowed_at(*hz) && *hz < 14_350_000.0);
        for used in [
            DIAL_20M_FT8,
            DIAL_20M_FT4,
            common::shack::DIAL_20M_FT8_OTHER,
        ] {
            assert!((hz - used).abs() >= 10_000.0, "{hz} beside {used}");
        }
        assert!(DIALS_HZ[..n].iter().all(|other| hz - other >= 3000.0));
    }
}
