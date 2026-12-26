use super::*;

const START_MS: f64 = 1_000_000.0;

fn packet(first_frame: u64, samples: Vec<f32>, rate_hz: u32) -> AudioPacket {
    AudioPacket {
        samples,
        first_frame,
        arrival_time_ms: Some(START_MS + first_frame as f64 * 1000.0 / f64::from(rate_hz)),
        silent: false,
        discontinuity: false,
    }
}

fn tone(hz: f64, rate_hz: u32, frames: std::ops::Range<u64>) -> Vec<f32> {
    frames
        .map(|n| (2.0 * PI * hz * n as f64 / f64::from(rate_hz)).sin() as f32)
        .collect()
}

/// The samples of a tone converted in packets of `length` frames.
fn converted(hz: f64, rate_hz: u32, length: usize) -> Vec<f32> {
    let input = tone(hz, rate_hz, 0..u64::from(rate_hz));
    let mut audio = SliceAudio::new(rate_hz);
    let mut out = Vec::new();
    for (i, part) in input.chunks(length).enumerate() {
        let packet = packet((i * length) as u64, part.to_vec(), rate_hz);
        for block in audio.take(&packet, 1, 0.0) {
            assert!(block.samples.len() <= capture_stream::BLOCK_SAMPLES_MAX);
            assert_eq!(block.gap_samples, 0);
            assert_eq!(block.new_start, out.is_empty());
            let at = out.len() as f64 * 1000.0 / f64::from(capture_stream::RATE_HZ);
            assert!((block.first_sample_time_ms - START_MS - at).abs() < 1e-6);
            out.extend(block.samples);
        }
    }
    out
}

/// The tone's level in dB and its place against the input's, in output samples.
fn level_and_place(out: &[f32], hz: f64) -> (f64, f64) {
    let rate = f64::from(capture_stream::RATE_HZ);
    let inside = 1200..10_800;
    let count = inside.len() as f64;
    let (mut s, mut c) = (0.0, 0.0);
    for n in inside {
        let angle = 2.0 * PI * hz * n as f64 / rate;
        s += f64::from(out[n]) * angle.sin();
        c += f64::from(out[n]) * angle.cos();
    }
    let amplitude = 2.0 * s.hypot(c) / count;
    let place = c.atan2(s) / (2.0 * PI * hz / rate);
    (20.0 * amplitude.log10(), place)
}

#[test]
fn the_passband_keeps_its_level_and_place_at_both_rates() {
    for rate_hz in [48_000, 44_100] {
        for hz in [
            100.0,
            1000.0,
            2500.0,
            capture_stream::PASSBAND_HIGH_HZ as f64,
        ] {
            let (db, place) = level_and_place(&converted(hz, rate_hz, 480), hz);
            assert!(
                db.abs() <= capture_stream::PASSBAND_RIPPLE_DB,
                "{hz} Hz at {rate_hz}: {db} dB"
            );
            assert!(place.abs() < 0.01, "{hz} Hz at {rate_hz}: {place}");
        }
    }
}

#[test]
fn the_stopband_is_lowered_at_both_rates() {
    for rate_hz in [48_000, 44_100] {
        for hz in [
            capture_stream::STOPBAND_LOW_HZ as f64,
            8000.0,
            11_900.0,
            20_000.0,
        ] {
            let out = converted(hz, rate_hz, 480);
            let peak = out[1200..10_800]
                .iter()
                .fold(0.0_f32, |peak, x| peak.max(x.abs()));
            let db = 20.0 * f64::from(peak).log10();
            assert!(
                db <= -(capture_stream::STOPBAND_DB as f64),
                "{hz} Hz at {rate_hz}: {db} dB"
            );
        }
    }
}

#[test]
fn the_cut_of_the_packets_changes_no_sample() {
    for rate_hz in [48_000, 44_100] {
        let whole = converted(1000.0, rate_hz, 4410);
        for length in [1, 7, 441] {
            let cut = converted(1000.0, rate_hz, length);
            let both = cut.len().min(whole.len());
            assert!(both > 11_900);
            assert_eq!(cut[..both], whole[..both]);
        }
    }
}

#[test]
fn a_gap_of_known_length_is_counted_and_left_out() {
    let mut audio = SliceAudio::new(48_000);
    let before = audio.take(&packet(0, vec![0.5; 480], 48_000), 1, 0.0);
    let after = audio.take(&packet(960, vec![0.5; 480], 48_000), 1, 0.0);
    let of = |blocks: &[AudioBlock]| blocks.iter().map(|b| b.samples.len()).sum::<usize>();
    // What was held back of the frames before the gap comes first, then the frames after it.
    let held = after
        .iter()
        .take_while(|b| b.gap_samples == 0)
        .map(|b| b.samples.len())
        .sum::<usize>();
    assert_eq!(of(&before) + held, 120);
    let next = after
        .iter()
        .find(|b| b.gap_samples > 0)
        .expect("the block after the gap");
    assert_eq!(next.gap_samples, 120);
    assert!(!next.new_start);
    assert!((next.first_sample_time_ms - START_MS - 20.0).abs() < 1e-6);
}

/// At 44100 Hz a gap told by the arrival time is no whole number of frames.
#[test]
fn a_gap_told_in_time_is_exactly_its_samples_wherever_the_frames_end() {
    let per_ms = f64::from(capture_stream::RATE_HZ) / 1000.0;
    for rate_hz in [48_000, 44_100] {
        let frame_ms = 1000.0 / f64::from(rate_hz);
        for length in 400..550_u64 {
            for gap in [25, 26, 27, 120, 1201_u64] {
                let mut audio = SliceAudio::new(rate_hz);
                let sound = |frames: u64| vec![0.5; frames as usize];
                let mut blocks = audio.take(&packet(0, sound(length), rate_hz), 1, 0.0);
                let mut next = packet(length, sound(480), rate_hz);
                let late_ms = gap as f64 / per_ms;
                next.arrival_time_ms = next.arrival_time_ms.map(|ms| ms + late_ms);
                next.discontinuity = true;
                blocks.extend(audio.take(&next, 1, 0.0));

                let at = format!("{length} frames at {rate_hz}, a gap of {gap}");
                let given: Vec<u64> = blocks.iter().map(|b| b.gap_samples).collect();
                assert_eq!(given.iter().filter(|&&n| n > 0).count(), 1, "{at}");
                assert_eq!(given.iter().sum::<u64>(), gap, "{at}");
                // The place of the frames after the gap is off by less than an output sample.
                let run = audio.run.as_ref().expect("a run");
                let due = (length + 480) as f64 + late_ms / frame_ms;
                let off = (run.next_frame as f64 - due).abs() * frame_ms * per_ms;
                assert!(off < 1.0, "{at}: {off}");
            }
        }
    }
}

#[test]
fn the_tie_moves_only_by_more_than_its_limit() {
    let time_after = |moved: f64| {
        let mut audio = SliceAudio::new(48_000);
        audio.take(&packet(0, vec![0.5; 480], 48_000), 1, 0.0);
        let mut next = packet(480, vec![0.5; 480], 48_000);
        next.arrival_time_ms = Some(START_MS + 10.0 + moved);
        audio.take(&next, 1, 0.0);
        let mut last = packet(960, vec![0.5; 480], 48_000);
        last.arrival_time_ms = Some(START_MS + 20.0 + moved);
        let block = audio.take(&last, 1, 0.0).remove(0);
        assert!(!block.new_start);
        block.first_sample_time_ms
    };
    let limit = capture_clock::REANCHOR_MS as f64;
    let steady = time_after(0.0);
    assert!((time_after(limit) - steady).abs() < 1e-6);
    assert!((time_after(limit + 1.0) - steady - limit - 1.0).abs() < 1e-6);
    assert!((time_after(-3_600_000.0) - steady + 3_600_000.0).abs() < 1e-6);
}

#[test]
fn the_first_channel_is_taken() {
    let mut audio = SliceAudio::new(48_000);
    let frames: Vec<f32> = (0..4800).flat_map(|_| [0.25, -1.0]).collect();
    let blocks = audio.take(&packet(0, frames, 48_000), 2, 0.0);
    let middle = blocks[2].samples[0];
    assert!((middle - 0.25).abs() < 1e-3, "{middle}");
}
