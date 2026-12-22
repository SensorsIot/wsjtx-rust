//! TC-004-004: the decoder runs of a period, at their places, with their time limits and their
//! stall times (CL-007-05).
//!
//! A block of 100 ms is taken 30 ms after its last sample. So a decoder run whose place lies in
//! the block that ends at t is made at t + 30 ms, and no block, place, period start or time limit
//! falls together with another.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use std::thread;
use std::time::Duration;

use common::signal::*;
use common::*;
use wsjt_rust_receive::decoder_run_schedule as schedule;
use wsjt_rust_receive::DecoderPoint::{Begun, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::{self, Final, First, Second};
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};

const FT8_MS: i64 = 15_000;
const LATENCY: i64 = LATENCY_MS as i64;

/// The moment the block is taken whose last sample is the first at or after this place.
fn made_at(period_start_ms: i64, place: usize) -> i64 {
    let block_end = place.div_ceil(BLOCK) * BLOCK;
    period_start_ms + ms_of_samples(block_end as i64) + LATENCY
}

fn runs(b: &Bench) -> Vec<(i64, FT8DecoderRun)> {
    let runs = b.pace.runs().into_iter();
    runs.map(|(start, run)| (start, run.expect("an FT8 decoder run")))
        .collect()
}

/// A whole period without a transmission.
fn empty(mode: OperatingMode, seed: u64) -> Vec<f32> {
    period(mode, &[], seed)
}

fn in_work(b: &Bench) -> bool {
    b.receive.decoder_run_in_work()
}

// Proves: TC-004-004-P
#[test]
fn ft8_period_has_its_three_runs_each_with_the_sample_that_reaches_its_place() {
    let mut b = Bench::at_t0(|_| ());
    let audio = empty(Ft8, 1);
    let mut given = 0;
    let mut made = Vec::new();
    for run in [First, Second, Final] {
        // The last sample before the place reaches it, and the one before that does not.
        b.feed(&audio[given..place(run) - 1]);
        assert_eq!(runs(&b), made, "before the place of {run:?}");
        b.feed(&audio[place(run) - 1..place(run)]);
        given = place(run);
        made.push((T0, run));
        assert_eq!(runs(&b), made, "at the place of {run:?}");
    }
    b.feed(&audio[given..]);
    assert_eq!(runs(&b), made);
}

// Factor: stationOperatingMode=ft4
// Proves: TC-004-004-P
#[test]
fn ft4_period_has_one_run_with_the_sample_that_reaches_its_place() {
    let mut b = Bench::at_t0(|w| w.mode = Ft4);
    let audio = empty(Ft4, 1);
    let place = last_place(Ft4);
    b.feed(&audio[..place - 1]);
    assert_eq!(b.pace.runs(), []);
    b.feed(&audio[place - 1..]);
    assert_eq!(b.pace.runs(), [(T0, None)]);
}

// Factor: runEnd=endsAfterLimit
// Factor: base run, 1 ms before the limit; from the requirement
// Proves: TC-004-004-E
#[test]
fn run_in_work_at_its_time_limit_gives_nothing_more_and_the_next_is_made() {
    let signals = cqs(4);
    let audio = period(Ft8, &signals, 2);
    for (past_limit, messages_expected) in [(-1, None), (0, Some(1))] {
        let mut b = Bench::at_t0(|_| ());
        b.pace.hold(hold(First, MessageGiven));
        b.feed(&audio[..samples_of_ms(13_300)]);
        b.assert_held();
        b.wait_until(T0 + schedule::FT8_FIRST_LIMIT_MS + past_limit);
        b.release();
        let of_first = b.messages().len();
        match messages_expected {
            // Without the limit the first decoder run goes on to its other messages.
            None => assert!(of_first > 1, "{:?}", b.texts()),
            Some(n) => assert_eq!(of_first, n, "{:?}", b.texts()),
        }
        assert!(!in_work(&b), "its end comes as usual");
        b.feed(&audio[samples_of_ms(13_300)..]);
        assert_eq!(runs(&b), [(T0, First), (T0, Second), (T0, Final)]);
        // What the limit cut off, the final decoder run gives.
        assert_eq!(sorted(b.texts()), said(&signals));
        assert!(b.periods()[0].complete);
    }
}

// Factor: runEnd=endsAfterNextPlace
// Proves: TC-004-004-P
#[test]
fn run_due_while_another_is_in_work_is_never_made() {
    let audio = period(Ft8, &cqs(2), 3);
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, Begun));
    b.feed(&audio[..samples_of_ms(13_700)]);
    b.assert_held();
    b.release();
    b.feed(&audio[samples_of_ms(13_700)..]);
    assert_eq!(runs(&b), [(T0, First), (T0, Final)]);
}

/// A Bench in which every decoder run of one period has gone to its end, and the first of the
/// next is held as it begins. Gives when that one was made.
fn held_after_a_period(mode: OperatingMode) -> (Bench, i64) {
    let mut b = Bench::at_t0(|w| w.mode = mode);
    b.feed(&empty(mode, 4));
    let next = T0 + period_ms(mode);
    let first_place = match mode {
        Ft8 => place(First),
        Ft4 => last_place(Ft4),
    };
    b.pace.hold(hold_any(Begun));
    let made = made_at(next, first_place);
    let audio = empty(mode, 5);
    b.feed(&audio[..first_place.div_ceil(BLOCK) * BLOCK]);
    b.assert_held();
    assert_eq!(b.shack_time_ms(), made);
    (b, made)
}

/// The decoder run in work is restarted when this much time has passed since `since`, and not
/// 1 ms before.
#[track_caller]
fn assert_stalls(b: &mut Bench, since: i64, stall_ms: i64) {
    b.wait_until(since + stall_ms - 1);
    assert!(in_work(b), "1 ms before the stall time");
    b.wait_until(since + stall_ms);
    assert!(!in_work(b), "at the stall time");
    // What the decoder restarted goes on with reaches nobody.
    b.pace.release();
}

// Factor: stationOperatingMode=ft8, stall=afterRunEnded
// Factor: stationOperatingMode=ft4, stall=afterRunEnded
// Proves: TC-004-004-E
#[test]
fn run_without_progress_is_restarted_at_the_stall_time_of_its_mode() {
    for (mode, stall_ms) in [(Ft8, schedule::FT8_STALL_MS), (Ft4, schedule::FT4_STALL_MS)] {
        let (mut b, made) = held_after_a_period(mode);
        assert_stalls(&mut b, made, stall_ms);
        // A later period is decoded again.
        b.start_audio_at(T0 + 4 * period_ms(mode));
        b.take();
        let signals = cqs(2);
        b.feed(&period(mode, &signals, 6));
        assert_eq!(sorted(b.texts()), said(&signals), "{mode:?}");
    }
}

// Factor: stationOperatingMode=ft8, stall=afterRunEnded, a message comes in between; from the
// requirement
// Proves: TC-004-004-E
#[test]
fn message_is_progress_and_the_stall_time_counts_from_it() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&empty(Ft8, 4));
    b.pace.hold(hold(First, Begun));
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&period(Ft8, &cqs(2), 7)[..samples_of_ms(11_900)]);
    let made = b.shack_time_ms();
    b.wait(8000);
    b.release();
    b.assert_held();
    assert_eq!(b.messages().len(), 1);
    assert_stalls(&mut b, made + 8000, schedule::FT8_STALL_MS);
}

// Factor: stationOperatingMode=ft8, stall=afterRunEnded, the message is given before the stall
// time and taken after it; from the requirement
// Proves: TC-004-004-E
#[test]
fn message_given_before_the_stall_time_is_judged_is_taken_first() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&empty(Ft8, 4));
    b.pace.hold(hold(First, Begun));
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&period(Ft8, &cqs(2), 7)[..samples_of_ms(11_900)]);
    let made = b.shack_time_ms();
    b.wait_until(made + schedule::FT8_STALL_MS - 1);
    // The decoder gives its first message, and receive does not run before the time has passed.
    b.pace.release();
    while !b.pace.is_held() {
        thread::sleep(Duration::from_micros(200));
    }
    b.sleep(50);
    b.receive.run();
    assert_eq!(b.messages().len(), 1);
    assert!(in_work(&b), "the message is progress");
    assert_stalls(
        &mut b,
        made + schedule::FT8_STALL_MS - 1 + 50,
        schedule::FT8_STALL_MS,
    );
}

// Factor: stall=beforeAnyRunEnded
// Factor: stationOperatingMode=ft8, stall=afterRunEnded, after a restart; from the requirement
// Proves: TC-004-004-E
#[test]
fn first_run_of_a_decoder_that_has_just_started_has_the_long_stall_time() {
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, Begun));
    b.feed(&empty(Ft8, 8)[..samples_of_ms(11_900)]);
    b.assert_held();
    let made = b.shack_time_ms();
    assert_stalls(&mut b, made, schedule::FIRST_STALL_MS);

    let (mut b, made) = held_after_a_period(Ft8);
    assert_stalls(&mut b, made, schedule::FT8_STALL_MS);
    b.pace.hold(hold(First, Begun));
    b.start_audio_at(T0 + 4 * FT8_MS);
    b.feed(&empty(Ft8, 9)[..samples_of_ms(11_900)]);
    b.assert_held();
    let made = b.shack_time_ms();
    assert_stalls(&mut b, made, schedule::FIRST_STALL_MS);
}

// Factor: stall=afterWithdrawal
// Proves: TC-004-004-P
#[test]
fn withdrawn_run_that_meets_no_halt_point_is_restarted_at_its_stall_time() {
    let (mut b, made) = held_after_a_period(Ft8);
    b.wait(1000);
    b.lose_audio();
    assert!(in_work(&b));
    assert_stalls(&mut b, made, schedule::FT8_STALL_MS);
}

// Factor: stationOperatingMode=ft8, stall=afterRunEnded, the OperatingMode changes during the
// run; from the requirement
// Proves: TC-004-004-E
#[test]
fn stall_time_stays_that_of_the_runs_mode_after_a_change_of_the_mode() {
    let (mut b, made) = held_after_a_period(Ft8);
    b.mode(Ft4);
    assert_stalls(&mut b, made, schedule::FT8_STALL_MS);
}

// Factor: stationOperatingMode=ft8, stall=afterRunEnded, the PC sleeps during the run, or its
// clock is moved; from the requirement
// Proves: TC-004-004-E
#[test]
fn stall_time_counts_a_sleep_and_no_move_of_the_pc_clock() {
    let (mut b, _) = held_after_a_period(Ft8);
    b.move_pc_clock(schedule::FT8_STALL_MS);
    assert!(in_work(&b), "a move of the PC clock is no time passed");
    b.sleep(schedule::FT8_STALL_MS);
    b.receive.run();
    assert!(!in_work(&b), "the time of the sleep has passed");
}

// Factor: timeMovedForward=true
// Proves: TC-004-004-P
#[test]
fn shack_time_moved_forward_moves_the_next_period_and_not_the_places() {
    let mut b = Bench::at_t0(|_| ());
    let noise = noise(samples_of_ms(30_000), 10);
    b.feed(&noise[..samples_of_ms(3000)]);
    // Samples from here on are 2 s later on the shack time: the period ends after 13 s of audio.
    b.set_clock_correction(2000);
    b.feed(&noise[samples_of_ms(3000)..place(First) - 1]);
    assert_eq!(runs(&b), []);
    b.feed(&noise[place(First) - 1..samples_of_ms(13_000)]);
    assert_eq!(runs(&b), [(T0, First)]);
    let next = samples_of_ms(13_000);
    b.feed(&noise[next..next + place(First) - 1]);
    assert_eq!(
        runs(&b),
        [(T0, First)],
        "the later places are not reached before the next period"
    );
    b.feed(&noise[next + place(First) - 1..next + place(First)]);
    assert_eq!(runs(&b), [(T0, First), (T0 + FT8_MS, First)]);
}

// Factor: periodJoin=afterFirstPlace
// Factor: periodJoin=afterFirstPlace, at the first place and just before it; from the requirement
// Proves: TC-004-004-E
#[test]
fn place_is_reached_only_after_the_periods_first_sample() {
    // The first place lies 11808 ms after the period start.
    let first_place_ms = ms_of_samples(place(First) as i64);
    let rows = [
        (first_place_ms - 1, vec![First, Second, Final]),
        (first_place_ms, vec![Second, Final]),
        (12_000, vec![Second, Final]),
    ];
    for (starts_at, expected) in rows {
        let mut b = Bench::new();
        b.start_audio_at(T0 + starts_at);
        b.feed_silence(samples_of_ms(FT8_MS - starts_at));
        let expected: Vec<_> = expected.into_iter().map(|run| (T0, run)).collect();
        assert_eq!(runs(&b), expected, "audio from {starts_at} ms");
    }
}

// Factor: periodJoin=laterStartAfterRunMade
// Proves: TC-004-004-N
#[test]
fn new_start_in_a_period_with_a_run_made_gets_no_run_before_the_next_period() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&empty(Ft8, 11)[..samples_of_ms(12_000)]);
    assert_eq!(runs(&b), [(T0, First)]);
    b.begin_new_start();
    b.feed(&empty(Ft8, 12)[samples_of_ms(12_000)..]);
    assert_eq!(runs(&b), [(T0, First)]);
    b.feed(&empty(Ft8, 13));
    let next = T0 + FT8_MS;
    assert_eq!(
        runs(&b),
        [(T0, First), (next, First), (next, Second), (next, Final)]
    );
}
