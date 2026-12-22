//! TC-004-004: the end of a decoder run given just before a time limit, a stall time or a block of
//! the slice audio, and taken after that moment (CL-007-05: what its decoder has given, receive
//! takes first).
//!
//! The decoder is held before its end until 1 ms before the moment; then it gives the end, and
//! Receive does not run before the moment has passed.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::signal::*;
use common::*;
use wsjt_rust_receive::decoder_run_schedule as schedule;
use wsjt_rust_receive::DecoderPoint::{BeforeEnd, EndGiven};
use wsjt_rust_receive::FT8DecoderRun::{self, Final, First, Second};
use wsjt_rust_receive::OperatingMode::Ft8;
use wsjt_rust_receive::{AudioBlock, PeriodDecoded};

const P: i64 = 15_000;
/// How long Receive does not run after the end is given.
const ASLEEP_MS: i64 = 50;

/// The decoder goes on from before its end until it has given it. Receive does not run meanwhile.
#[track_caller]
fn give_end(b: &Bench, run: FT8DecoderRun) {
    b.assert_held();
    b.pace.hold(hold(run, EndGiven));
    b.pace.release();
    b.pace.wait_until_held();
    assert!(b.receive.decoder_run_in_work(), "the end is not taken yet");
}

// Factor: stationOperatingMode=ft8, stall=afterRunEnded, the end is given before the stall time and
// taken after it; from the requirement
// Proves: TC-004-004-E
#[test]
fn end_given_before_the_stall_time_ends_the_run_as_usual() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &[], 40));
    b.pace.hold(hold(Final, BeforeEnd));
    let until = place(Final).div_ceil(BLOCK) * BLOCK;
    let audio = period(Ft8, &[], 41);
    b.feed(&audio[..until]);
    let made = b.shack_time_ms();
    b.wait_until(made + schedule::FT8_STALL_MS - 1);
    give_end(&b, Final);
    b.sleep(ASLEEP_MS);
    b.receive.run();
    assert!(!b.receive.decoder_run_in_work());
    // A decoder restarted for lack of progress has withdrawn the period's last decoder run.
    let periods = b.periods();
    let PeriodDecoded {
        period_start_ms,
        complete,
        ..
    } = periods[1];
    assert_eq!(
        (periods.len(), period_start_ms, complete),
        (2, T0 + P, true)
    );
    b.pace.release();
}

// Factor: base run, the end of the first decoder run is given before its time limit and taken after
// it; from the requirement
// Proves: TC-004-004-E
#[test]
fn end_given_before_the_time_limit_leaves_the_later_runs_whole() {
    // Nothing but noise in the first 6.5 s: up to its place the first decoder run hears fewer bits
    // of a signal than the 91 of a message and its checksum, the final one more.
    let signals: Vec<Signal> = (0..4).map(|n| cq(n).dt(1.5)).collect();
    let mut audio = period(Ft8, &signals, 42);
    let start = noise(samples_of_ms(6500), 44);
    audio[..start.len()].copy_from_slice(&start);
    let until = place(First).div_ceil(BLOCK) * BLOCK;
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, BeforeEnd));
    b.feed(&audio[..until]);
    b.wait_until(T0 + schedule::FT8_FIRST_LIMIT_MS - 1);
    give_end(&b, First);
    b.sleep(ASLEEP_MS);
    b.receive.run();
    assert!(!b.receive.decoder_run_in_work());
    assert_eq!(b.messages(), [], "all are left to the later decoder runs");
    b.pace.release();
    b.feed(&audio[until..]);
    assert_eq!(sorted(b.texts()), said(&signals));
    assert_eq!(b.periods(), [received(T0, 0, 4)]);
}

// Factor: runEnd=endsAfterLimit, the end is given before the block that brings the next place is
// taken; from the requirement
// Proves: TC-004-004-E
#[test]
fn end_given_before_a_block_is_taken_before_it() {
    let audio = period(Ft8, &[], 43);
    let until = place(Second) / BLOCK * BLOCK;
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, BeforeEnd));
    b.feed(&audio[..until]);
    give_end(&b, First);
    let first_sample_time_ms = (T0 + ms_of_samples(until as i64)) as f64;
    b.sleep(ms_of_samples(BLOCK as i64));
    b.receive.audio_block(AudioBlock {
        samples: audio[until..until + BLOCK].to_vec(),
        first_sample_time_ms,
        gap_samples: 0,
        new_start: false,
    });
    b.pace.release();
    b.settle();
    assert_eq!(b.pace.runs(), [(T0, Some(First)), (T0, Some(Second))]);
}
