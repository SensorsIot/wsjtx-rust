//! The product's Windows sound at a real output AudioEndpoint, the USB Audio CODEC of the real
//! IC-7300: it opens by its id, also after a close, the radio gives output power while a tone
//! plays and none in silence, and the end of the sound is told on time (the promises of
//! 'CL-009-08' and 'CL-009-15').
//!
//! The test runs in the suite hamlib-ic7300 alone. It carries no TestTag on purpose: TC-008-006 and
//! TC-008-008 are proven at AudioOutputSeam, which says nothing about WindowsAudio.
//!
//! **What it does to the radio**: four keyings of about 3 s in the run, on 20, 15, 10 or 40 m, at RF
//! POWER `0012` (4.7 %, civ::keying_for_the_sound), one of silence and three of a steady tone: no
//! QSO and no CQ. They are one test, so that nothing keys after one of them has failed. An output
//! power above 5 % ends the test at once. Before each keying the test listens on the radio's receive
//! audio, on one dial after another, until it has found a frequency free (heard::heard_at), else it
//! is inconclusive, as it is without the radio or its AudioEndpoints; its output has a line for each
//! dial. Every setting is put back and read back by civ::Kept.

mod common;

use std::cell::RefCell;
use std::io::{stderr, Write};

use common::heard::{codec, heard_at, samples_of, tone_of, LISTEN_MS};
use common::shack::radio::{range, X};
use common::shack::sound::{same, scale, Opens, FLOAT_STEREO};
use common::shack::{working_frequency, Event, Setup, World, A};
use common::{civ, ends, heard, on_the_radio, until_linked, Log};
use wsjt_rust_radiocontroller::{
    AudioCondition, AudioInputEvent, AudioOutputState, HamlibAnswer, HamlibExchange, Meter,
    RadioControllerSeams, RadioNotReady, WindowsAudio,
};
use wsjt_rust_settings::AudioDirection::{Input, Output};
use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_transmit::TransmitterUse::ForMessage;
use wsjt_rust_transmit::Waveform;

const TONE_HZ: f64 = 1561.8;
const TONE_MS: usize = 3000;
const AUDIO_DRIVE_DB: i64 = -6;
/// How much sooner and later than its length the end of the sound may be told.
const SOONER_MS: i64 = 50;
const LATER_MS: i64 = 1000;

/// As Hamlib's level: 5 % of the full output power, raw 21 of the radio's meter.
const PO_LIMIT: f64 = 0.05;
/// How much more a tone reads than silence, at least.
const PO_OF_A_TONE: f64 = 0.012;

/// The dials in Hz the test keys at, each with its band, in the order it tries them: where a test
/// may key, away from the working frequencies of FT8 and FT4, WSPR and the beacons.
const DIALS: [(&str, f64); 14] = [
    ("20m", 14_110_000.0),
    ("20m", 14_113_000.0),
    ("20m", 14_116_000.0),
    ("20m", 14_119_000.0),
    ("20m", 14_122_000.0),
    ("15m", 21_163_000.0),
    ("15m", 21_166_000.0),
    ("15m", 21_169_000.0),
    ("10m", 28_700_000.0),
    ("10m", 28_703_000.0),
    ("10m", 28_706_000.0),
    ("40m", 7_140_000.0),
    ("40m", 7_143_000.0),
    ("40m", 7_146_000.0),
];
/// The dial the shack takes up by itself.
const FIRST_DIAL_HZ: f64 = DIALS[0].1;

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

fn setup(codec: &Codec) -> Setup {
    Setup::cat().direct().with(|s| {
        s.input_audio_endpoint = Some(codec.input.clone());
        s.output_audio_endpoint = Some(codec.output.clone());
        s.kept_common_audio_drive = AUDIO_DRIVE_DB;
        assert!(s.kept_audio_drives.is_empty(), "no entry for the band");
        // The shack goes to the first of them by itself, so FT8's own is not among them.
        s.working_frequencies = DIALS
            .map(|(band, hz)| working_frequency(Ft8, band, hz))
            .to_vec();
    })
}

/// A new radio controller at the radio, its output opened so, at rest and with AUDIO_DRIVE_DB.
#[track_caller]
fn linked(codec: &Codec, output: Course) -> (World, Log) {
    let windows = |seams: &mut RadioControllerSeams| {
        seams.audio_input = Box::new(WindowsAudio);
        seams.audio_output = Box::new(WindowsAudio);
    };
    let (mut w, log) = on_the_radio(setup(codec), None, windows);
    w.in_service();
    until_it_opens(&mut w);
    if output == Course::ClosedWhileOpening {
        closed_and_named_again(&mut w, codec);
    }
    until_linked(&mut w);
    if output == Course::ClosedWhileOpen {
        closed_and_named_again(&mut w, codec);
        w.until_ready();
    }
    w.until("the receive audio", 10_000, |w| w.audio_ready(A));
    assert_eq!(w.twin().common_audio_drive, AUDIO_DRIVE_DB);
    (w, log)
}

/// The output's opening has begun. The radio controller shows only that of the input, which it begins
/// in the same run.
#[track_caller]
fn until_it_opens(w: &mut World) {
    w.until("the opening", 1000, |w| {
        w.slice(A).audio_condition == AudioCondition::AudioOpening
    });
}

#[track_caller]
fn closed_and_named_again(w: &mut World, codec: &Codec) {
    w.name_output(None);
    w.run_ms(3000);
    assert!(w.not_ready().contains(&RadioNotReady::LinkMissing));
    w.name_output(Some(&codec.output));
}

/// The receive audio of the next LISTEN_MS.
fn received(w: &mut World) -> Vec<f32> {
    let mark = w.mark();
    w.run_ms(LISTEN_MS);
    samples_of(&w.blocks(mark, A))
}

/// Sets the dial where the frequency of the tone is free in what `listen` gives, the present dial
/// first and then the others in the order of DIALS.
#[track_caller]
fn on_a_free_frequency(w: &mut World, listen: impl Fn(&mut World) -> Vec<f32>) {
    let dial = |w: &World| w.slice(A).actual_dial_frequency_hz;
    let mut dials = DIALS.to_vec();
    dials.sort_by_key(|(_, hz)| dial(w) != Some(*hz));
    let mut used = Vec::new();
    for (band, hz) in dials {
        if dial(w) != Some(hz) {
            w.choose_frequency(A, band, hz);
            w.until("the dial", 5000, |w| dial(w) == Some(hz));
        }
        // The receiver's gain settles on the new frequency.
        w.run_ms(1000);
        let heard = heard_at(&listen(w), TONE_HZ);
        let _ = writeln!(stderr(), "{hz} Hz: {heard}");
        match heard.not_free {
            None => return,
            Some(why) => used.push(format!("{hz} Hz: {why}")),
        }
    }
    panic!("inconclusive: no free frequency: {used:?}");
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

/// One keying with this sound of TONE_MS, from its request to its confirmed release; `power` gives
/// the output power read in it. At one above PO_LIMIT the key is released at once. Gives the output
/// power, or why the keying fails: the end of the sound is told once and on time.
#[track_caller]
fn keying(w: &mut World, sound: &[f32], power: impl Fn(&World) -> Vec<f64>) -> Result<f64, String> {
    let mark = w.mark();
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
    let too_much = |w: &World| power(w).iter().any(|po| *po > PO_LIMIT);
    while w.happened(mark, &ended) == 0 && w.clock.passed_ms() < given_up {
        w.step();
        if too_much(w) {
            w.halt_audio(A);
            w.release(A, true);
            w.until_released();
            break;
        }
    }
    if !too_much(w) {
        w.release(A, false);
        w.until_released();
        w.run_ms(1000);
    }
    let power = power(w);
    let started = w.when(mark, &Event::AudioStarted(A));
    let told = w.when(mark, &ended);
    let dial = w.slice(A).actual_dial_frequency_hz;
    let seen = format!("{dial:?} Hz, output power {power:?}, audio {started:?} to {told:?} ms");
    let _ = writeln!(stderr(), "{seen}");
    if power.iter().any(|po| *po > PO_LIMIT) {
        return Err(format!("SAFETY: output power above {PO_LIMIT}: {seen}"));
    }
    let faults = (w.refusals(mark, A), w.halt_causes(mark), w.not_ready());
    if faults != (vec![], vec![], vec![]) {
        return Err(format!("{faults:?}: {seen}"));
    }
    let length = TONE_MS as i64;
    let on_time = length - SOONER_MS..=length + LATER_MS;
    match (&started[..], &told[..], &power[..]) {
        ([started], [told], [po]) if on_time.contains(&(told - started)) => Ok(*po),
        _ => Err(format!("not each once, or not on time: {seen}")),
    }
}

/// One keying at the radio, on a free frequency: the output power read in it.
#[track_caller]
fn keyed_with(codec: &Codec, output: Course, sound: &[f32]) -> f64 {
    let (mut w, log) = linked(codec, output);
    on_a_free_frequency(&mut w, received);
    let mark = log.mark();
    let po = keying(&mut w, sound, |_| output_power(&log, mark));
    let dial = w.slice(A).actual_dial_frequency_hz;
    ends(w);
    assert!(!civ::transmitting(), "the key is released");
    assert_eq!(Some(civ::dial_hz()), dial);
    po.unwrap_or_else(|why| panic!("{output:?}: {why}"))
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
    civ::set_dial_hz(FIRST_DIAL_HZ as u64);
    assert_eq!(civ::dial_hz(), FIRST_DIAL_HZ);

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

/// The shack of the test with TestFakes, its radio on the first dial, its input and its output
/// opened, and no receive audio.
fn without_a_radio() -> World {
    let codec = Codec {
        input: "the codec's input".into(),
        output: "the codec's output".into(),
    };
    let mut w = World::new(setup(&codec));
    w.input.opens(&codec.input, Opens::Waits);
    w.output.opens(&codec.output, Opens::Waits);
    w.radio.set(|r| {
        r.dial_hz = FIRST_DIAL_HZ;
        let bands = common::real::BANDS_HZ;
        r.capabilities.tx_range_lists[0] = bands
            .map(|(low, high)| range(low as i64, high as i64))
            .to_vec();
    });
    w.in_service();
    until_it_opens(&mut w);
    assert_eq!(w.output.held(), [codec.output.as_str()], "it opens");
    w.input.gives(AudioInputEvent::Opened(FLOAT_STEREO));
    w.output
        .last(|s| s.state = AudioOutputState::Open(FLOAT_STEREO));
    w.until_ready();
    w.run_ms(1000);
    w
}

/// The shack leaves the dial where the test has set it at the radio, and takes the level.
#[test]
fn the_shack_transmits_at_the_dial_and_the_level_of_the_test() {
    let w = without_a_radio();
    assert_eq!(w.slice(A).actual_dial_frequency_hz, Some(FIRST_DIAL_HZ));
    assert_eq!(w.twin().common_audio_drive, AUDIO_DRIVE_DB);
    assert_eq!(w.count(0, X::SetFrequency), 0);
}

/// The dials set at the radio since the start.
fn dials_set(w: &World) -> Vec<f64> {
    let set = w.exchanges(0).into_iter();
    set.filter_map(|x| match x {
        HamlibExchange::SetFrequency(hz) => Some(hz),
        _ => None,
    })
    .collect()
}

/// Where no dial is free, the test has tried each one once in their order, keys nothing and is
/// inconclusive with the reason for each.
#[test]
fn with_no_free_frequency_nothing_is_keyed_and_the_test_is_inconclusive() {
    let mut w = without_a_radio();
    let search = std::panic::AssertUnwindSafe(|| on_a_free_frequency(&mut w, received));
    let why = std::panic::catch_unwind(search).expect_err("no receive audio");
    let why = why.downcast::<String>().expect("a message");
    assert!(why.starts_with("inconclusive: no free frequency"), "{why}");
    for (_, hz) in DIALS {
        assert!(why.contains(&format!("{hz} Hz: no receive audio")), "{why}");
    }
    assert_eq!(
        dials_set(&w),
        DIALS[1..].iter().map(|d| d.1).collect::<Vec<_>>()
    );
    assert_eq!(w.count(0, X::Key), 0);
}

/// Where 20 m is in use, the test goes on to 15 m and keys there with its own level.
#[test]
fn with_no_free_frequency_on_20_m_the_test_keys_at_the_first_free_one_on_15_m() {
    let mut w = without_a_radio();
    let (free, used) = (heard::noise(), heard::noise_and_weak_carrier(TONE_HZ));
    let listened = RefCell::new(Vec::new());
    on_a_free_frequency(&mut w, |w| {
        let hz = w.radio.state.borrow().dial_hz;
        listened.borrow_mut().push(hz);
        if hz < 15_000_000.0 { &used } else { &free }.clone()
    });
    let tried: Vec<f64> = DIALS[..6].iter().map(|d| d.1).collect();
    assert_eq!(listened.into_inner(), tried);
    assert_eq!(dials_set(&w), tried[1..]);
    assert_eq!(w.slice(A).actual_dial_frequency_hz, Some(21_163_000.0));

    let (po, _) = keyed_without_a_radio(&mut w, PO_LIMIT);
    assert_eq!(po, Ok(PO_LIMIT));
    assert_eq!(dials_set(&w), tried[1..], "it keys there");
    let mut played = tone_of(TONE_HZ, TONE_MS);
    played.retain(|s| *s != 0.0);
    same(&w.output.sound(0, 0), &played, scale(AUDIO_DRIVE_DB));
}

/// One keying of the test at a TestFake that reads `po`, and how long the radio was keyed after the
/// audio had started, in ms.
fn keyed_without_a_radio(w: &mut World, po: f64) -> (Result<f64, String>, i64) {
    w.radio.set(|r| r.po = Some(po));
    let mark = w.mark();
    let result = keying(w, &tone_of(TONE_HZ, TONE_MS), |w| {
        let read = w.exchanges(mark).into_iter();
        read.filter(|x| *x == HamlibExchange::ReadMeter(Meter::Po))
            .map(|_| po)
            .collect()
    });
    assert_eq!(w.twin().transmitting, Some(false), "the key is released");
    let started = w.when(mark, &Event::AudioStarted(A))[0];
    let released = w.times_of(mark, X::Release)[0];
    (result, released - started)
}

/// The keying of the test gives the output power read, once, and the end of the sound on time.
#[test]
fn a_keying_within_the_limit_plays_its_sound_and_gives_the_output_power() {
    let (po, keyed_ms) = keyed_without_a_radio(&mut without_a_radio(), PO_LIMIT);
    assert_eq!(po, Ok(PO_LIMIT));
    assert!(keyed_ms >= TONE_MS as i64, "{keyed_ms} ms");
}

/// An output power above the limit ends the keying at once and fails it.
#[test]
fn an_output_power_above_the_limit_releases_the_key_at_once() {
    let (po, keyed_ms) = keyed_without_a_radio(&mut without_a_radio(), PO_LIMIT + 0.004);
    assert!(po.is_err_and(|why| why.starts_with("SAFETY")));
    assert!(keyed_ms < TONE_MS as i64, "{keyed_ms} ms");
}

/// The dials are where a test may key, each 10 kHz or more from the working frequencies of FT8 and
/// FT4 that the settings give at the first start (crates/settings/src/defaults.rs), from WSPR and
/// from the beacons, and the tone at one of them is not at another.
#[test]
fn the_dials_of_the_test_are_away_from_the_working_frequencies() {
    let working = [
        7_047_500.0,
        7_056_000.0,
        7_074_000.0,
        14_074_000.0,
        14_080_000.0,
        14_090_000.0,
        21_074_000.0,
        21_091_000.0,
        21_140_000.0,
        28_074_000.0,
        28_091_000.0,
        28_180_000.0,
    ]
    .map(|hz| (hz, hz));
    let wspr = [7_038_600.0, 14_095_600.0, 21_094_600.0, 28_124_600.0].map(|hz| (hz, hz));
    let beacons = [
        (14_100_000.0, 14_100_000.0),
        (21_150_000.0, 21_150_000.0),
        (28_190_000.0, 28_300_000.0),
    ];
    let in_use = [&working[..], &wspr, &beacons].concat();
    for (n, (band, hz)) in DIALS.iter().enumerate() {
        assert!(common::real::keying_allowed_at(*hz), "{hz}");
        let of_band = ["40m", "20m", "15m", "10m"].iter().position(|b| b == band);
        let (low, high) = common::real::BANDS_HZ[of_band.expect("a band of BANDS_HZ")];
        assert!((low..=high).contains(hz), "{hz} on {band}");
        for (low, high) in &in_use {
            let beside = *hz <= low - 10_000.0 || *hz >= high + 10_000.0;
            assert!(beside, "{hz} beside {low} to {high}");
        }
        let apart = |other: &(&str, f64)| (hz - other.1).abs() >= 3000.0;
        assert!(DIALS[..n].iter().all(apart), "{hz} beside another");
    }
}
