//! The keying of the test of the product's Windows sound at the real IC-7300 (windows_output.rs): a
//! free frequency is found on the radio's receive audio, a sound of a few seconds is played with
//! the radio keyed, and the output power is read meanwhile. An output power above 5 % ends the
//! keying at once.

use std::io::{stderr, Write};

use wsjt_rust_radiocontroller::{
    AudioCondition, HamlibAnswer, HamlibExchange, Meter, RadioControllerSeams, RadioNotReady,
    WindowsAudio,
};
use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_transmit::TransmitterUse::ForMessage;
use wsjt_rust_transmit::Waveform;

use super::heard::{heard_at, samples_of, LISTEN_MS};
use super::shack::radio::X;
use super::shack::{working_frequency, Event, Setup, World, A};
use super::{civ, ends, on_the_radio, until_linked, Log};

pub const TONE_HZ: f64 = 1561.8;
pub const TONE_MS: usize = 3000;
pub const AUDIO_DRIVE_DB: i64 = -6;
/// How much sooner and later than its length the end of the sound may be told.
const SOONER_MS: i64 = 50;
const LATER_MS: i64 = 1000;

/// As Hamlib's level: 5 % of the full output power, raw 21 of the radio's meter.
pub const PO_LIMIT: f64 = 0.05;
/// How much more a tone reads than silence, at least.
pub const PO_OF_A_TONE: f64 = 0.012;

/// The dials in Hz the test keys at, each with its band, in the order it tries them: where a test
/// may key, away from the working frequencies of FT8 and FT4, WSPR and the beacons.
pub const DIALS: [(&str, f64); 14] = [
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
pub const FIRST_DIAL_HZ: f64 = DIALS[0].1;

/// What happens to the output before the keying.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Course {
    /// It opens and stays open.
    Opened,
    ClosedWhileOpening,
    ClosedWhileOpen,
}

/// The radio's two AudioEndpoints.
pub struct Codec {
    pub input: String,
    pub output: String,
}

pub fn setup(codec: &Codec) -> Setup {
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
pub fn until_it_opens(w: &mut World) {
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
pub fn received(w: &mut World) -> Vec<f32> {
    let mark = w.mark();
    w.run_ms(LISTEN_MS);
    samples_of(&w.blocks(mark, A))
}

/// Sets the dial where the frequency of the tone is free in what `listen` gives, the present dial
/// first and then the others in the order of DIALS.
#[track_caller]
pub fn on_a_free_frequency(w: &mut World, listen: impl Fn(&mut World) -> Vec<f32>) {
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
pub fn keying(
    w: &mut World,
    sound: &[f32],
    power: impl Fn(&World) -> Vec<f64>,
) -> Result<f64, String> {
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
pub fn keyed_with(codec: &Codec, output: Course, sound: &[f32]) -> f64 {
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
