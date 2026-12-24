//! TC-002-002 at AudioInputSeam: the packets of an input AudioEndpoint and its closing
//! ('CL-008-14').

mod common;

use common::sound::{tone_buffer, Opens, FLOAT_STEREO};
use common::{Setup, World, A, IN};
use wsjt_rust_radiocontroller::{
    audio_packet, AudioCondition, AudioInputEvent, AudioPacket, NativeBuffer, NativeFormat,
    SampleEncoding,
};
use wsjt_rust_shacktime::TimeOfDayMs;

const NOW: TimeOfDayMs = TimeOfDayMs(1_800_000_000_500);

fn format(encoding: SampleEncoding) -> NativeFormat {
    NativeFormat {
        encoding,
        ..FLOAT_STEREO
    }
}

/// A buffer of two-channel frames with these bytes.
fn buffer(data: Vec<u8>, frames: usize) -> NativeBuffer {
    NativeBuffer {
        data,
        frames,
        first_frame: 9600,
        age_ms: Some(12.5),
        silent: false,
        discontinuity: false,
    }
}

/// Two frames of two channels as floats.
const SAMPLES: [f32; 4] = [0.25, -1.0, 1.5, 0.0];

fn float_buffer() -> NativeBuffer {
    buffer(SAMPLES.iter().flat_map(|s| s.to_le_bytes()).collect(), 2)
}

#[track_caller]
fn packet(encoding: SampleEncoding, buffer: &NativeBuffer) -> AudioPacket {
    audio_packet(format(encoding), buffer, NOW).expect("a packet")
}

// Proves: TC-002-002-P
#[test]
fn a_packet_has_every_channel_of_its_frames_its_place_and_its_time() {
    let expected = AudioPacket {
        samples: SAMPLES.to_vec(),
        first_frame: 9600,
        arrival_time_ms: Some(1_800_000_000_487.5),
        silent: false,
        discontinuity: false,
    };
    assert_eq!(packet(SampleEncoding::Float32, &float_buffer()), expected);
}

/// The whole numbers of an encoding and the samples they are on full scale 1.
#[track_caller]
fn whole_numbers(encoding: SampleEncoding, bits: u32) {
    let full = 1_i64 << (bits - 1);
    let numbers = [full / 2, -full, -full / 4, full / 8, 0, full / 2];
    let bytes = bits as usize / 8;
    let data = numbers.map(|n| n.to_le_bytes()[..bytes].to_vec()).concat();
    let samples = packet(encoding, &buffer(data, 3)).samples;
    assert_eq!(samples, [0.5, -1.0, -0.25, 0.125, 0.0, 0.5]);
}

// Factor: encoding=pcm16
// Proves: TC-002-002-P
#[test]
fn samples_of_2_bytes_are_put_on_full_scale_1() {
    whole_numbers(SampleEncoding::Pcm16, 16);
}

// Factor: encoding=pcm24
// Proves: TC-002-002-P
#[test]
fn samples_of_3_bytes_are_put_on_full_scale_1() {
    whole_numbers(SampleEncoding::Pcm24, 24);
}

// Factor: encoding=pcm32
// Proves: TC-002-002-P
#[test]
fn samples_of_4_bytes_are_put_on_full_scale_1() {
    whole_numbers(SampleEncoding::Pcm32, 32);
}

// Factor: markedSilent=true
// Proves: TC-002-002-P
#[test]
fn a_silent_buffer_is_zeros_whatever_it_holds() {
    for data in [float_buffer().data, Vec::new()] {
        let silent = NativeBuffer {
            data,
            silent: true,
            ..float_buffer()
        };
        let packet = packet(SampleEncoding::Float32, &silent);
        assert_eq!(packet.samples, [0.0; 4]);
        assert!(packet.silent);
    }
}

// Factor: timestampError=true
// Proves: TC-002-002-P
#[test]
fn a_time_marked_as_wrong_is_absent() {
    let wrong = NativeBuffer {
        age_ms: None,
        ..float_buffer()
    };
    let packet = packet(SampleEncoding::Float32, &wrong);
    assert_eq!(packet.arrival_time_ms, None);
    assert_eq!(packet.samples, SAMPLES);
}

// Factor: discontinuity=true
// Proves: TC-002-002-P
#[test]
fn the_mark_of_a_break_is_kept() {
    let marked = NativeBuffer {
        discontinuity: true,
        ..float_buffer()
    };
    assert!(packet(SampleEncoding::Float32, &marked).discontinuity);
}

// Proves: TC-002-002-N
#[test]
fn a_buffer_without_frames_gives_no_packet() {
    let empty = NativeBuffer {
        discontinuity: true,
        ..buffer(Vec::new(), 0)
    };
    assert_eq!(audio_packet(FLOAT_STEREO, &empty, NOW), None);
}

/// The condition of the slice audio with an input of this format.
#[track_caller]
fn condition_with(format: NativeFormat) -> AudioCondition {
    let mut w = World::new(Setup::cat());
    w.input.opens(IN, Opens::With(format));
    w.in_service();
    w.run_ms(200);
    w.slice(A).audio_condition
}

// Proves: TC-002-002-E
#[test]
fn both_rates_and_one_or_two_channels_are_taken() {
    for rate_hz in [44_100, 48_000] {
        for channels in [1, 2] {
            let format = NativeFormat {
                rate_hz,
                channels,
                ..FLOAT_STEREO
            };
            let condition = condition_with(format);
            assert_eq!(condition, AudioCondition::AudioRunning, "{format:?}");
        }
    }
}

// Proves: TC-002-002-N
#[test]
fn every_other_format_is_refused() {
    let rates = [8000, 44_099, 48_001, 96_000].map(|rate_hz| NativeFormat {
        rate_hz,
        ..FLOAT_STEREO
    });
    let channels = [0, 3].map(|channels| NativeFormat {
        channels,
        ..FLOAT_STEREO
    });
    let other = [format(SampleEncoding::Other)];
    for format in [&rates[..], &channels[..], &other[..]].concat() {
        let condition = condition_with(format);
        assert_eq!(condition, AudioCondition::AudioRefused, "{format:?}");
    }
}

// Factor: buffers=paused
// Proves: TC-002-002-P
#[test]
fn an_input_that_gives_nothing_for_long_stays_open() {
    let mut w = World::linked(Setup::cat());
    w.run_ms(600_000);
    let condition = w.slice(A).audio_condition;
    assert_eq!(condition, AudioCondition::AudioRunning);
    assert_eq!(w.input.openings(), [IN]);
    let mark = w.mark();
    sound_comes(&mut w);
    assert!(!w.blocks(mark, A).is_empty(), "the next buffer is taken");
}

/// The last opening gives 100 ms of a tone.
fn sound_comes(w: &mut World) {
    for n in 0..10 {
        w.input
            .buffer(tone_buffer(FLOAT_STEREO, n * 480, 480, 1000.0, 0.5));
        w.step();
    }
}

/// No input is named any more: the AudioEndpoint is released, and what it still gives counts for
/// nothing. Named again, the same one is opened again by its id and heard from a new start.
#[track_caller]
fn closed_and_heard_again(w: &mut World, late: Vec<AudioInputEvent>) {
    let mark = w.mark();
    w.name_input(None);
    assert_eq!(w.input.held(), [""; 0], "released at once");
    for event in late {
        w.input.gives_at(0, event);
    }
    w.run_ms(20_000);
    assert_eq!(w.blocks(mark, A), [], "no packet follows");
    assert_eq!(w.slice(A).audio_condition, AudioCondition::NoAudioEndpoint);
    assert_eq!(w.input.openings(), [IN], "none is opened");

    w.input.opens(IN, Opens::With(FLOAT_STEREO));
    w.name_input(Some(IN));
    w.run_ms(100);
    assert_eq!(w.slice(A).audio_condition, AudioCondition::AudioRunning);
    assert_eq!(w.input.openings(), [IN, IN]);
    assert_eq!(w.input.held(), [IN]);
    sound_comes(w);
    let blocks = w.blocks(mark, A);
    assert!(blocks.first().expect("its sound").new_start);
    let mut following = blocks[1..].iter();
    assert!(following.all(|b| !b.new_start && b.gap_samples == 0));
}

fn a_buffer() -> AudioInputEvent {
    AudioInputEvent::Buffer(tone_buffer(FLOAT_STEREO, 0, 480, 1000.0, 0.5))
}

// Factor: closeAt=whileOpening
// Proves: TC-002-002-P
#[test]
fn an_input_closed_while_it_opens_gives_nothing_and_is_heard_when_named_again() {
    let mut w = World::new(Setup::cat());
    w.input.opens(IN, Opens::Waits);
    w.in_service();
    w.run_ms(500);
    assert_eq!(w.slice(A).audio_condition, AudioCondition::AudioOpening);
    assert_eq!(w.input.held(), [IN]);
    let late = vec![AudioInputEvent::Opened(FLOAT_STEREO), a_buffer()];
    closed_and_heard_again(&mut w, late);
}

// Factor: closeAt=whileOpen
// Proves: TC-002-002-P
#[test]
fn an_input_closed_while_open_gives_nothing_more_and_is_heard_when_named_again() {
    let mut w = World::linked(Setup::cat());
    sound_comes(&mut w);
    assert!(!w.blocks(0, A).is_empty(), "it was heard");
    closed_and_heard_again(&mut w, vec![a_buffer()]);
}
