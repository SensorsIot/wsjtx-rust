//! TC-043-002 'The clock correction and the condition of the shack time', verifying CL-043-01 at
//! CaseLevel 1.
//!
//! Base run: station A asks once for a positive clock correction, no BandTiming comes and the PC
//! clock is not moved.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! a run it does not list.

mod common;

use common::*;
use wsjt_rust_shacktime::ShackTimeCondition::{Synchronized, Unsynchronized};
use wsjt_rust_shacktime::StationLetter::{A, B, C};
use wsjt_rust_shacktime::TimingEvidence::{NoEvidence, RhythmOff, StationDecoded};
use wsjt_rust_shacktime::*;

/// The clock correction asked for, and another one.
const ASKED: i64 = 730;
const ANOTHER: i64 = -2140;

// Proves: TC-043-002-P
#[test]
fn request_is_taken_whole_and_every_port_gives_the_new_time() {
    let mut bench = Bench::new();
    bench.ask(A, ASKED);
    bench.expect("asked", ASKED, Synchronized);
}

// Factor: requestsMade=noRequest
// Proves: TC-043-002-P
#[test]
fn shack_starts_with_the_pc_clocks_time_and_synchronized() {
    Bench::new().expect("start", 0, Synchronized);
}

// Factor: correctionSign=negative
// Proves: TC-043-002-P
#[test]
fn negative_correction_sets_the_shack_time_behind_the_pc_clock() {
    let mut bench = Bench::new();
    bench.ask(A, -ASKED);
    bench.expect("asked", -ASKED, Synchronized);
}

// Factor: requestsMade=sameValueTwice
// Factor: requestsMade=anotherValueNext
// Factor: requestsMade=anotherValueNext, the second asks for 0 again; from the requirement
// Proves: TC-043-002-P
#[test]
fn second_request_takes_the_place_of_the_first_and_is_not_added() {
    for second in [ASKED, ANOTHER, 0] {
        let mut bench = Bench::new();
        bench.ask(A, ASKED);
        bench.ask(B, second);
        bench.expect("asked twice", second, Synchronized);
    }
}

/// The BandTimings of a run in their order, and the condition before and after the request.
type TimingRow = (
    &'static str,
    &'static [(StationLetter, TimingEvidence)],
    ShackTimeCondition,
);

// Factor: timingTold=decodedAtStart
// Factor: timingTold=bothDecoded
// Factor: timingTold=off
// Factor: timingTold=offTwice
// Factor: timingTold=offThenNoEvidence
// Factor: timingTold=offThenDecoded
// Proves: TC-043-002-P
#[test]
fn band_timing_decides_the_condition_and_the_request_leaves_it() {
    let rows: [TimingRow; 6] = [
        ("decodedAtStart", &[(A, StationDecoded)], Synchronized),
        (
            "bothDecoded",
            &[(A, StationDecoded), (B, StationDecoded)],
            Synchronized,
        ),
        ("off", &[(A, RhythmOff)], Unsynchronized),
        (
            "offTwice",
            &[(A, RhythmOff), (A, RhythmOff)],
            Unsynchronized,
        ),
        (
            "offThenNoEvidence",
            &[(A, RhythmOff), (A, NoEvidence)],
            Unsynchronized,
        ),
        (
            "offThenDecoded",
            &[(A, RhythmOff), (A, StationDecoded)],
            Synchronized,
        ),
    ];
    for (row, timings, condition) in rows {
        let mut bench = Bench::new();
        for (station, evidence) in timings {
            bench.tell(*station, *evidence);
        }
        bench.expect(row, 0, condition);
        bench.ask(A, ASKED);
        bench.expect(row, ASKED, condition);
    }
}

// Factor: timingTold=offThenSilence
// Proves: TC-043-002-P
#[test]
fn silence_after_a_rhythm_that_was_off_leaves_the_time_unsynchronized() {
    let mut bench = Bench::new();
    bench.tell(A, RhythmOff);
    bench.move_pc_clock(HOUR_MS);
    bench.expect("an hour later", 0, Unsynchronized);
    bench.ask(A, ASKED);
    bench.expect("asked", ASKED, Unsynchronized);
}

// Factor: timingTold=offThenOtherDecoded
// Factor: timingTold=decodedThenOtherOff
// Factor: timingTold=decodedThenOtherOff, the station that asks has told nothing; from the
// requirement
// Proves: TC-043-002-N
#[test]
fn request_of_a_station_without_a_decoded_one_is_not_taken_while_another_has_one() {
    type Row = (
        &'static str,
        &'static [(StationLetter, TimingEvidence)],
        StationLetter,
    );
    let rows: [Row; 3] = [
        (
            "offThenOtherDecoded",
            &[(A, RhythmOff), (B, StationDecoded)],
            A,
        ),
        (
            "decodedThenOtherOff",
            &[(A, StationDecoded), (B, RhythmOff)],
            B,
        ),
        ("toldNothing", &[(A, StationDecoded)], B),
    ];
    for (row, timings, asks) in rows {
        let mut bench = Bench::new();
        for (station, evidence) in timings {
            bench.tell(*station, *evidence);
        }
        bench.expect(row, 0, Synchronized);
        bench.ask(asks, ASKED);
        bench.expect(row, 0, Synchronized);
    }
}

// Factor: timingTold=offThenRequest
// Proves: TC-043-002-P
#[test]
fn rhythm_that_was_off_before_a_request_taken_counts_no_more() {
    let mut bench = Bench::new();
    bench.tell(A, RhythmOff);
    bench.ask(A, ASKED);
    bench.expect("asked", ASKED, Unsynchronized);
    bench.tell(B, StationDecoded);
    bench.expect("B decoded", ASKED, Synchronized);
    bench.tell(B, NoEvidence);
    bench.expect("B without evidence", ASKED, Synchronized);
}

// Factor: timingTold=offThenRequest, a second station's rhythm off too; from the requirement
// Proves: TC-043-002-E
#[test]
fn request_taken_ends_the_rhythm_off_of_every_station() {
    let mut bench = Bench::new();
    bench.tell(A, RhythmOff);
    bench.tell(C, RhythmOff);
    bench.ask(A, ASKED);
    bench.tell(B, StationDecoded);
    bench.tell(B, NoEvidence);
    bench.expect("B without evidence", ASKED, Synchronized);
}

// Factor: timingTold=decodedGivesWay
// Proves: TC-043-002-P
#[test]
fn rhythm_off_kept_of_one_station_counts_once_the_others_decoded_one_gives_way() {
    let mut bench = Bench::new();
    bench.tell(A, StationDecoded);
    bench.tell(B, RhythmOff);
    bench.tell(A, NoEvidence);
    bench.expect("A without evidence", 0, Unsynchronized);
    bench.ask(B, ASKED);
    bench.expect("B asked", ASKED, Unsynchronized);
}

// Factor: timingTold=decodedGivesWay, the request of B before A gives way; from the requirement
// Proves: TC-043-002-N
#[test]
fn request_not_taken_leaves_the_rhythm_off_that_is_kept() {
    let mut bench = Bench::new();
    bench.tell(A, StationDecoded);
    bench.tell(B, RhythmOff);
    bench.ask(B, ASKED);
    bench.tell(A, NoEvidence);
    bench.expect("A without evidence", 0, Unsynchronized);
}

// Factor: pcClockMove=movedAhead
// Factor: timingTold=off, pcClockMove=movedBack
// Proves: TC-043-002-P
#[test]
fn moved_pc_clock_moves_the_shack_time_and_leaves_correction_and_condition() {
    for (off, move_ms, condition) in [
        (false, HOUR_MS, Synchronized),
        (true, -HOUR_MS, Unsynchronized),
    ] {
        let mut bench = Bench::new();
        if off {
            bench.tell(A, RhythmOff);
        }
        bench.ask(A, ASKED);
        bench.expect("before", ASKED, condition);
        bench.move_pc_clock(move_ms);
        bench.expect("moved", ASKED, condition);
    }
}
