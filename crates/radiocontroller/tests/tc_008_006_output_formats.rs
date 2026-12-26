//! TC-008-006 at AudioOutputSeam: the frames written to an output AudioEndpoint, its loss and its
//! closing ('CL-009-08').

mod common;

use common::sound::{same, scale, Opens, FLOAT_STEREO};
use common::{Event, Setup, World, A, OUT, TRANSMISSION_MS};
use wsjt_rust_radiocontroller::{
    audio_drive, output_limits, AudioOutputState, HaltCause, NativeFormat, RadioNotReady,
    SampleEncoding,
};
use wsjt_rust_transmit::TransmitterRefusal::RadioNotReady as NotReady;
use wsjt_rust_transmit::TransmitterUse::ForMessage;
use wsjt_rust_transmit::Waveform;

const STALL_MS: i64 = output_limits::STALL_MS;

/// The bytes a waveform of these samples is written as, at the scale 0.5 of 0 dB.
#[track_caller]
fn written(encoding: SampleEncoding, samples: &[f32]) -> Vec<u8> {
    assert_eq!(audio_drive::PLAYBACK_SCALE, 0.5);
    let loud = Setup::cat().with(|s| s.kept_common_audio_drive = 0);
    let mut w = World::new(loud.direct());
    let format = NativeFormat {
        encoding,
        channels: 1,
        ..FLOAT_STEREO
    };
    w.output.opens(OUT, Opens::With(format));
    w.link();
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let waveform = Waveform {
        samples: samples.to_vec(),
        skip_samples: 0,
    };
    w.rc.waveform(A, waveform);
    w.pump();
    w.until("the end of the audio", 2000, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
    w.output.last(|s| s.data.clone())
}

/// Each sample is written as its whole number of this many bits, one after the other.
#[track_caller]
fn is_written_in(encoding: SampleEncoding, bits: u32) {
    let full = 2_f64.powi(bits as i32 - 1);
    let highest = full as i64 - 1;
    let unit = (2.0 / full) as f32;
    // Each sample, and the whole number its half is.
    let cases = [
        (1.0, full as i64 / 2),
        (-1.0, -(full as i64) / 2),
        (unit, 1),
        (-unit, -1),
        (unit * 0.5, 1),
        (-unit * 0.5, -1),
        (unit * 2.75, 3),
        (2.0, highest),
        (-2.0, -(full as i64)),
        (3.0, highest),
        (-3.0, -(full as i64)),
        (0.5, full as i64 / 4),
    ];
    let samples: Vec<f32> = cases.iter().map(|(sample, _)| *sample).collect();
    let bytes = bits as usize / 8;
    let encoded = cases.iter().map(|(_, n)| n.to_le_bytes()[..bytes].to_vec());
    let expected = encoded.collect::<Vec<_>>().concat();
    let data = written(encoding, &samples);
    let found = data.windows(expected.len()).any(|bytes| bytes == expected);
    assert!(found, "{encoding:?}: {expected:?}");
}

/// The level of common::cat_settings.
const KEPT_DB: i64 = -10;

// Proves: TC-008-006-P
#[test]
fn a_float_output_named_by_its_id_gets_every_frame_once_and_in_order() {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let samples = w.waveform(A, TRANSMISSION_MS, 0);
    w.until("the end of the audio", 2 * TRANSMISSION_MS, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
    for channel in [0, 1] {
        same(&w.output.sound(0, channel), &samples, scale(KEPT_DB));
    }
    assert_eq!(w.output.openings(), [OUT]);
}

/// The settings name no output: the AudioEndpoint is released, and what was written and not
/// played is dropped. Nothing is written after, not even where it opens or goes on only then.
#[track_caller]
fn closed(w: &mut World) {
    let played = w.output.last(|s| s.played);
    w.name_output(None);
    assert_eq!(w.output.held(), [""; 0], "released at once");
    let frames = |w: &World| w.output.at(0, |s| s.frames());
    assert_eq!(frames(w), played, "the frames not played are dropped");
    w.output
        .at(0, |s| s.state = AudioOutputState::Open(FLOAT_STEREO));
    w.run_ms(20_000);
    assert_eq!(frames(w), played, "nothing is written after");
    assert_eq!(w.output.openings(), [OUT], "none is opened");
}

/// The same output, named again, is opened again and plays a waveform whole.
#[track_caller]
fn plays_again(w: &mut World) {
    w.output.opens(OUT, Opens::With(FLOAT_STEREO));
    w.name_output(Some(OUT));
    w.until_ready();
    assert_eq!(w.output.openings(), [OUT, OUT]);
    assert_eq!(w.output.held(), [OUT]);
    w.keyed_for(A, ForMessage);
    assert!(w.output.sound(1, 0).is_empty(), "nothing of before");
    let mark = w.mark();
    let samples = w.waveform(A, 1000, 0);
    w.until("the end of the audio", 2000, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
    same(&w.output.sound(1, 0), &samples, scale(KEPT_DB));
}

// Factor: closeAt=whileOpening
// Proves: TC-008-006-P
#[test]
fn an_output_closed_while_it_opens_gets_nothing_and_plays_when_named_again() {
    let mut w = World::new(Setup::cat().direct());
    w.output.opens(OUT, Opens::Waits);
    w.in_service();
    w.run_ms(500);
    assert_eq!(w.output.held(), [OUT]);
    closed(&mut w);
    plays_again(&mut w);
}

// Factor: closeAt=whileOpen
// Proves: TC-008-006-P
#[test]
fn an_output_closed_while_a_waveform_plays_gets_no_more_and_plays_when_named_again() {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    let samples = w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(1000);
    let ahead = w.output.last(|s| s.frames() - s.played);
    assert!(ahead > 0, "frames written and not played");
    closed(&mut w);
    let heard = w.output.sound(0, 0);
    assert!(!heard.is_empty() && heard.len() < samples.len());
    same(&heard, &samples[..heard.len()], scale(KEPT_DB));
    w.release(A, false);
    w.until_released();
    plays_again(&mut w);
}

// Factor: encoding=pcm16
// Proves: TC-008-006-P
#[test]
fn a_16_bit_output_gets_whole_numbers_of_2_bytes() {
    is_written_in(SampleEncoding::Pcm16, 16);
}

// Factor: encoding=pcm24
// Proves: TC-008-006-P
#[test]
fn a_24_bit_output_gets_whole_numbers_of_3_bytes() {
    is_written_in(SampleEncoding::Pcm24, 24);
}

// Factor: encoding=pcm32
// Proves: TC-008-006-P
#[test]
fn a_32_bit_output_gets_whole_numbers_of_4_bytes() {
    is_written_in(SampleEncoding::Pcm32, 32);
}

// Proves: TC-008-006-N
#[test]
fn a_format_the_sound_device_does_not_take_is_refused() {
    let refused = [
        NativeFormat {
            rate_hz: 44_100,
            ..FLOAT_STEREO
        },
        NativeFormat {
            rate_hz: 96_000,
            ..FLOAT_STEREO
        },
        NativeFormat {
            channels: 0,
            ..FLOAT_STEREO
        },
        NativeFormat {
            channels: 3,
            ..FLOAT_STEREO
        },
        NativeFormat {
            encoding: SampleEncoding::Other,
            ..FLOAT_STEREO
        },
    ];
    for format in refused {
        let mut w = World::new(Setup::cat().direct());
        w.output.opens(OUT, Opens::With(format));
        let mark = w.mark();
        w.in_service();
        w.run_ms(5000);
        let not_ready = w.not_ready();
        assert!(not_ready.contains(&RadioNotReady::LinkError), "{format:?}");
        assert_eq!(w.halt_causes(mark), [HaltCause::RadioError], "{format:?}");
        assert_eq!(w.output.held(), [""; 0], "{format:?}");
        assert!(w.output.last(|s| s.data.is_empty()), "{format:?}");
    }
}

/// A waveform plays, and the AudioEndpoint plays none of it for this time.
#[track_caller]
fn stalled(ms: i64) -> (World, usize) {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(500);
    w.output.last(|s| s.stalls = true);
    w.run_ms(ms);
    w.output.at(0, |s| s.stalls = false);
    w.run_ms(50);
    (w, mark)
}

// Factor: given=late
// Proves: TC-008-006-E
#[test]
fn an_output_that_plays_nothing_is_lost_only_after_its_longest_stall() {
    let (w, mark) = stalled(STALL_MS - 50);
    assert_eq!(w.refusals(mark, A), []);
    assert_eq!(w.output.openings().len(), 1);

    let (mut w, mark) = stalled(STALL_MS + 50);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    assert!(w.output.at(0, |s| s.dropped), "released");
    assert_eq!(w.halt_causes(mark), []);
    w.until_ready();
    assert_eq!(w.output.openings().len(), 2);
}

// Factor: given=late
// Proves: TC-008-006-N
#[test]
fn frames_that_come_too_late_lose_the_output_too() {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    w.waveform(A, TRANSMISSION_MS, 0);
    w.run_ms(500);
    w.held_up_ms(STALL_MS + output_limits::SILENCE_PREFILL_MS + 500);
    w.run_ms(50);
    assert_eq!(w.refusals(mark, A), [NotReady]);
}

// Factor: framesOf=silence
// Proves: TC-008-006-P
#[test]
fn a_stall_while_nothing_plays_does_not_count() {
    let mut w = World::linked(Setup::cat().direct());
    w.output.last(|s| s.stalls = true);
    w.run_ms(10 * STALL_MS);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.output.openings(), [OUT]);
    w.output.last(|s| s.stalls = false);
    let mark = w.mark();
    w.transmission(A);
    assert_eq!(w.happened(mark, &Event::AudioEnded(A)), 1);
}

// Proves: TC-008-006-E
#[test]
fn an_output_not_open_within_its_longest_time_is_missing_and_released() {
    let mut w = World::new(Setup::cat().direct());
    w.output.opens(OUT, Opens::Waits);
    w.in_service();
    w.run_ms(output_limits::OPEN_MAX_MS - 50);
    assert_eq!(w.output.held(), [OUT]);
    w.run_ms(100);
    assert_eq!(w.output.held(), [""; 0]);
    w.output
        .last(|s| s.state = AudioOutputState::Open(FLOAT_STEREO));
    w.run_ms(500);
    assert!(w.output.at(0, |s| s.data.is_empty()), "nothing is written");
    assert!(w.not_ready().contains(&RadioNotReady::LinkMissing));
}
