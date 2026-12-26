//! TC-007-011: the slice audio tied to the PC clock ('CL-007-11').

mod common;

use common::capture::{gaps, moved_ms, new_starts, Feed, PER_MS};
use common::STEP_MS;
use wsjt_rust_radiocontroller::{capture_clock, AudioBlock};

const REANCHOR_MS: f64 = capture_clock::REANCHOR_MS as f64;
/// How exactly a time of day is given: less than a sample of the slice audio.
const EXACT_MS: f64 = 0.01;

fn feed() -> Feed {
    Feed::new(48_000, |frame| if frame % 100 < 50 { 0.1 } else { -0.1 })
}

#[track_caller]
fn one_stream(blocks: &[AudioBlock]) {
    assert_eq!((new_starts(blocks), gaps(blocks)), (1, 0));
}

/// The blocks of one stream without a gap keep their time but for one move by `by_ms`, if any.
#[track_caller]
fn moves_once(blocks: &[AudioBlock], by_ms: f64) {
    one_stream(blocks);
    tie_moves_once(blocks, by_ms);
}

/// The blocks from first to last keep their time but for one move by `by_ms`, if any.
#[track_caller]
fn tie_moves_once(blocks: &[AudioBlock], by_ms: f64) {
    let moved = moved_ms(blocks);
    assert!(
        moved[0].abs() < EXACT_MS && (moved[moved.len() - 1] - by_ms).abs() < EXACT_MS,
        "{moved:?}"
    );
    let steady = |ms: &f64| ms.abs() < EXACT_MS || (ms - by_ms).abs() < EXACT_MS;
    assert!(moved.iter().all(steady), "{moved:?}");
}

// Proves: TC-007-011-P
#[test]
fn the_first_sample_stands_at_the_arrival_of_its_packet_and_each_block_goes_on() {
    let mut feed = feed();
    let arrival = feed.w.clock.pc_ms() as f64;
    feed.run_ms(2000);
    let blocks = feed.blocks();
    let off = blocks[0].first_sample_time_ms - arrival;
    assert!(off.abs() < EXACT_MS, "{off} ms");
    moves_once(&blocks, 0.0);
}

// Factor: firstArrival=false
// Proves: TC-007-011-P
#[test]
fn without_an_arrival_time_the_first_sample_stands_where_its_packet_is_taken() {
    let mut feed = feed();
    feed.step_with(|b| b.age_ms = None);
    let taken = feed.w.clock.pc_ms() as f64;
    feed.run_ms(1000);
    let blocks = feed.blocks();
    let off = blocks[0].first_sample_time_ms - taken;
    assert!(off.abs() < EXACT_MS, "{off} ms");
    moves_once(&blocks, 0.0);
}

// Proves: TC-007-011-P
#[test]
fn a_gap_by_itself_leaves_the_tie_where_it_is() {
    // Longer than the distance that moves the tie.
    let gap_ms = 2 * capture_clock::REANCHOR_MS;
    let by_frames: fn(&mut Feed, i64) = |feed, ms| {
        feed.lose_ms(ms);
        feed.step_with(|_| ());
    };
    let by_arrival_time: fn(&mut Feed, i64) = |feed, ms| {
        feed.w.run_ms(ms);
        feed.step_with(|b| b.discontinuity = true);
    };
    for (told, gap) in [("frames", by_frames), ("arrival time", by_arrival_time)] {
        // A distance too small to move the tie is not taken up at the gap either.
        for distance_ms in [0.0, REANCHOR_MS / 2.0, -REANCHOR_MS / 2.0] {
            let mut feed = feed();
            // No packet comes before its frames.
            feed.early_ms = REANCHOR_MS;
            feed.run_ms(500);
            feed.early_ms += distance_ms;
            feed.run_ms(500);
            gap(&mut feed, gap_ms);
            feed.run_ms(500);
            let blocks = feed.blocks();
            let one_gap = (1, (gap_ms as f64 * PER_MS) as u64);
            let marks = (new_starts(&blocks), gaps(&blocks));
            assert_eq!(marks, one_gap, "{told}, {distance_ms} ms");
            tie_moves_once(&blocks, 0.0);
        }
    }
}

// Factor: drift=moving
// Proves: TC-007-011-P
#[test]
fn a_drift_moves_the_tie_each_time_it_has_grown_too_large() {
    for per_step_ms in [0.5, -0.5] {
        let mut feed = feed();
        let steps_to_one_move = (REANCHOR_MS / 0.5) as usize;
        if per_step_ms < 0.0 {
            // No packet comes before its frames.
            feed.early_ms = 3.0 * REANCHOR_MS;
        }
        for _ in 0..2 * steps_to_one_move + 20 {
            feed.run_ms(STEP_MS);
            feed.early_ms += per_step_ms;
        }
        let blocks = feed.blocks();
        one_stream(&blocks);
        let by = -(REANCHOR_MS + 0.5) * f64::signum(per_step_ms);
        let moved = moved_ms(&blocks);
        for ms in &moved {
            let times = (ms / by).round();
            assert!((0.0..=2.0).contains(&times), "{moved:?}");
            assert!((ms - times * by).abs() < EXACT_MS, "{moved:?}");
        }
        assert!((moved[moved.len() - 1] - 2.0 * by).abs() < EXACT_MS);
    }
}

// Factor: drift=pcClockMoved
// Proves: TC-007-011-P
#[test]
fn a_move_of_the_pc_clock_moves_the_tie_without_a_new_start() {
    for by_ms in [200, -3_600_000, capture_clock::REANCHOR_MS + 1] {
        let mut feed = feed();
        feed.run_ms(1000);
        feed.w.clock.move_pc(by_ms);
        feed.run_ms(1000);
        moves_once(&feed.blocks(), by_ms as f64);
    }
}

// Factor: drift=pcClockMoved
// Proves: TC-007-011-E
#[test]
fn a_move_no_larger_than_the_allowed_distance_leaves_the_tie() {
    for by_ms in [capture_clock::REANCHOR_MS, -capture_clock::REANCHOR_MS] {
        let mut feed = feed();
        feed.run_ms(1000);
        feed.w.clock.move_pc(by_ms);
        feed.run_ms(1000);
        moves_once(&feed.blocks(), 0.0);
    }
}
