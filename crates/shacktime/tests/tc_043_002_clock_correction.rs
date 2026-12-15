//! TC-043-002 'The clock correction and the condition of the shack time', verifying CL-043-01 at
//! CaseLevel 1.
//!
//! Base run: one request to the stations heard, its difference within txBoundMs, alone in its
//! span, from the one station; a read before requestMaxAgeS have passed; the PC clock does not
//! step.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! a run it does not list.

mod common;

use common::*;
use wstx_shacktime::clock_correction_limits::*;
use wstx_shacktime::pc_reading_limits::BRACKET_MAX_MS;
use wstx_shacktime::ShackTimeCondition::{Coarse, Synchronized, Unsynchronized};
use wstx_shacktime::*;

/// Two of them in one span stay within maxSlewPerSpanMs.
const LITTLE: i64 = MAX_SLEW_PER_SPAN_MS * 2 / 5;
/// Two of them in one span are beyond maxSlewPerSpanMs.
const MUCH: i64 = MAX_SLEW_PER_SPAN_MS * 3 / 5;
/// A difference beyond txBoundMs, and beyond maxSlewPerSpanMs.
const OFF: i64 = TX_BOUND_MS * 3 / 2;
/// A coarse difference beyond maxSlewPerSpanMs and within maxStepRestartMs.
const RHYTHM_OFF: i64 = MAX_STEP_RESTART_MS * 4 / 5;
/// A step of the PC clock.
const STEP: i64 = 2 * MAX_STEP_MS;
/// A move of the PC clock that is no step; two of them are one.
const DRIFT: i64 = MAX_STEP_MS * 3 / 5;

const START: i64 = START_CORRECTION_MS;
const BOTH_WAYS: [i64; 2] = [1, -1];

/// What a row of a test does.
type Act = fn(&mut Bench);

// Proves: TC-043-002-P
#[test]
fn request_within_the_bound_is_subtracted_and_every_port_gives_the_new_time() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        bench.ask(way * LITTLE);
        bench.expect(START - way * LITTLE, Synchronized);
        bench.advance(AGE_MS / 2);
        bench.expect(START - way * LITTLE, Synchronized);
        assert_eq!(bench.told(), 0);
    }
}

// Factor: estimate=noEvidence
// Proves: TC-043-002-P
#[test]
fn shack_starts_with_the_start_correction_and_synchronized() {
    let mut bench = Bench::new();
    bench.expect(START, Synchronized);
    bench.advance(AGE_MS + 1);
    bench.expect(START, Synchronized);
    assert_eq!(bench.told(), 0);
}

// Factor: estimate=evidenceBeyondBound
// Proves: TC-043-002-P
#[test]
fn request_beyond_the_bound_moves_the_most_of_a_span_and_is_unsynchronized() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        bench.ask(way * OFF);
        bench.expect(START - way * MAX_SLEW_PER_SPAN_MS, Unsynchronized);
    }
}

// Factor: estimate at txBoundMs and one beyond, either way, from each condition; from the
// requirement
// Proves: TC-043-002-E
#[test]
fn request_exactly_at_the_bound_is_synchronized_and_one_ms_beyond_is_not() {
    let conditions: [(ShackTimeCondition, Act); 3] = [
        (Synchronized, |_| {}),
        (Unsynchronized, |bench| bench.ask(OFF)),
        (Coarse, |bench| bench.ask_coarse(RHYTHM_OFF)),
    ];
    for (before, reach) in conditions {
        for way in BOTH_WAYS {
            for (difference, after) in [
                (TX_BOUND_MS, Synchronized),
                (TX_BOUND_MS + 1, Unsynchronized),
            ] {
                let mut bench = Bench::new();
                reach(&mut bench);
                let condition = |b: &mut Bench| b.shack_time.read_time_condition().time_condition;
                assert_eq!(condition(&mut bench), before);
                bench.ask(way * difference);
                assert_eq!(
                    condition(&mut bench),
                    after,
                    "{before:?}, then {}",
                    way * difference
                );
            }
        }
    }
}

// Factor: perSpan=twoMoves
// Proves: TC-043-002-P
#[test]
fn two_moves_of_one_span_add_up_by_their_sizes_whatever_their_direction() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        bench.ask(way * MUCH);
        bench.advance(bench.ft8 / 2);
        bench.ask(-way * MUCH);
        let rest = MAX_SLEW_PER_SPAN_MS - MUCH;
        bench.expect(START - way * MUCH + way * rest, Synchronized);
    }
}

// Factor: perSpan=twoMoves, the second at the rest of maxSlewPerSpanMs and one beyond, then
// nothing left; from the requirement
// Proves: TC-043-002-E
#[test]
fn request_moves_at_most_the_rest_of_its_span_and_without_a_rest_still_decides_the_condition() {
    let rest = MAX_SLEW_PER_SPAN_MS - MUCH;
    for second in [rest, rest + 1] {
        let mut bench = Bench::new();
        bench.ask(MUCH);
        bench.ask(second);
        let full = START - MAX_SLEW_PER_SPAN_MS;
        bench.expect(full, Synchronized);
        bench.ask(-OFF);
        bench.expect(full, Unsynchronized);
        bench.ask(LITTLE);
        bench.expect(full, Synchronized);
    }
}

// Factor: perSpan=moveThenTakeUp, stepAfterEstimate=atNonzero
// Factor: perSpan=moveThenTakeUp, stepAfterEstimate=atNonzero, requestingStations=twoStations
// Proves: TC-043-002-P
#[test]
fn step_taken_up_between_two_moves_stays_out_of_the_total_all_stations_share() {
    for stations in [1, 2] {
        let mut bench = Bench::of_stations(stations);
        bench.ask(MUCH);
        bench.move_pc_clock(STEP);
        bench.expect(START - MUCH - STEP, Synchronized);
        assert_eq!(bench.told(), 1);
        bench.ask(MUCH);
        bench.expect(START - MAX_SLEW_PER_SPAN_MS - STEP, Synchronized);
        assert_eq!(bench.told(), 1);
    }
}

// Factor: perSpan=anotherSpan
// Proves: TC-043-002-P
#[test]
fn two_requests_on_ft4_in_two_of_its_spans_each_move_whole() {
    let mut bench = Bench::new();
    bench.ask_on_ft4(MUCH);
    bench.advance(ft4_period_ms());
    bench.ask_on_ft4(MUCH);
    bench.expect(START - 2 * MUCH, Synchronized);
}

// Factor: perSpan=anotherSpan, each side of the border of a span on FT8; from the requirement
// Proves: TC-043-002-E
#[test]
fn span_ends_at_the_whole_period_on_the_pc_clock_not_on_the_shack_time() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        let border = bench.span_start + bench.ft8;
        bench.ask(way * MUCH);
        bench.advance_to(border - 1);
        bench.ask(way * MUCH);
        let full = START - way * MAX_SLEW_PER_SPAN_MS;
        bench.expect(full, Synchronized);
        bench.advance_to(border);
        bench.ask(way * MUCH);
        bench.expect(full - way * MUCH, Synchronized);
    }
}

// Factor: perSpan=anotherSpan, on another period length; from the requirement
// Proves: TC-043-002-E
#[test]
fn total_is_kept_for_the_last_span_that_moved_whatever_its_period_length() {
    let mut bench = Bench::new();
    bench.ask(MAX_SLEW_PER_SPAN_MS);
    let full = START - MAX_SLEW_PER_SPAN_MS;
    // A request that moves nothing leaves the total with the span that moved last.
    bench.ask_on_ft4(0);
    bench.ask(LITTLE);
    bench.expect(full, Synchronized);
    bench.ask_on_ft4(LITTLE);
    bench.expect(full - LITTLE, Synchronized);
    bench.ask(LITTLE);
    bench.expect(full - 2 * LITTLE, Synchronized);
}

// Factor: perSpan=anotherSpan, an earlier one after a step back; from the requirement
// Proves: TC-043-002-E
#[test]
fn request_in_an_earlier_span_after_a_step_back_has_the_whole_total_again() {
    let mut bench = Bench::new();
    bench.ask(MAX_SLEW_PER_SPAN_MS);
    bench.advance(bench.ft8);
    bench.ask(LITTLE);
    bench.move_pc_clock(-bench.ft8);
    bench.expect(0, Synchronized);
    assert_eq!(bench.told(), 1);
    bench.ask(MAX_SLEW_PER_SPAN_MS);
    bench.expect(-MAX_SLEW_PER_SPAN_MS, Synchronized);
}

// Factor: estimate=evidenceBeyondBound, afterEstimate=noneBeyondMaxAge
// Proves: TC-043-002-E
#[test]
fn request_beyond_the_bound_counts_until_its_age_on_the_monotonic_time() {
    // The PC clock drifts meanwhile, so that its time of day shows another age.
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        bench.ask(OFF);
        bench.advance(AGE_MS);
        bench.move_pc_clock(way * DRIFT);
        bench.expect(START - MAX_SLEW_PER_SPAN_MS, Unsynchronized);
        bench.advance(1);
        bench.expect(START - MAX_SLEW_PER_SPAN_MS, Synchronized);
        assert_eq!(bench.told(), 0);
    }
}

// Factor: estimate=evidenceBeyondBound, afterEstimate=nextOff
// Proves: TC-043-002-P
#[test]
fn age_counts_from_the_latest_request_beyond_the_bound() {
    let mut bench = Bench::new();
    bench.ask(OFF);
    bench.advance(bench.ft8);
    bench.ask(OFF);
    bench.advance(AGE_MS - bench.ft8 + 1);
    bench.expect(START - 2 * MAX_SLEW_PER_SPAN_MS, Unsynchronized);
}

// Factor: afterEstimate=nextOff
// Factor: afterEstimate=nextOff, requestingStations=twoStations; from the requirement
// Proves: TC-043-002-P
#[test]
fn request_beyond_the_bound_after_an_agreeing_one_is_unsynchronized() {
    for stations in [1, 2] {
        let mut bench = Bench::of_stations(stations);
        bench.ask(LITTLE);
        bench.advance(bench.ft8);
        bench.ask(OFF);
        bench.advance(AGE_MS - bench.ft8 + 1);
        bench.expect(START - LITTLE - MAX_SLEW_PER_SPAN_MS, Unsynchronized);
    }
}

// Factor: estimate=evidenceBeyondBound, afterEstimate=nextAgreeing
// Factor: estimate=evidenceBeyondBound, afterEstimate=nextAgreeing,
// requestingStations=twoStations
// Proves: TC-043-002-P
#[test]
fn agreeing_request_after_one_beyond_the_bound_is_synchronized_at_once() {
    for stations in [1, 2] {
        let mut bench = Bench::of_stations(stations);
        bench.ask(OFF);
        bench.advance(bench.ft8);
        bench.ask(LITTLE);
        bench.expect(START - MAX_SLEW_PER_SPAN_MS - LITTLE, Synchronized);
    }
}

// Factor: estimate=noEvidence, stepAfterEstimate=atZero
// Proves: TC-043-002-P
#[test]
fn step_at_a_correction_of_zero_leaves_it_at_zero_and_is_told() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        bench.expect(0, Synchronized);
        bench.move_pc_clock(way * STEP);
        bench.expect(0, Synchronized);
        assert_eq!(bench.told(), 1);
    }
}

// Factor: estimate=evidenceBeyondBound, stepAfterEstimate=atNonzero
// Proves: TC-043-002-P
#[test]
fn step_is_taken_out_of_the_correction_told_once_and_ends_unsynchronized() {
    for way in BOTH_WAYS {
        for step in [STEP, -STEP] {
            let mut bench = Bench::new();
            bench.ask(way * OFF);
            let moved = START - way * MAX_SLEW_PER_SPAN_MS;
            bench.expect(moved, Unsynchronized);
            bench.move_pc_clock(step);
            bench.expect(moved - step, Synchronized);
            assert_eq!(bench.told(), 1);
        }
    }
}

// Factor: estimate=evidenceBeyondBound, stepAfterEstimate=atNonzero, the read at each port; from
// the requirement
// Proves: TC-043-002-E
#[test]
fn read_at_whichever_port_takes_the_step_up_before_it_answers() {
    let correction = START - MAX_SLEW_PER_SPAN_MS - STEP;
    // Each read gives the time less the PC clock's time of day, and the condition where the port
    // has one.
    type Read = fn(&mut ShackTime) -> (i64, Option<ShackTimeCondition>);
    let ports: [(&str, Read, i64, bool); 5] = [
        (
            "shackTimePort",
            |s| (s.read_shack_time().0, None),
            correction,
            false,
        ),
        (
            "receiveShackTimePort",
            |s| {
                let v = s.read_receive_shack_time();
                (v.current_time.0, Some(v.time_condition))
            },
            correction,
            true,
        ),
        (
            "sliceTwinTimePort",
            |s| (s.read_slice_twin_time().time_of_day.0, None),
            0,
            false,
        ),
        (
            "timeConditionPort",
            |s| {
                let v = s.read_time_condition();
                (v.current_time.0, Some(v.time_condition))
            },
            correction,
            true,
        ),
        (
            "txBeginPort",
            |s| {
                let v = s.read_tx_begin();
                (v.current_time.0, Some(v.time_condition))
            },
            correction,
            true,
        ),
    ];
    for (port, read, ahead, has_condition) in ports {
        let mut bench = Bench::new();
        bench.ask(OFF);
        bench.move_pc_clock(STEP);
        let time = bench.time_of_day() + ahead;
        let condition = has_condition.then_some(Synchronized);
        assert_eq!(read(&mut bench.shack_time), (time, condition), "{port}");
        assert_eq!(bench.told(), 1, "{port}");
    }
}

// Factor: stepAfterEstimate=atNonzero, a move of maxStepMs and one beyond; from the requirement
// Proves: TC-043-002-E
#[test]
fn move_of_exactly_the_most_is_no_step_and_one_ms_more_is() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        bench.ask(LITTLE);
        bench.move_pc_clock(way * MAX_STEP_MS);
        bench.expect(START - LITTLE, Synchronized);
        assert_eq!(bench.told(), 0);
        bench.move_pc_clock(way);
        bench.expect(START - LITTLE - way * (MAX_STEP_MS + 1), Synchronized);
        assert_eq!(bench.told(), 1);
    }
}

// Factor: stepAfterEstimate=beyondRestart
// Proves: TC-043-002-P
#[test]
fn step_that_takes_the_correction_beyond_the_restart_sets_it_to_zero() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        bench.ask(way * LITTLE);
        // The step itself is within maxStepRestartMs.
        bench.move_pc_clock(way * (MAX_STEP_RESTART_MS - LITTLE / 2));
        bench.expect(0, Synchronized);
        assert_eq!(bench.told(), 1);
    }
}

// Factor: stepAfterEstimate=beyondRestart, a correction left at maxStepRestartMs and one beyond;
// from the requirement
// Proves: TC-043-002-E
#[test]
fn correction_left_exactly_at_the_restart_limit_is_kept_and_one_ms_beyond_is_not() {
    for way in BOTH_WAYS {
        let moved = START - way * LITTLE;
        for limit in [MAX_STEP_RESTART_MS, -MAX_STEP_RESTART_MS] {
            for (left, correction) in [(limit, limit), (limit + limit.signum(), 0)] {
                let mut bench = Bench::new();
                bench.ask(way * LITTLE);
                bench.move_pc_clock(moved - left);
                bench.expect(correction, Synchronized);
                assert_eq!(bench.told(), 1, "{moved} to {left}");
            }
        }
    }
}

// Factor: stepAfterEstimate=gradual
// Proves: TC-043-002-P
#[test]
fn drift_adds_up_to_a_step_since_the_latest_request_not_since_a_read() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        bench.expect(START, Synchronized);
        bench.move_pc_clock(way * DRIFT);
        bench.ask(LITTLE);
        bench.move_pc_clock(way * DRIFT);
        bench.expect(START - LITTLE, Synchronized);
        assert_eq!(bench.told(), 0);
        bench.move_pc_clock(way * DRIFT);
        bench.expect(START - LITTLE - way * 2 * DRIFT, Synchronized);
        assert_eq!(bench.told(), 1);
    }
}

// Factor: estimate=noEvidence, coarseRequest=onlyCoarse, stepAfterEstimate=gradual; from the
// requirement
// Proves: TC-043-002-E
#[test]
fn drift_adds_up_to_a_step_since_a_coarse_request_taken() {
    let mut bench = Bench::new();
    bench.expect(START, Synchronized);
    bench.move_pc_clock(DRIFT);
    bench.ask_coarse(RHYTHM_OFF);
    bench.move_pc_clock(DRIFT);
    bench.expect(START - RHYTHM_OFF, Coarse);
    assert_eq!(bench.told(), 0);
    bench.move_pc_clock(DRIFT);
    bench.expect(START - RHYTHM_OFF - 2 * DRIFT, Coarse);
    assert_eq!(bench.told(), 1);
}

// Factor: estimate=evidenceBeyondBound, stepAfterEstimate=atNonzero, takeUp=atRequest
// Proves: TC-043-002-P
#[test]
fn request_that_notices_a_step_takes_it_up_and_is_dropped() {
    let mut bench = Bench::new();
    bench.ask(OFF);
    bench.advance(bench.ft8);
    bench.move_pc_clock(STEP);
    bench.ask(OFF);
    assert_eq!(bench.told(), 1);
    let stepped = START - MAX_SLEW_PER_SPAN_MS - STEP;
    bench.expect(stepped, Synchronized);
    // The next one of the same span is taken, with the whole total.
    bench.ask(OFF);
    bench.expect(stepped - MAX_SLEW_PER_SPAN_MS, Unsynchronized);
    assert_eq!(bench.told(), 1);
}

// Factor: estimate=noEvidence, stepAfterEstimate=atZero, takeUp=atRequest, the request coarse or
// not; from the requirement
// Proves: TC-043-002-N
#[test]
fn dropped_first_request_is_no_evidence_and_makes_nothing_coarse() {
    let requests: [Act; 2] = [|b| b.ask(OFF), |b| b.ask_coarse(RHYTHM_OFF)];
    for request in requests {
        let mut bench = Bench::new();
        bench.expect(0, Synchronized);
        bench.move_pc_clock(STEP);
        request(&mut bench);
        assert_eq!(bench.told(), 1);
        bench.expect(0, Synchronized);
        bench.ask_coarse(RHYTHM_OFF);
        bench.expect(-RHYTHM_OFF, Coarse);
    }
}

// Factor: estimate=noEvidence, coarseRequest=onlyCoarse, stepAfterEstimate=atNonzero,
// takeUp=atRequest, the request not coarse; from the requirement
// Proves: TC-043-002-N
#[test]
fn dropped_request_does_not_end_coarse() {
    let mut bench = Bench::new();
    bench.ask_coarse(RHYTHM_OFF);
    bench.move_pc_clock(STEP);
    bench.ask(LITTLE);
    bench.expect(START - RHYTHM_OFF - STEP, Coarse);
    assert_eq!(bench.told(), 1);
}

// Factor: estimate=noEvidence, coarseRequest=onlyCoarse
// Proves: TC-043-002-P
#[test]
fn each_coarse_request_is_subtracted_whole_and_leaves_the_time_coarse() {
    for way in BOTH_WAYS {
        let mut bench = Bench::new();
        // Half a period, the farthest a rhythm can be off, is beyond maxStepRestartMs too.
        let half = bench.ft8 / 2;
        bench.ask_coarse(way * half);
        bench.expect(START - way * half, Coarse);
        bench.ask_coarse(-way * RHYTHM_OFF);
        bench.expect(START - way * half + way * RHYTHM_OFF, Coarse);
    }
}

// Factor: estimate=noEvidence, coarseRequest=onlyCoarse, stepAfterEstimate=atNonzero
// Proves: TC-043-002-P
#[test]
fn coarse_time_stays_coarse_through_a_step() {
    let mut bench = Bench::new();
    bench.ask_coarse(RHYTHM_OFF);
    bench.ask_coarse(-2 * RHYTHM_OFF);
    bench.move_pc_clock(STEP);
    bench.expect(START + RHYTHM_OFF - STEP, Coarse);
    assert_eq!(bench.told(), 1);
}

// Factor: estimate=noEvidence, coarseRequest=onlyCoarse, stepAfterEstimate=beyondRestart,
// requestingStations=twoStations; from the requirement
// Proves: TC-043-002-E
#[test]
fn coarse_time_whose_correction_a_step_sets_to_zero_stays_coarse() {
    let mut bench = Bench::of_stations(2);
    bench.ask_coarse(RHYTHM_OFF);
    bench.move_pc_clock(MAX_STEP_RESTART_MS);
    bench.expect(0, Coarse);
    assert_eq!(bench.told(), 1);
}

// Factor: estimate=noEvidence, coarseRequest=onlyCoarse, afterEstimate=noneBeyondMaxAge
// Proves: TC-043-002-P
#[test]
fn coarse_time_stays_coarse_whatever_the_age_of_its_request() {
    let mut bench = Bench::new();
    bench.ask_coarse(RHYTHM_OFF);
    bench.ask_coarse(RHYTHM_OFF);
    bench.advance(AGE_MS + 1);
    bench.expect(START - 2 * RHYTHM_OFF, Coarse);
}

// Factor: coarseRequest=coarseThenAgreeing
// Factor: coarseRequest=coarseThenAgreeing, requestingStations=twoStations
// Proves: TC-043-002-P
#[test]
fn agreeing_request_of_any_station_ends_coarse_synchronized() {
    for stations in [1, 2] {
        let mut bench = Bench::of_stations(stations);
        bench.ask_coarse(RHYTHM_OFF);
        bench.ask(LITTLE);
        bench.expect(START - RHYTHM_OFF - LITTLE, Synchronized);
    }
}

// Factor: estimate=evidenceBeyondBound, coarseRequest=coarseThenOff
// Proves: TC-043-002-P
#[test]
fn request_beyond_the_bound_ends_coarse_unsynchronized_with_the_whole_total_of_the_span() {
    let mut bench = Bench::new();
    bench.ask_coarse(RHYTHM_OFF);
    bench.ask(OFF);
    let moved = START - RHYTHM_OFF - MAX_SLEW_PER_SPAN_MS;
    bench.expect(moved, Unsynchronized);
    // The time is coarse no more: the age ends it.
    bench.advance(AGE_MS + 1);
    bench.expect(moved, Synchronized);
}

// Factor: coarseRequest after the estimate, for each way the estimate went on; from the
// requirement
// Proves: TC-043-002-N
#[test]
fn coarse_request_after_evidence_is_not_taken() {
    let full = START - MAX_SLEW_PER_SPAN_MS;
    let rows: [(&str, Act, i64, ShackTimeCondition); 5] = [
        ("within", |b| b.ask(LITTLE), START - LITTLE, Synchronized),
        ("no difference", |b| b.ask(0), START, Synchronized),
        ("beyond", |b| b.ask(OFF), full, Unsynchronized),
        (
            "beyond its age",
            |b| {
                b.ask(OFF);
                b.advance(AGE_MS + 1);
            },
            full,
            Synchronized,
        ),
        (
            "a step noticed",
            |b| {
                b.ask(OFF);
                b.move_pc_clock(STEP);
                b.shack_time.read_shack_time();
            },
            full - STEP,
            Synchronized,
        ),
    ];
    for (row, reach, correction, condition) in rows {
        let mut bench = Bench::new();
        reach(&mut bench);
        bench.ask_coarse(RHYTHM_OFF);
        let v = bench.shack_time.read_time_condition();
        assert_eq!(
            (v.clock_correction.0, v.time_condition),
            (correction, condition),
            "{row}"
        );
    }
}

// Factor: coarseRequest after the estimate, then the age and the drift since the estimate; from
// the requirement
// Proves: TC-043-002-N
#[test]
fn coarse_request_not_taken_starts_neither_the_age_nor_the_measuring_of_a_step_anew() {
    let mut bench = Bench::new();
    bench.ask(OFF);
    bench.advance(AGE_MS / 2);
    bench.ask_coarse(RHYTHM_OFF);
    bench.advance(AGE_MS - AGE_MS / 2 + 1);
    bench.expect(START - MAX_SLEW_PER_SPAN_MS, Synchronized);

    let mut bench = Bench::new();
    bench.ask(LITTLE);
    bench.move_pc_clock(DRIFT);
    bench.ask_coarse(RHYTHM_OFF);
    assert_eq!(bench.told(), 0);
    bench.move_pc_clock(DRIFT);
    bench.expect(START - LITTLE - 2 * DRIFT, Synchronized);
    assert_eq!(bench.told(), 1);
}

// Factor: every read and request of a run, its readings counted; from the requirement
// Proves: TC-043-002-P
#[test]
fn each_read_and_each_request_makes_one_reading() {
    let calls: [(&str, Act); 9] = [
        ("shackTimePort", |b| {
            b.shack_time.read_shack_time();
        }),
        ("receiveShackTimePort", |b| {
            b.shack_time.read_receive_shack_time();
        }),
        ("sliceTwinTimePort", |b| {
            b.shack_time.read_slice_twin_time();
        }),
        ("timeConditionPort", |b| {
            b.shack_time.read_time_condition();
        }),
        ("txBeginPort", |b| {
            b.shack_time.read_tx_begin();
        }),
        ("a coarse request", |b| b.ask_coarse(RHYTHM_OFF)),
        ("a request", |b| b.ask(LITTLE)),
        ("a coarse request not taken", |b| b.ask_coarse(RHYTHM_OFF)),
        ("a request dropped", |b| {
            b.move_pc_clock(STEP);
            b.ask(LITTLE);
        }),
    ];
    let mut bench = Bench::new();
    for (n, (call, run)) in (1..).zip(calls) {
        run(&mut bench);
        assert_eq!(bench.pc.borrow().readings, n, "{call}");
    }
    assert_eq!(bench.told(), 1);
}

// Factor: estimate=evidenceBeyondBound, stepAfterEstimate=atNonzero, the reading after the step
// failed; from the requirement
// Proves: TC-043-002-N
#[test]
fn failed_reading_is_carried_on_from_the_last_good_one_and_notices_no_step() {
    let mut bench = Bench::new();
    bench.ask(OFF);
    let moved = START - MAX_SLEW_PER_SPAN_MS;
    bench.move_pc_clock(STEP);
    bench.readings_fail();
    for _ in 0..2 {
        bench.advance(500);
        bench.expect_at(bench.time_of_day() - STEP, moved, Unsynchronized);
    }
    assert_eq!(bench.told(), 0);
    bench.readings_go_well();
    bench.expect(moved - STEP, Synchronized);
    assert_eq!(bench.told(), 1);
}

// Factor: estimate=noEvidence, a reading of bracketMaxMs and one beyond; from the requirement
// Proves: TC-043-002-E
#[test]
fn reading_of_exactly_the_bracket_is_good_and_one_ms_longer_fails() {
    let mut bench = Bench::new();
    bench.expect(START, Synchronized);
    bench.move_pc_clock(DRIFT);
    bench.readings_take(BRACKET_MAX_MS);
    bench.expect(START, Synchronized);
    bench.move_pc_clock(-DRIFT);
    bench.readings_take(BRACKET_MAX_MS + 1);
    bench.expect_at(bench.time_of_day() + DRIFT, START, Synchronized);
}

// Factor: estimate=evidenceBeyondBound, afterEstimate=noneBeyondMaxAge, every reading after the
// estimate failed; from the requirement
// Proves: TC-043-002-E
#[test]
fn age_passes_at_a_failed_reading_too() {
    let mut bench = Bench::new();
    bench.ask(OFF);
    bench.readings_fail();
    bench.advance(AGE_MS);
    bench.expect(START - MAX_SLEW_PER_SPAN_MS, Unsynchronized);
    bench.advance(1);
    bench.expect(START - MAX_SLEW_PER_SPAN_MS, Synchronized);
}

// Factor: no reading good since the shack's start, then the first good one; from the requirement
// Proves: TC-043-002-N
#[test]
fn failed_readings_before_any_good_one_give_their_own_time_and_measure_no_step() {
    let mut bench = Bench::new();
    bench.readings_fail();
    bench.expect(START, Synchronized);
    bench.move_pc_clock(STEP);
    bench.expect(START, Synchronized);
    bench.ask(LITTLE);
    bench.move_pc_clock(STEP);
    bench.expect(START - LITTLE, Synchronized);
    // The first good reading stands for the shack's start and for the request.
    bench.move_pc_clock(STEP);
    bench.readings_go_well();
    bench.expect(START - LITTLE, Synchronized);
    assert_eq!(bench.told(), 0);
    bench.move_pc_clock(STEP);
    bench.expect(START - LITTLE - STEP, Synchronized);
    assert_eq!(bench.told(), 1);
}

// Factor: perSpan=twoMoves, stepAfterEstimate=atNonzero, the second request's reading failed;
// from the requirement
// Proves: TC-043-002-N
#[test]
fn request_whose_reading_fails_is_taken_in_the_span_of_its_carried_time() {
    let mut bench = Bench::new();
    let border = bench.span_start + bench.ft8;
    bench.advance_to(border - STEP / 2);
    bench.ask(MUCH);
    // The PC clock steps into the next span; the carried time stays in this one.
    bench.move_pc_clock(STEP);
    bench.readings_fail();
    bench.ask(OFF);
    let full = START - MAX_SLEW_PER_SPAN_MS;
    bench.expect_at(bench.time_of_day() - STEP, full, Unsynchronized);
    assert_eq!(bench.told(), 0);
    // The request stands for the last good reading, before the step.
    bench.readings_go_well();
    bench.expect(full - STEP, Synchronized);
    assert_eq!(bench.told(), 1);
}
