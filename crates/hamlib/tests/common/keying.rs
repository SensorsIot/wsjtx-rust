//! The keying of the test of the product's Windows sound at the real IC-7300 (windows_output.rs): a
//! free frequency is found on the radio's receive audio, a sound of a few seconds is played with
//! the radio keyed and recorded on its way to the radio, and the product reads the radio's meters
//! meanwhile. An output power above 5 % ends the keying at once.

use std::io::{stderr, Write};
use std::time::{Duration, Instant};

use wsjt_rust_radiocontroller::{
    AudioBreakKind, AudioCondition, HamlibAnswer, HamlibExchange, Meter, RadioControllerSeams,
    RadioNotReady, WindowsAudio,
};
use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_transmit::TransmitterUse::ForMessage;
use wsjt_rust_transmit::Waveform;

use super::heard::{heard_at, samples_of, LISTEN_MS};
use super::recorded::Recorder;
use super::shack::radio::X;
use super::shack::{working_frequency, Event, Setup, World, A};
use super::{civ, ends, on_the_radio, until_linked, Exchanged, Log};

pub const TONE_HZ: f64 = 1561.8;
/// How long the silence lasts.
pub const SILENCE_MS: usize = 5000;
/// How long each message sounds: the last ALC is read after 5 s at the earliest, and the product reads
/// it about once a second.
pub const MESSAGE_MS: usize = 6000;
/// The end of the sound is told once it has left the radio, so long after the last sample.
const LEAVES_RADIO_MS: i64 = 200;
/// How much sooner and later than that it may be told.
const SOONER_MS: i64 = 50;
const LATER_MS: i64 = 1000;

/// As Hamlib's level: 5 % of the full output power, raw 21 of the radio's meter.
pub const PO_LIMIT: f64 = 0.05;
/// A tone that reaches the radio reads more than this above silence in the output power or in the ALC:
/// two steps of the radio's meter, of 0.05/21 and of 1/120, the ALC in whole percent.
pub const PO_OF_A_TONE: f64 = 0.005;
pub const ALC_OF_A_TONE: f64 = 0.02;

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

pub fn setup(codec: &Codec, drive_db: i64) -> Setup {
    Setup::cat().direct().with(|s| {
        s.input_audio_endpoint = Some(codec.input.clone());
        s.output_audio_endpoint = Some(codec.output.clone());
        s.kept_common_audio_drive = drive_db;
        assert!(s.kept_audio_drives.is_empty(), "no entry for the band");
        // The shack goes to the first of them by itself, so FT8's own is not among them.
        s.working_frequencies = DIALS
            .map(|(band, hz)| working_frequency(Ft8, band, hz))
            .to_vec();
    })
}

/// A new radio controller at the radio, its output opened so, at rest, with this audio drive and the
/// permitted output power for every band of DIALS.
#[track_caller]
fn linked(codec: &Codec, output: Course, drive_db: i64) -> (World, Log) {
    let windows = |seams: &mut RadioControllerSeams| {
        seams.audio_input = Box::new(WindowsAudio);
        seams.audio_output = Box::new(WindowsAudio);
    };
    let (mut w, log) = on_the_radio(setup(codec, drive_db), None, windows);
    w.in_service();
    until_it_opens(&mut w);
    if output == Course::ClosedWhileOpening {
        closed_and_named_again(&mut w, codec, output);
    }
    until_linked(&mut w);
    if output == Course::ClosedWhileOpen {
        closed_and_named_again(&mut w, codec, output);
        w.until_ready();
    }
    w.until("the receive audio", 10_000, |w| w.audio_ready(A));
    assert_eq!(w.twin().common_audio_drive, drive_db);
    let powers = w.twin().tx_powers;
    let permitted = civ::permitted_pct();
    for (band, _) in DIALS {
        let of_band = powers.iter().find(|p| p.band == band);
        let power_pct = of_band.map(|p| p.power_pct);
        assert_eq!(power_pct, Some(permitted), "the output power of {band}");
    }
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

/// The page names the missing output; while the link is still missing it may name the link instead.
#[track_caller]
fn closed_and_named_again(w: &mut World, codec: &Codec, output: Course) {
    w.name_output(None);
    w.run_ms(3000);
    let reasons = w.not_ready();
    let link_may_be_missing = output == Course::ClosedWhileOpening;
    assert!(
        reasons.contains(&RadioNotReady::AudioOutputMissing)
            || (link_may_be_missing && reasons.contains(&RadioNotReady::LinkMissing)),
        "the closed output named, {output:?}: {reasons:?}"
    );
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

/// What a meter read since `mark`, as Hamlib's levels, each with the end of its reading.
fn levels(log: &Log, mark: usize, meter: Meter) -> Vec<(Instant, f64)> {
    let mut read = log.of(mark, X::ReadMeter);
    read.retain(|e| e.exchange == HamlibExchange::ReadMeter(meter));
    let level = |e: &Exchanged| match (e.answer(), &e.end) {
        (Some(HamlibAnswer::Level(level)), Some((ended, _))) => Some((*ended, *level)),
        _ => None,
    };
    read.iter().filter_map(level).collect()
}

/// What came of one sound: what the radio's meters said during it, as Hamlib's levels, and what went
/// to the radio.
#[derive(Debug)]
pub struct Played {
    pub first_po: f64,
    /// Every ALC, in order, each with the ms from the start of the sound to the end of its reading.
    pub alc: Vec<(u128, f64)>,
    /// The audio drive in dB for the next message.
    pub next_drive_db: i64,
    /// The recording judged as one tone of TONE_HZ as long as the sound: its level in dB, or what is
    /// wrong.
    pub tone: Result<f64, String>,
}

/// One keying with this sound at 48 kHz, from its request to its confirmed release. At an output
/// power above PO_LIMIT the key is released at once. Gives what came of the sound, or why the keying
/// fails: the end of the sound is told once and on time, and nothing breaks it in the program.
#[track_caller]
fn keying(w: &mut World, log: &Log, output: &str, sound: &[f32]) -> Result<Played, String> {
    let recorder = Recorder::starts(output);
    let length = (sound.len() / 48) as i64;
    let mark = w.mark();
    let log_mark = log.mark();
    let power = || -> Vec<f64> {
        let read = levels(log, log_mark, Meter::Po).into_iter();
        read.map(|(_, po)| po).collect()
    };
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
    let given_up = w.clock.passed_ms() + length + LEAVES_RADIO_MS + LATER_MS + 500;
    let too_much = || power().iter().any(|po| *po > PO_LIMIT);
    let mut began = None;
    while w.happened(mark, &ended) == 0 && w.clock.passed_ms() < given_up {
        w.step();
        if began.is_none() && w.happened(mark, &Event::AudioStarted(A)) > 0 {
            began = Some(Instant::now());
        }
        if too_much() {
            w.halt_audio(A);
            w.release(A, true);
            w.until_released();
            break;
        }
    }
    if !too_much() {
        w.release(A, false);
        w.until_released();
        w.run_ms(1000);
    }
    let recording = recorder.ends();
    let tone = recording.one_tone(TONE_HZ, length as usize);
    let power = power();
    let next_drive_db = w.twin().common_audio_drive;
    let breaks = w.since(mark, |at, e| match e {
        Event::AudioBreaks(audio_break) => Some((at, audio_break.kind)),
        _ => None,
    });
    // After the sound the ALC reads 0, whatever the audio drive.
    let sound_ends = began.map(|at| at + Duration::from_millis(length as u64));
    let mut alc = levels(log, log_mark, Meter::Alc);
    alc.retain(|(read, _)| sound_ends.is_some_and(|end| *read < end));
    let since =
        |read: Instant| began.map_or(0, |at| read.saturating_duration_since(at).as_millis());
    let alc: Vec<(u128, f64)> = alc
        .into_iter()
        .map(|(read, alc)| (since(read), alc))
        .collect();
    let started = w.when(mark, &Event::AudioStarted(A));
    let told = w.when(mark, &ended);
    let dial = w.slice(A).actual_dial_frequency_hz;
    let seen = format!(
        "{dial:?} Hz, output power {power:?}, ALC {alc:?}, audio {started:?} to {told:?} ms, breaks \
         {breaks:?}, recorded in {} pieces, as one tone in dB {tone:?}, \
         audio drive for the next message {next_drive_db} dB",
        recording.0.len()
    );
    let _ = writeln!(stderr(), "{seen}");
    if power.iter().any(|po| *po > PO_LIMIT) {
        return Err(format!("SAFETY: output power above {PO_LIMIT}: {seen}"));
    }
    let faults = (w.refusals(mark, A), w.halt_causes(mark), w.not_ready());
    if faults != (vec![], vec![], vec![]) {
        return Err(format!("{faults:?}: {seen}"));
    }
    // Those Windows reports arise after the program, and are no fault of it.
    let in_program = |(_, kind): &(i64, AudioBreakKind)| *kind == AudioBreakKind::InProgram;
    if breaks.iter().any(in_program) {
        return Err(format!("the sound broke in the program: {seen}"));
    }
    let due = length + LEAVES_RADIO_MS;
    let on_time = due - SOONER_MS..=due + LATER_MS;
    match (&started[..], &told[..], power.first()) {
        ([started], [told], Some(first_po)) if on_time.contains(&(told - started)) => Ok(Played {
            first_po: *first_po,
            alc,
            next_drive_db,
            tone,
        }),
        _ => Err(format!(
            "not started and ended once each, not on time, or no output power read: {seen}"
        )),
    }
}

/// One keying at the radio, on a free frequency and at this audio drive, and what came of it.
#[track_caller]
pub fn keyed_with(codec: &Codec, output: Course, drive_db: i64, sound: &[f32]) -> Played {
    let (mut w, log) = linked(codec, output, drive_db);
    on_a_free_frequency(&mut w, received);
    let actual = w.twin().actual_power_pct;
    assert_eq!(actual, Some(civ::permitted_pct()), "before the key");
    let played = keying(&mut w, &log, &codec.output, sound);
    let dial = w.slice(A).actual_dial_frequency_hz;
    ends(w);
    assert!(!civ::transmitting(), "the key is released");
    assert_eq!(Some(civ::dial_hz()), dial);
    played.unwrap_or_else(|why| panic!("{output:?}: {why}"))
}
