//! TC-002-001: the slice audio made from the packets, with a loss given as a gap where its length
//! is known ('CL-008-02').

mod common;

use common::capture::{gaps, new_starts, samples, Feed, PER_MS};
use common::{A, IN, STEP_MS};
use wsjt_rust_radiocontroller::{capture_stream, reopen_wait, AudioInputEvent, NativeBuffer};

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

/// The new starts and the samples of the gaps so far.
fn marks(feed: &Feed) -> (usize, u64) {
    let blocks = feed.blocks();
    (new_starts(&blocks), gaps(&blocks))
}

/// Samples of the slice audio in so many ms.
fn samples_in(ms: i64) -> u64 {
    ms as u64 * u64::from(capture_stream::RATE_HZ) / 1000
}

fn marked_packet(feed: &mut Feed) {
    feed.step_with(|b| b.discontinuity = true);
}

fn packet_after_a_dropped_one(feed: &mut Feed) {
    feed.w.input.gives(AudioInputEvent::BuffersLost);
    feed.step_with(|_| ());
}

/// Its first frame is 100 ms before the one expected: 70 whole turns of the tone.
fn packet_counted_back(feed: &mut Feed) {
    feed.next_frame -= feed.frames_of(100);
    feed.step_with(|_| ());
}

/// What a test does with the stream.
type Act = fn(&mut Feed);

/// The next packet, with a loss reported before it, in each way there is.
const REPORTED: [(&str, Act); 3] = [
    ("marked", marked_packet),
    ("after a dropped one", packet_after_a_dropped_one),
    ("counted back", packet_counted_back),
];

// Factor: disturbance=gapByArrivalTime
// Proves: TC-002-001-P
#[test]
fn a_reported_loss_is_one_gap_as_long_as_its_packet_comes_late() {
    for (loss, reported_packet) in REPORTED {
        let mut feed = feed();
        feed.run_ms(500);
        // Time passes whose frames the PC does not count.
        feed.w.run_ms(100);
        let arrival = feed.w.clock.pc_ms() as f64;
        reported_packet(&mut feed);
        // The next one is expected after this one, so its mark is no second loss.
        marked_packet(&mut feed);
        feed.run_ms(480);
        assert_eq!(marks(&feed), (1, samples_in(100)), "{loss}");
        let blocks = feed.blocks();
        let mut at_gap = blocks.iter().filter(|b| b.gap_samples > 0);
        let after = at_gap.next().expect("a block after the gap");
        assert_eq!(at_gap.count(), 0, "{loss}: one block gives it");
        let off_ms = after.first_sample_time_ms - arrival;
        assert!(off_ms.abs() <= 1.0 / PER_MS, "{loss}: {off_ms} ms");
        let given = samples(&blocks).len();
        let nearly_all = 9 * IN_100_MS..=10 * IN_100_MS;
        assert!(nearly_all.contains(&given), "{loss}: {given}");
    }
}

/// Half a second, a marked packet that comes so much later than expected, and those after it in
/// step with it.
#[track_caller]
fn marked_and_later_by(late_ms: f64) -> (usize, u64) {
    let mut feed = feed();
    feed.run_ms(500);
    feed.early_ms = -late_ms;
    marked_packet(&mut feed);
    feed.run_ms(500);
    marks(&feed)
}

// Factor: disturbance=gapByArrivalTime
// Proves: TC-002-001-E
#[test]
fn a_reported_loss_is_a_gap_only_beyond_the_tolerance_of_its_time() {
    assert_eq!(marked_and_later_by(TOLERANCE_MS), (1, 0));
    let beyond = ((TOLERANCE_MS + 0.5) * PER_MS) as u64;
    assert_eq!(marked_and_later_by(TOLERANCE_MS + 0.5), (1, beyond));
}

// Factor: disturbance=gapByArrivalTime
// Proves: TC-002-001-E
#[test]
fn a_gap_told_by_the_arrival_time_is_rounded_to_whole_samples() {
    let ms = capture_stream::GLITCH_TOLERANCE_MS + 3;
    let later_by = |part: f64| marked_and_later_by(ms as f64 + part / PER_MS);
    assert_eq!(later_by(0.4), (1, samples_in(ms)));
    assert_eq!(later_by(0.6), (1, samples_in(ms) + 1));
}

// Factor: disturbance=noLengthTold
// Proves: TC-002-001-N
#[test]
fn a_reported_loss_whose_packet_comes_earlier_is_no_gap() {
    for early_ms in [TOLERANCE_MS, TOLERANCE_MS + 0.5, 100.0] {
        assert_eq!(marked_and_later_by(-early_ms), (1, 0), "{early_ms}");
    }
}

// Factor: disturbance=noLengthTold
// Proves: TC-002-001-P
#[test]
fn audio_goes_on_without_a_mark_where_nothing_tells_the_length_of_a_loss() {
    let plain = one_changed(|_| ()).samples();
    let without_time: Act = |feed| feed.step_with(|b| b.age_ms = None);
    let late_without_time: Act = |feed| {
        feed.w.run_ms(100);
        feed.step_with(|b| {
            b.discontinuity = true;
            b.age_ms = None;
        });
    };
    for (loss, packet) in [
        ("counted back", packet_counted_back as Act),
        ("after a dropped one", packet_after_a_dropped_one),
        ("without an arrival time", without_time),
        ("marked, late and without its time", late_without_time),
    ] {
        let mut feed = feed();
        feed.run_ms(500);
        packet(&mut feed);
        feed.run_ms(500);
        assert_eq!(marks(&feed), (1, 0), "{loss}");
        let given = feed.samples();
        assert_eq!(given.len(), plain.len(), "{loss}");
        let off = given.iter().zip(&plain).map(|(a, b)| (a - b).abs());
        let worst = off.fold(0.0, f32::max);
        assert!(worst < 1e-5, "{loss}: {worst}");
    }
}

// Factor: disturbance=knownGap
// Proves: TC-002-001-N
#[test]
fn the_frames_tell_a_gap_before_the_arrival_time_does() {
    let marked_without_time: Act = |feed| {
        feed.step_with(|b| {
            b.discontinuity = true;
            b.age_ms = None;
        });
    };
    for (loss, packet) in [
        ("marked", marked_packet as Act),
        ("after a dropped one", packet_after_a_dropped_one),
        ("marked, without its time", marked_without_time),
    ] {
        // The arrival times tell a longer gap, and none.
        for (frames_ms, late_ms) in [(50, 100), (100, 0)] {
            let mut feed = feed();
            feed.run_ms(500);
            feed.next_frame += feed.frames_of(frames_ms);
            feed.w.run_ms(late_ms);
            packet(&mut feed);
            feed.run_ms(500);
            let told = (1, samples_in(frames_ms));
            assert_eq!(marks(&feed), told, "{loss}, {late_ms} ms late");
        }
    }
}

// Factor: disturbance=gapByArrivalTime
// Proves: TC-002-001-P
#[test]
fn a_packet_without_an_arrival_time_counts_as_come_when_expected_after_its_gap() {
    // The gap its frames tell, how late the marked packet after it comes, and all gaps.
    for (gap_ms, late_ms, all_ms) in [(100, 0, 100), (100, 50, 150), (0, 50, 50)] {
        let mut feed = feed();
        feed.run_ms(500);
        feed.lose_ms(gap_ms);
        feed.step_with(|b| b.age_ms = None);
        feed.w.run_ms(late_ms);
        marked_packet(&mut feed);
        feed.run_ms(500);
        let told = (1, samples_in(all_ms));
        assert_eq!(marks(&feed), told, "{gap_ms} ms, {late_ms} ms late");
    }
}

// Factor: disturbance=gapByArrivalTime
// Proves: TC-002-001-E
#[test]
fn a_first_packet_without_an_arrival_time_counts_as_come_when_it_is_taken() {
    let beyond = TOLERANCE_MS + 0.5;
    for (late_ms, gap) in [
        (0.0, 0),
        (TOLERANCE_MS, 0),
        (beyond, (beyond * PER_MS) as u64),
    ] {
        let mut feed = feed();
        feed.step_with(|b| b.age_ms = None);
        // It is taken now, so the next one is expected its length from now.
        feed.w.run_ms(STEP_MS);
        feed.early_ms = -late_ms;
        marked_packet(&mut feed);
        feed.run_ms(500);
        assert_eq!(marks(&feed), (1, gap), "{late_ms} ms late");
    }
}

// Factor: disturbance=knownGap
// Proves: TC-002-001-P
#[test]
fn the_frames_are_counted_on_from_a_packet_counted_back() {
    let mut feed = feed();
    feed.run_ms(500);
    packet_counted_back(&mut feed);
    // No time passes, so only the count of the frames tells it.
    feed.next_frame += feed.frames_of(50);
    feed.run_ms(500);
    assert_eq!(marks(&feed), (1, samples_in(50)));
}

// Proves: TC-002-001-N
#[test]
fn a_later_arrival_without_a_reported_loss_is_no_loss() {
    let on_time: Act = |feed| feed.step_with(|_| ());
    // A loss reported before an earlier packet is none before this one.
    for (before, packet) in [("nothing", on_time)].into_iter().chain(REPORTED) {
        let mut feed = feed();
        feed.run_ms(500);
        packet(&mut feed);
        feed.w.run_ms(100);
        feed.run_ms(500);
        assert_eq!(marks(&feed), (1, 0), "{before} reported before");
    }
}

// Proves: TC-002-001-N
#[test]
fn a_new_start_has_no_gap_before_it_whatever_is_reported() {
    for (loss, reported_packet) in REPORTED {
        let mut feed = feed();
        feed.next_frame = feed.frames_of(1000);
        feed.w.run_ms(100);
        reported_packet(&mut feed);
        feed.run_ms(500);
        assert!(feed.blocks()[0].new_start, "{loss}");
        assert_eq!(marks(&feed), (1, 0), "{loss}");
    }
}

// Proves: TC-002-001-P
#[test]
fn a_new_start_comes_only_once_audio_ready_has_become_true_again() {
    let named_again: Act = |feed| {
        feed.w.name_input(None);
        assert!(!feed.w.audio_ready(A));
        feed.w.name_input(Some(IN));
        feed.w.step();
    };
    let missing: Act = |feed| {
        feed.w.input.gives(AudioInputEvent::Missing);
        feed.w.step();
        assert!(!feed.w.audio_ready(A));
        feed.w.run_ms(reopen_wait::FIRST_RETRY_MS + 50);
    };
    for (way, ready_again) in [("named again", named_again), ("missing", missing)] {
        let mut feed = feed();
        feed.run_ms(500);
        feed.lose_ms(100);
        feed.run_ms(100);
        for (_, reported_packet) in REPORTED {
            feed.w.run_ms(100);
            reported_packet(&mut feed);
            feed.run_ms(100);
        }
        let lost = samples_in(400);
        assert_eq!(marks(&feed), (1, lost), "{way}: audioReady stayed true");
        // Reported in the old start, and the new one has no gap for it.
        feed.w.input.gives(AudioInputEvent::BuffersLost);
        feed.w.step();
        let before = feed.blocks().len();
        ready_again(&mut feed);
        assert!(feed.w.audio_ready(A), "{way}");
        feed.next_frame += feed.frames_of(100);
        feed.run_ms(500);
        assert!(feed.blocks()[before].new_start, "{way}");
        assert_eq!(marks(&feed), (2, lost), "{way}");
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
