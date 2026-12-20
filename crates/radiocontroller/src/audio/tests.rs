use super::*;

const ENCODINGS: [SampleEncoding; 4] = [
    SampleEncoding::Float32,
    SampleEncoding::Pcm16,
    SampleEncoding::Pcm24,
    SampleEncoding::Pcm32,
];

fn encoded(encoding: SampleEncoding, samples: &[f32]) -> Vec<u8> {
    let mut data = Vec::new();
    for &sample in samples {
        encode(encoding, sample, &mut data);
    }
    data
}

#[test]
fn full_scale_gives_the_ends_of_each_encoding() {
    assert_eq!(
        encoded(SampleEncoding::Pcm16, &[1.0, -1.0]),
        [0xff, 0x7f, 0x00, 0x80]
    );
    assert_eq!(
        encoded(SampleEncoding::Pcm24, &[1.0, -1.0]),
        [0xff, 0xff, 0x7f, 0x00, 0x00, 0x80]
    );
    assert_eq!(
        encoded(SampleEncoding::Pcm32, &[1.0, -1.0]),
        [0xff, 0xff, 0xff, 0x7f, 0x00, 0x00, 0x00, 0x80]
    );
    assert_eq!(
        encoded(SampleEncoding::Float32, &[1.0]),
        1.0_f32.to_le_bytes()
    );
}

#[test]
fn a_half_is_rounded_away_from_zero() {
    let half = 0.5 / 32768.0;
    assert_eq!(
        encoded(SampleEncoding::Pcm16, &[half, -half, half * 0.99]),
        [1, 0, 0xff, 0xff, 0, 0]
    );
}

#[test]
fn what_is_encoded_is_decoded_in_each_encoding() {
    let samples = [0.0, 0.5, -0.5, -1.0, 0.25];
    for encoding in ENCODINGS {
        assert_eq!(decoded(encoding, &encoded(encoding, &samples)), samples);
    }
}

#[test]
fn a_packet_holds_a_sample_for_each_channel_of_each_frame() {
    let format = NativeFormat {
        rate_hz: 48_000,
        channels: 2,
        encoding: SampleEncoding::Pcm16,
    };
    let mut buffer = NativeBuffer {
        data: encoded(SampleEncoding::Pcm16, &[0.5, -0.5, 0.25]),
        frames: 2,
        first_frame: 7,
        age_ms: Some(12.5),
        silent: false,
        discontinuity: true,
    };
    let now = TimeOfDayMs(1000);
    let packet = audio_packet(format, &buffer, now).expect("a packet");
    assert_eq!(packet.samples, [0.5, -0.5, 0.25, 0.0]);
    assert_eq!(packet.arrival_time_ms, Some(987.5));
    assert!(packet.discontinuity);
    buffer.silent = true;
    let packet = audio_packet(format, &buffer, now).expect("a packet");
    assert_eq!(packet.samples, [0.0; 4]);
    buffer.frames = 0;
    assert_eq!(audio_packet(format, &buffer, now), None);
}

#[test]
fn a_format_is_accepted_by_rate_channels_and_encoding() {
    let format = |rate_hz, channels, encoding| NativeFormat {
        rate_hz,
        channels,
        encoding,
    };
    for (rate, channels, encoding, input, output) in [
        (48_000, 1, SampleEncoding::Float32, true, true),
        (48_000, 2, SampleEncoding::Pcm24, true, true),
        (44_100, 2, SampleEncoding::Pcm16, true, false),
        (96_000, 2, SampleEncoding::Pcm16, false, false),
        (48_000, 0, SampleEncoding::Pcm16, false, false),
        (48_000, 3, SampleEncoding::Pcm16, false, false),
        (48_000, 2, SampleEncoding::Other, false, false),
    ] {
        let format = format(rate, channels, encoding);
        assert_eq!(format.accepted_for_input(), input, "{format:?}");
        assert_eq!(format.accepted_for_output(), output, "{format:?}");
    }
}
