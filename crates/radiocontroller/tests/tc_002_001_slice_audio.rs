//! TC-002-001: the slice audio made from the packets, with every loss marked ('CL-008-02').

mod common;

use common::capture::{gaps, new_starts, samples, Feed};
use common::{A, STEP_MS};
use wsjt_rust_radiocontroller::{capture_stream, AudioInputEvent, NativeBuffer};

const RATE_HZ: u32 = 48_000;
const TOLERANCE_MS: f64 = capture_stream::GLITCH_TOLERANCE_MS as f64;
/// Samples of the slice audio in 100 ms.
const IN_100_MS: usize = capture_stream::RATE_HZ as usize / 10;

/// 700 Hz on half of full scale.
fn tone(frame: u64) -> f32 {
    let turns = frame as f64 * 700.0 / f64::from(RATE_HZ);
    (0.5 * (turns * std::f64::consts::TAU).sin()) as f32
}

fn feed() -> Feed {
    Feed::new(RATE_HZ, tone)
}

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |a, b| a.max(b.abs()))
}

/// A second of audio whose 10 ms are cut into these numbers of frames.
#[track_caller]
fn cut(cuts: &[usize]) -> Feed {
    let mut feed = feed();
    assert_eq!(cuts.iter().sum::<usize>() as u64, feed.frames_of(STEP_MS));
    for _ in 0..100 {
        let mut left: usize = cuts.iter().sum();
        for &frames in cuts {
            let buffer = feed.next(frames, left as f64 / 48.0);
            feed.w.input.buffer(buffer);
            left -= frames;
        }
        feed.w.step();
    }
    feed
}

// Proves: TC-002-001-P
#[test]
fn the_slice_audio_is_channel_0_however_the_packets_cut_the_frames() {
    let whole = cut(&[480]).samples();
    let nearly_all = 9 * IN_100_MS..=10 * IN_100_MS;
    assert!(nearly_all.contains(&whole.len()), "{}", whole.len());
    let peak = loudest(&whole[IN_100_MS..]);
    assert!((peak - 0.5).abs() < 0.01, "{peak}: channel 0 alone");
    for cuts in [&[100, 380][..], &[1, 479], &[160, 160, 160], &[32; 15]] {
        let cut = cut(cuts).samples();
        let both = whole.len().min(cut.len());
        assert!(nearly_all.contains(&both), "{cuts:?}");
        let off = |n: usize| (whole[n] - cut[n]).abs();
        let worst = (0..both).map(off).fold(0.0, f32::max);
        assert!(worst < 1e-5, "{cuts:?}: {worst}");
    }
}

// Proves: TC-002-001-P
#[test]
fn only_the_first_block_is_a_new_start_and_no_block_is_too_long() {
    let mut feed = feed();
    for _ in 0..5 {
        let buffer = feed.next(9600, 200.0);
        feed.w.run_ms(190);
        feed.w.input.buffer(buffer);
        feed.w.step();
    }
    let blocks = feed.blocks();
    assert!(blocks[0].new_start);
    assert_eq!(new_starts(&blocks), 1);
    assert_eq!(gaps(&blocks), 0);
    let longest = blocks.iter().map(|b| b.samples.len()).max();
    assert!(longest <= Some(capture_stream::BLOCK_SAMPLES_MAX));
}

// Factor: disturbance=knownGap
// Proves: TC-002-001-P
#[test]
fn a_gap_of_known_length_is_left_out_and_counted() {
    let mut feed = feed();
    feed.run_ms(500);
    feed.lose_ms(100);
    feed.run_ms(500);
    let blocks = feed.blocks();
    assert_eq!(new_starts(&blocks), 1);
    assert_eq!(gaps(&blocks), IN_100_MS as u64);
    let at_gap = blocks.iter().filter(|b| b.gap_samples > 0).count();
    assert_eq!(at_gap, 1, "the next block gives it");
    let given = samples(&blocks).len();
    assert!((9 * IN_100_MS..=10 * IN_100_MS).contains(&given), "{given}");
}

// Factor: disturbance=silentPacket
// Proves: TC-002-001-P
#[test]
fn the_frames_of_a_silent_packet_are_zeros_in_their_place() {
    let mut feed = feed();
    feed.run_ms(500);
    for _ in 0..20 {
        feed.step_with(|b| b.silent = true);
    }
    feed.run_ms(500);
    let blocks = feed.blocks();
    assert_eq!((new_starts(&blocks), gaps(&blocks)), (1, 0));
    let samples = samples(&blocks);
    let silent = &samples[5 * IN_100_MS + IN_100_MS / 2..7 * IN_100_MS - IN_100_MS / 2];
    assert!(loudest(silent) < 1e-4, "{}", loudest(silent));
    for sound in [4 * IN_100_MS..5 * IN_100_MS, 8 * IN_100_MS..9 * IN_100_MS] {
        assert!(loudest(&samples[sound]) > 0.49);
    }
}

/// Half a second, one packet changed so, and half a second again.
#[track_caller]
fn one_changed(change: impl FnOnce(&mut NativeBuffer)) -> Feed {
    let mut feed = feed();
    feed.run_ms(500);
    feed.step_with(change);
    feed.run_ms(500);
    feed
}

// Factor: disturbance=flaggedContinuing
// Proves: TC-002-001-P
#[test]
fn a_marked_packet_that_goes_on_in_place_and_time_stays_without_a_mark() {
    let marked = one_changed(|b| b.discontinuity = true);
    let blocks = marked.blocks();
    assert_eq!((new_starts(&blocks), gaps(&blocks)), (1, 0));
    let plain = one_changed(|_| ()).samples();
    assert_eq!(samples(&blocks), plain);
}

// Factor: disturbance=flaggedContinuing
// Proves: TC-002-001-E
#[test]
fn a_marked_packet_is_a_loss_beyond_the_tolerance_of_its_time() {
    for off_ms in [TOLERANCE_MS, -TOLERANCE_MS] {
        let feed = one_changed(|b| {
            b.discontinuity = true;
            b.age_ms = Some(STEP_MS as f64 + off_ms);
        });
        assert_eq!(new_starts(&feed.blocks()), 1, "{off_ms}");
    }
    for off_ms in [TOLERANCE_MS + 0.5, -TOLERANCE_MS - 0.5] {
        let mut feed = feed();
        feed.run_ms(500);
        // Those after it go on from its time, so that it is the only one out of time.
        feed.early_ms = off_ms;
        feed.step_with(|b| b.discontinuity = true);
        feed.run_ms(500);
        assert_eq!(new_starts(&feed.blocks()), 2, "{off_ms}");
    }
}

// Factor: disturbance=unknownLoss
// Proves: TC-002-001-P
#[test]
fn audio_after_each_loss_of_unknown_length_begins_with_a_new_start() {
    let mut lost = feed();
    lost.run_ms(500);
    lost.w.input.gives(AudioInputEvent::BuffersLost);
    lost.run_ms(500);
    let without_time = one_changed(|b| b.age_ms = None);
    let mut back = feed();
    back.run_ms(500);
    back.next_frame -= 4800;
    back.run_ms(500);
    for (loss, feed) in [
        ("buffers not taken in time", lost),
        ("no arrival time", without_time),
        ("a place before the one expected", back),
    ] {
        let blocks = feed.blocks();
        assert_eq!(new_starts(&blocks), 2, "{loss}");
        assert_eq!(gaps(&blocks), 0, "{loss}");
        let second = blocks.iter().rposition(|b| b.new_start);
        let after = samples(&blocks[second.expect("a new start")..]).len();
        assert!((4 * IN_100_MS..=52 * IN_100_MS / 10).contains(&after));
    }
}

// Factor: disturbance=unknownLoss
// Proves: TC-002-001-N
#[test]
fn a_loss_of_unknown_length_goes_before_a_gap_in_the_places() {
    let mut lost = feed();
    lost.run_ms(500);
    lost.w.input.gives(AudioInputEvent::BuffersLost);
    lost.lose_ms(100);
    lost.run_ms(500);
    let mut without_time = feed();
    without_time.run_ms(500);
    without_time.lose_ms(100);
    without_time.step_with(|b| b.age_ms = None);
    without_time.run_ms(500);
    for feed in [lost, without_time] {
        let blocks = feed.blocks();
        assert_eq!((new_starts(&blocks), gaps(&blocks)), (2, 0));
    }
}

// Proves: TC-002-001-N
#[test]
fn an_input_no_longer_named_gives_no_block() {
    let mut feed = feed();
    feed.run_ms(500);
    feed.w.name_input(None);
    assert!(!feed.w.audio_ready(A));
    let before = feed.blocks().len();
    feed.run_ms(500);
    assert_eq!(feed.blocks().len(), before);
}
