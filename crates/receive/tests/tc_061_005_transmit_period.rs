//! TC-061-005: what receive does in a period the station transmits in (CL-061-04).
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::signal::*;
use common::spectrum::{ROW, TRANSFORM};
use common::*;
use wsjt_rust_receive::transmit_periods::KEPT_PERIODS;
use wsjt_rust_receive::DecoderPoint::{Begun, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::{Final, First, Second};
use wsjt_rust_receive::OperatingMode::Ft8;
use wsjt_rust_receive::PeriodDecoded;

const P: i64 = 15_000;
const PERIOD: usize = 15 * RATE;

/// The PeriodDecoded of a transmit period: it spans nothing, and its last decoder run was not
/// made.
fn transmitted(period_start_ms: i64, next_number: u32) -> PeriodDecoded {
    PeriodDecoded {
        complete: false,
        transmit_period: true,
        ..received(period_start_ms, next_number, next_number)
    }
}

/// The starts of the periods with a decoder run made.
fn decoded(b: &Bench) -> Vec<i64> {
    let mut starts: Vec<i64> = b.pace.runs().into_iter().map(|(start, _)| start).collect();
    starts.dedup();
    starts
}

/// A period with a transmission: on the air from its first block to 1.8 s before its end.
fn transmit_period(b: &mut Bench) {
    b.transmit();
    b.feed_silence(samples_of_ms(13_200));
    b.on_air(false);
    b.feed_silence(samples_of_ms(P - 13_200));
}

// Proves: TC-061-005-P
#[test]
fn period_without_a_transmission_is_decoded_and_not_marked() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &cqs(2), 1));
    b.feed_silence(samples_of_ms(1000));
    assert_eq!(decoded(&b), [T0]);
    assert_eq!(b.periods(), [received(T0, 0, 2)]);
    assert!(b.receive.receive_level_db().is_some());
    assert!(b.detailed_rows().iter().all(|r| !r.transmit_period));
    assert!(b.rows().iter().all(|r| !r.transmit_period));
}

// Factor: txMark=onAirWholePeriod
// Proves: TC-061-005-N
#[test]
fn transmit_period_is_not_decoded_and_its_rows_are_marked() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &cqs(2), 1));
    transmit_period(&mut b);
    b.feed(&period(Ft8, &cqs(3), 2));
    // So that the last rows of the period are finished.
    b.feed_silence(samples_of_ms(1000));

    assert_eq!(decoded(&b), [T0, T0 + 2 * P]);
    assert_eq!(
        b.periods(),
        [
            received(T0, 0, 2),
            transmitted(T0 + P, 2),
            received(T0 + 2 * P, 2, 5)
        ]
    );
    assert_eq!(b.sources(), 1, "the audio runs on and begins no new source");

    // A row is marked when its middle sample lies in the transmit period, and the last row of the
    // period before too, since it is finished on the air.
    let marked: Vec<u64> = (0..3 * PERIOD / ROW)
        .map(|n| n * ROW)
        .filter(|first| first + TRANSFORM > PERIOD && first + ROW / 2 < 2 * PERIOD)
        .map(|first| first as u64)
        .collect();
    let rows = b.detailed_rows().into_iter();
    let given: Vec<u64> = rows
        .filter(|r| r.transmit_period)
        .map(|r| r.first_sample)
        .collect();
    assert_eq!(given, marked);
    // When the spectrum row of second 14 is finished is left open.
    for row in b
        .rows()
        .iter()
        .filter(|r| r.first_sample / RATE as u64 != 14)
    {
        let second = row.first_sample / RATE as u64;
        assert_eq!(
            row.transmit_period,
            (15..30).contains(&second),
            "the row of second {second}"
        );
    }
    assert!(b.rows().len() > 30);
}

// Factor: txMark=onAirAfterFirstRun
// Proves: TC-061-005-N
#[test]
fn transmission_during_the_first_run_leaves_it_its_messages_and_stops_the_later_runs() {
    let mut b = Bench::at_t0(|_| ());
    let audio = period(Ft8, &cqs(3), 3);
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&audio[..samples_of_ms(12_000)]);
    b.assert_held();
    b.transmit();
    b.feed(&audio[samples_of_ms(12_000)..samples_of_ms(12_500)]);
    b.release();
    let written = b.messages().len() as u32;
    assert!(written > 1, "the run goes on: {:?}", b.texts());
    b.on_air(false);
    b.feed(&audio[samples_of_ms(12_500)..]);
    assert_eq!(b.pace.runs(), [(T0, Some(First))]);
    assert_eq!(b.messages().len() as u32, written, "they stay written");
    assert_eq!(b.periods(), [transmitted(T0, written)]);
}

// Factor: txMark=lastPeriodOnly
// Proves: TC-061-005-P
#[test]
fn period_after_the_transmission_is_decoded() {
    let mut b = Bench::at_t0(|_| ());
    transmit_period(&mut b);
    assert!(b.world.borrow().last_transmission_start_ms.is_some());
    b.feed(&period(Ft8, &cqs(2), 4));
    b.feed_silence(samples_of_ms(1200));
    assert_eq!(decoded(&b), [T0 + P]);
    assert_eq!(b.periods(), [transmitted(T0, 0), received(T0 + P, 0, 2)]);
    assert!(b.receive.receive_level_db().is_some());
}

// Factor: txMark=pcClockSetBackAfter
// Proves: TC-061-005-E
#[test]
fn period_with_the_start_of_a_transmit_period_is_decoded_after_the_shack_time_is_set_back() {
    let mut b = Bench::at_t0(|_| ());
    b.feed_silence(PERIOD);
    transmit_period(&mut b);
    b.feed_silence(samples_of_ms(5000));
    assert_eq!(b.shack_time_ms(), T0 + 35_000 + LATENCY_MS as i64);
    b.take();
    b.move_pc_clock(-30_000);
    b.feed_silence(samples_of_ms(10_000));
    b.feed(&period(Ft8, &cqs(2), 5));
    // The station has not transmitted in this T0 + P.
    let start = T0 + P;
    let runs: Vec<_> = b.pace.runs().into_iter().filter(|r| r.0 == start).collect();
    let all = [First, Second, Final].map(|run| (start, Some(run)));
    assert_eq!(runs, all);
    assert_eq!(b.periods().last(), Some(&received(start, 0, 2)));
    b.feed_silence(samples_of_ms(1000));
    assert!(b.detailed_rows().iter().all(|r| !r.transmit_period));
}

// Factor: txMark=onAirWholePeriod, the one block taken on the air is the one that sets the shack
// time back; from the requirement
// Proves: TC-061-005-E
#[test]
fn block_on_the_air_that_sets_the_shack_time_back_marks_the_period_it_begins() {
    let mut b = Bench::at_t0(|_| ());
    b.feed_silence(samples_of_ms(20_000));
    b.on_air(true);
    b.move_pc_clock(-30_000);
    b.feed_silence(BLOCK);
    assert_eq!(b.sources(), 2, "the shack time is set back");
    b.on_air(false);
    b.feed_silence(samples_of_ms(10_000));
    assert_eq!(
        b.periods(),
        [received(T0, 0, 0), transmitted(T0 - P, 0)],
        "the decoder runs made: {:?}",
        b.pace.runs()
    );
    assert_eq!(decoded(&b), [T0]);
}

// Factor: txMark=pcClockSetBackAfter, the station goes on the air after the move of the PC clock and
// leaves it before the first block with the new times; from the requirement
// Proves: TC-061-005-E
#[test]
fn blocks_with_the_old_times_taken_on_the_air_do_not_mark_the_period_after_the_set_back() {
    const MOVED_MS: i64 = -30_000;
    let mut b = Bench::at_t0(|_| ());
    b.feed_silence(2 * PERIOD + samples_of_ms(1000));
    let made_before = b.pace.runs().len();
    b.take();

    b.move_pc_clock(MOVED_MS);
    // This start lies in the period that is to come, and receive reads it before the set back.
    b.transmit();
    for _ in 0..3 {
        b.give_with_times_of(&[0.0; BLOCK], MOVED_MS);
    }
    b.on_air(false);
    assert_eq!(b.sources(), 0, "the shack time is not set back yet");
    b.feed_silence(BLOCK);
    assert_eq!(b.sources(), 1, "the shack time is set back");
    b.feed_silence(samples_of_ms(P - 1000));

    let all = [First, Second, Final].map(|run| (T0, Some(run)));
    assert_eq!(b.pace.runs()[made_before..], all);
    assert_eq!(b.periods(), [received(T0, 0, 0)]);
    let rows = b.detailed_rows().into_iter();
    let marks: Vec<bool> = rows
        .filter(|r| r.period_start_ms == T0)
        .map(|r| r.transmit_period)
        .collect();
    assert!(!marks.is_empty() && !marks.contains(&true), "{marks:?}");
}

// Factor: txMark=onAirWholePeriod, a transmission between two blocks; from the requirement
// Proves: TC-061-005-E
#[test]
fn transmission_no_block_sees_marks_its_period_by_its_start() {
    let mut b = Bench::at_t0(|_| ());
    b.feed_silence(samples_of_ms(5000));
    b.transmit();
    b.on_air(false);
    b.feed_silence(samples_of_ms(10_000));
    assert_eq!(b.pace.runs(), []);
    assert_eq!(b.periods(), [transmitted(T0, 0)]);
}

/// A period whose final decoder run is still in work when the next has begun; `on_air_at` and
/// `off_air_at` are moments between blocks, after T0. Gives both PeriodDecoded.
fn on_air_around_the_period_start(on_air_at: i64, off_air_at: i64) -> Vec<PeriodDecoded> {
    let mut b = Bench::at_t0(|_| ());
    let silence = vec![0.0; 2 * PERIOD];
    let mut given = 0;
    let mut feed_to = |b: &mut Bench, ms: i64| {
        b.feed(&silence[given..samples_of_ms(ms)]);
        given = samples_of_ms(ms);
    };
    b.pace.hold(hold(Final, Begun));
    feed_to(&mut b, on_air_at);
    b.on_air(true);
    feed_to(&mut b, off_air_at);
    b.on_air(false);
    b.assert_held();
    b.release();
    feed_to(&mut b, 2 * P);
    b.periods()
}

// Factor: txMark=onAirWholePeriod, the station goes on the air at the period start, before the
// last block of the period before is taken; from the requirement
// Factor: txMark=onAirWholePeriod, a Tune across the period start; from the requirement
// Proves: TC-061-005-E
#[test]
fn block_taken_on_the_air_marks_the_period_it_is_taken_in() {
    // The last block of the first period is taken 30 ms after the next has begun.
    let periods = on_air_around_the_period_start(14_900, 15_500);
    assert_eq!(periods, [received(T0, 0, 0), transmitted(T0 + P, 0)]);

    let periods = on_air_around_the_period_start(14_800, 15_500);
    let tuned = PeriodDecoded {
        complete: true,
        ..transmitted(T0, 0)
    };
    assert_eq!(periods, [tuned, transmitted(T0 + P, 0)]);
}

// Factor: txMark=onAirWholePeriod, a row of the period before is finished on the air; from the
// requirement
// Proves: TC-061-005-E
#[test]
fn row_finished_just_after_the_station_goes_on_the_air_is_marked() {
    let mut b = Bench::at_t0(|_| ());
    b.feed_silence(PERIOD);
    b.take();
    b.on_air(true);
    b.feed_silence(samples_of_ms(1000));
    let first = PERIOD - ROW;
    assert!(
        first + TRANSFORM > PERIOD,
        "it is finished after the period"
    );
    let rows = b.detailed_rows();
    let row = rows.iter().find(|r| r.first_sample == first as u64);
    let row = row.expect("the last row of the period before");
    assert_eq!((row.transmit_period, row.period_start_ms), (true, T0));
}

// Factor: txMark=onAirAfterFirstRun, and the station transmits in each later period; from the
// requirement
// Proves: TC-061-005-E
#[test]
fn latest_transmit_periods_are_remembered_and_older_ones_not() {
    for (later, remembered) in [(KEPT_PERIODS - 1, true), (KEPT_PERIODS, false)] {
        let mut b = Bench::at_t0(|_| ());
        let audio = period(Ft8, &[cq(0)], 6);
        b.pace.hold(hold(First, MessageGiven));
        b.feed(&audio[..samples_of_ms(12_000)]);
        b.assert_held();
        b.on_air(true);
        b.feed_silence(samples_of_ms(3000));
        b.feed_silence(later * PERIOD - BLOCK);
        b.take();
        // The end of a transmit period tells the shack time nothing. The decoding of the first
        // period is done only now.
        b.release();
        let told = !b.timings().is_empty();
        assert_eq!(told, !remembered, "{later} later transmit periods");
    }
}
