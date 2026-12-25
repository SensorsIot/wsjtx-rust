//! TC-008-004: a waveform and a tone played to the output AudioEndpoint ('CL-009-06').

mod common;

use common::radio::{Does, X};
use common::sound::{FakeOutput, Opens, FLOAT_STEREO};
use common::{waveform_of, Clock, Event, Events, Setup, World, A, OUT, TRANSMISSION_MS};
use wsjt_rust_radiocontroller::{
    audio_drive, keying_limits, output_limits, AudioOutputSeam, AudioOutputState, HamlibAnswer,
    HamlibExchange, NativeFormat,
};
use wsjt_rust_transmit::TransmitterRefusal::RadioNotReady as NotReady;
use wsjt_rust_transmit::TransmitterUse::{ForMessage, ForTune};
use wsjt_rust_transmit::Waveform;

const KEPT_DB: i64 = -10;
const MONO: NativeFormat = NativeFormat {
    channels: 1,
    ..FLOAT_STEREO
};

fn scale(drive_db: i64) -> f32 {
    (audio_drive::PLAYBACK_SCALE * 10_f64.powf(drive_db as f64 / 20.0)) as f32
}

/// A station approved for a message, its radio keyed.
#[track_caller]
fn keyed() -> World {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    w
}

/// What an opening played on a channel but its silence. No sample of common::waveform_of is 0.
fn sound(w: &World, opening: usize, channel: usize) -> Vec<f32> {
    let mut heard = w.output.at(opening, |s| s.heard(channel));
    heard.retain(|s| *s != 0.0);
    heard
}

#[track_caller]
fn same(heard: &[f32], samples: &[f32], scale: f32) {
    assert_eq!(heard.len(), samples.len());
    for (n, (heard, sample)) in heard.iter().zip(samples).enumerate() {
        let off = (heard - sample * scale).abs();
        assert!(off < 1e-6, "sample {n}: {heard}, not {}", sample * scale);
    }
}

#[track_caller]
fn until_ended(w: &mut World, mark: usize) {
    w.until("the end of the audio", 10_000, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
}

/// Where a steady tone of 1500 Hz breaks off or changes: the places at which a sample does not
/// follow from the two before it.
fn breaks(tone: &[f32]) -> Vec<usize> {
    let turn = 2.0 * (std::f64::consts::TAU * 1500.0 / 48_000.0).cos();
    let follows = |s: &[f32]| {
        let next = turn * f64::from(s[1]) - f64::from(s[0]);
        (f64::from(s[2]) - next).abs() < 1e-5
    };
    let places = tone.windows(3).enumerate();
    places
        .filter_map(|(n, s)| (!follows(s)).then_some(n))
        .collect()
}

/// What the last opening played from that frame on.
fn heard_from(w: &World, frame: usize) -> Vec<f32> {
    w.output.last(|s| s.heard(0)).split_off(frame)
}

fn frames_played(w: &World) -> usize {
    w.output.last(|s| s.played as usize)
}

// Proves: TC-008-004-P
#[test]
fn a_waveform_plays_from_its_skipped_samples_to_its_last_on_both_channels() {
    let mut w = keyed();
    let mark = w.mark();
    let skip = 12_345;
    let samples = w.waveform(A, TRANSMISSION_MS, skip);
    until_ended(&mut w, mark);
    w.run_ms(500);
    for channel in [0, 1] {
        same(&sound(&w, 0, channel), &samples[skip..], scale(KEPT_DB));
    }
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 1);
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 1);
    let started = w.when(mark, &Event::AudioStarted(A))[0];
    let ended = w.when(mark, &Event::AudioEnded(A))[0];
    let length_ms = (samples.len() - skip) as i64 / 48;
    assert!(ended - started >= length_ms - 10, "{}", ended - started);
}

// Factor: audioKind=tone
// Proves: TC-008-004-P
#[test]
fn a_tone_plays_without_a_break_until_it_is_halted() {
    let mut w = World::linked(Setup::cat().direct());
    let mark = w.mark();
    w.tone_for(A, ForTune);
    w.run_ms(100);
    let from = frames_played(&w);
    w.run_ms(5000);
    let tone = heard_from(&w, from);
    assert!(breaks(&tone).is_empty());
    let peak = tone.iter().fold(0.0_f32, |a, b| a.max(*b));
    assert!((peak - scale(KEPT_DB)).abs() < 1e-4, "{peak}");
    w.halt_audio(A);
    w.run_ms(50);
    let from = frames_played(&w);
    w.run_ms(1000);
    assert!(heard_from(&w, from).iter().all(|s| *s == 0.0));
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 1);
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
}

// Factor: channels=one
// Proves: TC-008-004-P
#[test]
fn an_output_with_one_channel_plays_each_sample_once() {
    let mut w = World::new(Setup::cat().direct());
    w.output.opens(OUT, Opens::With(MONO));
    w.link();
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let samples = w.waveform(A, 1000, 0);
    until_ended(&mut w, mark);
    same(&sound(&w, 0, 0), &samples, scale(KEPT_DB));
}

// Factor: during=levelChange
// Proves: TC-008-004-P
#[test]
fn a_waveform_keeps_the_level_of_its_start() {
    let mut w = World::linked(Setup::cat().direct());
    w.becomes_manual();
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let from = frames_played(&w);
    let samples = w.waveform(A, 1000, 0);
    w.run_ms(300);
    w.set_level("20m", -25);
    until_ended(&mut w, mark);
    let mut heard = heard_from(&w, from);
    heard.retain(|s| *s != 0.0);
    same(&heard, &samples, scale(KEPT_DB));
}

// Factor: audioKind=tone during=levelChange
// Proves: TC-008-004-P
#[test]
fn a_tone_takes_a_new_level_and_keeps_its_phase() {
    let mut w = World::linked(Setup::cat().direct());
    w.becomes_manual();
    w.tone_for(A, ForTune);
    w.run_ms(200);
    let from = frames_played(&w);
    w.set_level("20m", -20);
    w.run_ms(500);
    let tone = heard_from(&w, from);
    let at = breaks(&tone);
    assert!(!at.is_empty() && at.len() <= 2, "one change: {at:?}");
    assert_eq!(at[at.len() - 1] - at[0] + 1, at.len());
    let louder = scale(KEPT_DB) / scale(-20);
    let mut kept: Vec<f32> = tone.clone();
    kept[at[0] + 2..].iter_mut().for_each(|s| *s *= louder);
    let off = breaks(&kept);
    let only_there = off.iter().all(|n| n.abs_diff(at[0]) <= 2);
    assert!(only_there && off.len() <= 2, "the phase goes on: {off:?}");
}

// Factor: during=halted
// Proves: TC-008-004-P
#[test]
fn a_halt_ends_a_waveform_at_once_and_gives_no_end() {
    let mut w = keyed();
    let mark = w.mark();
    w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(1000);
    let drops = w.output.last(|s| s.drops);
    w.halt_audio(A);
    assert_eq!(w.output.last(|s| s.drops), drops + 1);
    let from = frames_played(&w);
    w.run_ms(5000);
    assert!(heard_from(&w, from).iter().all(|s| *s == 0.0));
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
}

/// The audio has ended with its AudioEndpoint: the approval is taken back, and nothing of it
/// plays later.
#[track_caller]
fn ended_for_good(w: &mut World, mark: usize) {
    w.run_ms(50);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    let before = sound(w, 0, 0).len();
    w.run_ms(10_000);
    assert_eq!(sound(w, 0, 0).len(), before);
    assert!(w.output.openings().len() >= 2);
    assert!(sound(w, 1, 0).is_empty());
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: during=audioMissing
// Proves: TC-008-004-P
#[test]
fn an_output_that_goes_missing_ends_the_audio_for_good() {
    let mut w = keyed();
    let mark = w.mark();
    w.waveform(A, 20_000, 0);
    w.run_ms(1000);
    w.output.last(|s| s.state = AudioOutputState::Missing);
    ended_for_good(&mut w, mark);
}

// Factor: during=audioEndpointChanged
// Proves: TC-008-004-P
#[test]
fn another_output_ends_the_audio_for_good() {
    let mut w = keyed();
    let mark = w.mark();
    w.waveform(A, 20_000, 0);
    w.run_ms(1000);
    w.name_output(Some("another output"));
    assert_eq!(w.output.held(), ["another output"]);
    ended_for_good(&mut w, mark);
}

// Factor: during=lateFrames
// Proves: TC-008-004-P
#[test]
fn audio_given_late_goes_on_from_where_it_was() {
    let mut w = keyed();
    let mark = w.mark();
    let samples = w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(1000);
    let starved = w.output.last(|s| s.starved);
    w.held_up_ms(output_limits::STALL_MS - 100);
    assert!(w.output.last(|s| s.starved) > starved, "a silence");
    until_ended(&mut w, mark);
    same(&sound(&w, 0, 0), &samples, scale(KEPT_DB));
    assert_eq!(w.refusals(mark, A), []);
}

// Proves: TC-008-004-N
#[test]
fn audio_of_a_station_without_the_approval_is_not_played() {
    let mut w = World::linked(Setup::cat().direct());
    let mark = w.mark();
    w.waveform(A, 1000, 0);
    w.run_ms(1500);
    w.tone(A, 1500.0);
    w.run_ms(500);
    assert!(sound(&w, 0, 0).is_empty());
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0);
}

// Proves: TC-008-004-E
#[test]
fn a_sample_beyond_full_scale_is_limited_to_it() {
    let loud = Setup::cat().with(|s| s.kept_common_audio_drive = audio_drive::LEVEL_MAX_DB);
    let mut w = World::linked(loud.direct());
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let full = (1.0 / audio_drive::PLAYBACK_SCALE) as f32;
    let samples = [full - 0.5, full, full + 0.5, -full, -full - 0.5].repeat(2000);
    let waveform = Waveform {
        samples,
        skip_samples: 0,
    };
    w.rc.waveform(A, waveform);
    w.pump();
    until_ended(&mut w, mark);
    let heard = sound(&w, 0, 0);
    assert_eq!(heard[..5], [0.75, 1.0, 1.0, -1.0, -1.0]);
}

// Proves: TC-008-004-E
#[test]
fn silence_is_written_no_further_ahead_than_its_time() {
    let mut w = World::linked(Setup::cat().direct());
    let most = output_limits::SILENCE_PREFILL_MS as u64 * 48;
    let frames = w.output.last(|s| s.frames());
    for _ in 0..100 {
        w.step();
        let ahead = w.output.last(|s| s.frames() - s.played);
        assert!(ahead <= most, "{ahead} frames");
    }
    assert!(w.output.last(|s| s.frames()) > frames, "silence is written");
    assert!(sound(&w, 0, 0).is_empty());
}

/// How long the radio takes to show that it transmits after it took the key: four readings.
const KEY_SHOWS_MS: i64 = 4 * keying_limits::SWITCH_SETTLE_MS;

/// Every frame written to the last opening, played or not, is silence on both channels.
fn only_silence_written(output: &FakeOutput) -> bool {
    output.last(|s| {
        let played = s.played;
        s.played = s.frames();
        let silent = [0, 1].iter().all(|c| s.heard(*c).iter().all(|x| *x == 0.0));
        s.played = played;
        silent
    })
}

/// When the radio reported that it transmits.
fn confirmed_at(w: &World, mark: usize) -> Vec<i64> {
    let transmits = Ok(HamlibAnswer::Switch(true));
    w.since(mark, |at, e| match e {
        Event::ExchangeEnd(HamlibExchange::ReadTransmitting, answer) if *answer == transmits => {
            Some(at)
        }
        _ => None,
    })
}

/// A direct World approved for a message whose radio has taken the key and does not yet show
/// that it transmits.
#[track_caller]
fn approved_not_yet_keyed(key: Does) -> World {
    let mut w = World::linked(Setup::cat().direct());
    w.radio.once(X::Key, key);
    let mark = w.mark();
    w.request(A, ForMessage);
    w.until("the approval", 10_000, |w| {
        assert_eq!(w.refusals(mark, A), []);
        !w.approvals(mark, A).is_empty()
    });
    assert_ne!(
        w.twin().transmitting,
        Some(true),
        "the key is not confirmed yet"
    );
    w
}

/// Steps until the radio reports that it transmits; until then nothing but silence is written
/// and no AudioStarted comes.
#[track_caller]
fn silent_until_confirmed(w: &mut World, mark: usize) -> i64 {
    let from = w.clock.passed_ms();
    while confirmed_at(w, mark).is_empty() {
        assert!(
            only_silence_written(&w.output),
            "audio before the key is confirmed"
        );
        assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0);
        w.step();
        let waited = w.clock.passed_ms() - from;
        assert!(
            waited < 10 * keying_limits::SWITCH_MAX_MS,
            "the key is confirmed"
        );
    }
    confirmed_at(w, mark)[0]
}

// Factor: keyAtAudio=keyedAfter
// Proves: TC-008-004-P
#[test]
fn a_waveform_given_before_the_key_is_confirmed_plays_from_the_sample_of_the_confirmation() {
    let mut w = approved_not_yet_keyed(Does::ShowsAfter(KEY_SHOWS_MS));
    let mark = w.mark();
    let skip = 2_400;
    let given = w.clock.passed_ms();
    let samples = w.waveform(A, TRANSMISSION_MS, skip);
    let confirmed = silent_until_confirmed(&mut w, mark);
    assert!(
        confirmed > given,
        "the key is confirmed after the waveform is given"
    );
    until_ended(&mut w, mark);
    let from = skip + ((confirmed - given) * 48) as usize;
    same(&sound(&w, 0, 0), &samples[from..], scale(KEPT_DB));
    assert_eq!(w.when(mark, &Event::AudioStarted(A)), [confirmed]);
}

// Factor: audioKind=tone, keyAtAudio=keyedAfter
// Proves: TC-008-004-P
#[test]
fn a_tone_given_before_the_key_is_confirmed_plays_from_the_confirmation() {
    let mut w = approved_not_yet_keyed(Does::ShowsAfter(KEY_SHOWS_MS));
    let mark = w.mark();
    w.tone(A, 1500.0);
    let confirmed = silent_until_confirmed(&mut w, mark);
    assert_eq!(w.when(mark, &Event::AudioStarted(A)), [confirmed]);
    w.run_ms(2000);
    let mut tone = w.output.last(|s| s.heard(0));
    let first = tone.iter().position(|s| *s != 0.0).expect("the tone plays");
    let tone = tone.split_off(first);
    assert!(breaks(&tone).is_empty(), "a steady tone from its start");
}

// Factor: keyAtAudio=keyFails
// Proves: TC-008-004-N
#[test]
fn a_key_that_fails_plays_nothing_and_gives_no_audio_started() {
    let mut w = approved_not_yet_keyed(Does::TakesOnly);
    let mark = w.mark();
    w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(keying_limits::SWITCH_MAX_MS + 5000);
    assert!(confirmed_at(&w, mark).is_empty(), "the key failed");
    assert!(only_silence_written(&w.output));
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0);
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 0);
}

// Factor: keyAtAudio=keyedAfter
// Proves: TC-008-004-E
#[test]
fn a_waveform_whose_samples_have_all_passed_by_the_confirmation_plays_nothing() {
    let mut w = approved_not_yet_keyed(Does::ShowsAfter(KEY_SHOWS_MS));
    let mark = w.mark();
    w.waveform(A, KEY_SHOWS_MS / 2, 0);
    silent_until_confirmed(&mut w, mark);
    w.run_ms(2000);
    assert!(only_silence_written(&w.output));
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0);
}

// Factor: keyAtAudio=keyedAfter, during=halted
// Proves: TC-008-004-N
#[test]
fn a_halt_before_the_key_is_confirmed_leaves_nothing_to_play() {
    let mut w = approved_not_yet_keyed(Does::ShowsAfter(KEY_SHOWS_MS));
    let mark = w.mark();
    w.waveform(A, TRANSMISSION_MS, 0);
    w.halt_audio(A);
    silent_until_confirmed(&mut w, mark);
    w.run_ms(TRANSMISSION_MS + 1000);
    assert!(only_silence_written(&w.output));
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0);
}

#[test]
fn every_sample_of_the_test_waveform_sounds() {
    assert!(waveform_of(100).iter().all(|s| *s > 0.0));
}

#[test]
fn only_silence_written_sees_a_sample_not_yet_played() {
    let mut output = FakeOutput::new(Events::new(Clock::new()));
    let mut stream = output.open(OUT, output_limits::SAMPLE_RATE_HZ);
    stream.write(&[0; 8 * 10]);
    output.plays(1);
    assert!(only_silence_written(&output));
    let mut frame = 0.5_f32.to_le_bytes().to_vec();
    frame.extend(0.0_f32.to_le_bytes());
    stream.write(&frame);
    assert!(!only_silence_written(&output), "a sample not yet played");
}
