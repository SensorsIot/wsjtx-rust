//! TC-039-010 "The quietest free Tx offset chosen". Base run: Auto calls a station clear of the Tx
//! offset in FT8; of the candidates free of decoded stations and below the upper edge one is the
//! quietest.
//!
//! Between the lower edges of two signals the clearance and one signal must lie: 100 Hz in FT8,
//! 140 Hz in FT4. The levels named are dB; every other offset is at LOUD_DB.

use wsjt_rust_qso::TxChoice;
use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::{AutoKeys, OperatingMode};

use crate::bench::*;

/// The free slots whose every offset is free, with these quieter ones.
fn all_free(quieter: &[(i64, i32)]) -> FreeSlotStatus {
    free_slots(490, 2650, quieter)
}

/// The same, with a decoded station where `decoded` says.
fn with_decoded(quieter: &[(i64, i32)], decoded: impl Fn(i64) -> bool) -> FreeSlotStatus {
    let mut free = all_free(quieter);
    for offset in &mut free.grid_offsets {
        offset.decoded = decoded(offset.tx_offset_hz);
    }
    free
}

fn start(mode: OperatingMode, tx: i64, free: Option<FreeSlotStatus>, keys: AutoKeys) -> Bench {
    let shack = |s: &mut shack::Start| {
        s.values.mode = mode;
        s.values.tx_offset_hz = tx as f64;
        s.values.free_slots = free;
    };
    Bench::with(keys, shack, |_| {}, |_| {})
}

/// Auto at this Tx offset calls HIS, heard at `his`: it chooses this offset with this level, and
/// asks for it before the CallStation unless it is the one that was set.
#[track_caller]
fn chosen(
    (mode, tx, his): (OperatingMode, i64, f64),
    free: Option<FreeSlotStatus>,
    (tx_offset_hz, level_db): (i64, Option<i32>),
) {
    let mut b = start(mode, tx, free, keys());
    b.list(vec![cq(HIS).at(his)]);
    let mut expected = vec![called(HIS)];
    if tx_offset_hz != tx {
        expected.insert(0, Asked::TxOffset(tx_offset_hz as f64));
    }
    assert_eq!(b.asked(), expected);
    let choice = TxChoice {
        tx_offset_hz,
        level_db,
    };
    assert_eq!(b.auto.tx_choice(), Some(choice));
}

// Proves: TC-039-010-P
#[test]
fn the_quietest_free_offset_clear_of_him_is_asked_for_before_the_call() {
    // 490 is below the lowest candidate, 1330 within the clearance of 1234, 2000 decoded.
    let quieter = [
        (490, 1),
        (2000, 1),
        (1330, 2),
        (1900, 3),
        (1340, 4),
        (2100, 5),
    ];
    let free = with_decoded(&quieter, |hz| hz == 2000);
    chosen((Ft8, TX, HZ), Some(free), (1900, Some(3)));
}

// Factor: trigger=forStartCQ
// Proves: TC-039-010-P
#[test]
fn for_a_cq_the_quietest_free_offset_is_asked_for_before_the_start() {
    let free = all_free(&[(490, 1), (1330, 2), (1900, 3)]);
    let mut b = start(Ft8, TX, Some(free), cq_keys());
    b.list(vec![cq(HIS).unranked()]);
    b.list(vec![cq(HIS).unranked()]);
    assert_eq!(b.asked(), [Asked::TxOffset(1330.0), Asked::StartCq]);
    let choice = TxChoice {
        tx_offset_hz: 1330,
        level_db: Some(2),
    };
    assert_eq!(b.auto.tx_choice(), Some(choice));
}

/// Auto moves the Tx offset at each unanswered call, and has called HIS from TX, the quietest.
fn before_a_move(low: i64, high: i64) -> Bench {
    let moving = AutoKeys {
        move_every_no_reports: 1,
        ..keys()
    };
    let mut b = start(Ft8, TX, Some(free_slots(low, high, &[(TX, 0)])), moving);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    b
}

// Factor: trigger=forMove
// Proves: TC-039-010-P
#[test]
fn a_move_goes_to_the_quietest_that_does_not_overlap_the_current_one() {
    let mut b = before_a_move(490, 2650);
    b.set_free_slots(all_free(&[(TX, 0), (1660, 1), (1740, 1), (1750, 2)]));
    assert_eq!(b.asked(), [], "a change of the free slots does nothing");
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::TxOffset(1750.0)]);
    b.set_free_slots(all_free(&[(1750, 0), (1710, 1), (1790, 1), (1700, 2)]));
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::TxOffset(1700.0)], "below it too");
}

// Factor: trigger=forMoveWithNoneLeft
// Proves: TC-039-010-N
#[test]
fn a_move_without_a_candidate_left_keeps_the_offset_and_the_last_choice() {
    let mut b = before_a_move(1660, 1740);
    let before = b.auto.tx_choice();
    assert!(before.is_some());
    b.round(vec![]);
    assert_eq!(b.asked(), []);
    assert_eq!(b.tx_offset(), TX);
    assert_eq!(b.auto.tx_choice(), before);
}

// Factor: trigger=forCallFromCQ
// Proves: TC-039-010-P
#[test]
fn a_call_from_the_cq_keeps_its_offset_unless_he_is_near_it() {
    // A decoded station covers 1600 and 1610 in the last case.
    let taken = |hz| hz == 1600 || hz == 1610;
    for (his, decoded, moved_to) in [
        (HZ, false, None),
        (1710.0, false, Some(1610)),
        (1700.0, false, Some(1600)),
        (1710.0, true, Some(1590)),
    ] {
        let free = all_free(&[(TX, 0)]);
        let mut b = start(Ft8, TX, Some(free), cq_keys());
        b.list(vec![]);
        b.list(vec![]);
        assert_eq!(b.asked(), [Asked::StartCq]);
        b.set_free_slots(with_decoded(&[(1900, 0)], |hz| decoded && taken(hz)));
        b.round(vec![cq(HIS).at(his)]);
        let mut expected = vec![called(HIS)];
        if let Some(to) = moved_to {
            expected.insert(0, Asked::TxOffset(to as f64));
        }
        assert_eq!(b.asked(), expected, "he is at {his}");
        let choice = b.auto.tx_choice().expect("a choice");
        assert_eq!(choice.tx_offset_hz, moved_to.unwrap_or(TX));
    }
}

// Factor: countedPeriods=noneCounted
// Proves: TC-039-010-P
#[test]
fn without_a_counted_period_the_nearest_candidate_is_chosen() {
    let mut without_levels = all_free(&[]);
    for offset in &mut without_levels.grid_offsets {
        offset.level_db = None;
    }
    for free in [None, Some(without_levels)] {
        for (tx, his, chosen_one) in [
            (TX, HZ, TX),
            (1704, HZ, 1700),
            (1705, HZ, 1700),
            (1706, HZ, 1710),
            (300, HZ, 500),
            (2800, HZ, 2650),
            (TX, 1700.0, 1600),
            (TX, 1710.0, 1610),
        ] {
            chosen((Ft8, tx, his), free.clone(), (chosen_one, None));
        }
    }
}

// Factor: freeOfDecodedMessages=false
// Proves: TC-039-010-P
#[test]
fn with_a_decoded_station_on_every_candidate_one_clear_of_him_is_still_chosen() {
    let free = with_decoded(&[(1300, 1), (1900, 3)], |_| true);
    chosen((Ft8, TX, HZ), Some(free), (1900, Some(3)));
}

// Factor: belowEdgeFree=false
// Proves: TC-039-010-P
#[test]
fn above_the_upper_edge_is_chosen_only_with_nothing_free_below_it() {
    let quieter = [(2360, 1), (2500, 0), (2350, 5)];
    let free = all_free(&quieter);
    chosen((Ft8, TX, HZ), Some(free), (2350, Some(5)));
    let free = with_decoded(&quieter, |hz| hz <= 2350);
    chosen((Ft8, TX, HZ), Some(free), (2500, Some(0)));
}

// Factor: tie=true
// Proves: TC-039-010-P
#[test]
fn of_equal_levels_the_current_then_the_nearer_then_the_lower_is_chosen() {
    for (quieter, chosen_one) in [
        (vec![(1600, 5), (TX, 5), (1710, 5)], TX),
        (vec![(1500, 5), (1800, 5)], 1800),
        (vec![(1600, 5), (1800, 5)], 1600),
    ] {
        let free = all_free(&quieter);
        chosen((Ft8, TX, HZ), Some(free), (chosen_one, Some(5)));
    }
}

// Factor: otherStationPlace=withinClearanceOfTx
// Proves: TC-039-010-P
#[test]
fn the_offset_keeps_the_clearance_from_his_signal() {
    let near = [(TX, 0), (1610, 1), (1790, 1)];
    let below = all_free(&[&near[..], &[(1600, 5)]].concat());
    chosen((Ft8, TX, 1700.0), Some(below), (1600, Some(5)));
    let above = all_free(&[&near[..], &[(1800, 5)]].concat());
    chosen((Ft8, TX, 1700.0), Some(above), (1800, Some(5)));
}

// Factor: otherStationPlace=withinClearanceOfTx
// Proves: TC-039-010-E
#[test]
fn his_signal_less_than_100_hz_from_the_tx_offset_in_ft8_moves_it_and_at_100_hz_not() {
    let quieter = [(TX, 0), (1500, 3)];
    for (his, chosen_one) in [
        (1799.0, (1500, Some(3))),
        (1800.0, (TX, Some(0))),
        (1601.0, (1500, Some(3))),
        (1600.0, (TX, Some(0))),
    ] {
        chosen((Ft8, TX, his), Some(all_free(&quieter)), chosen_one);
    }
}

/// His other message of a list beside the one Auto calls on, without a rank.
fn his_other(hz: f64) -> Heard {
    heard(standard(OTHER, HIS, "RR73")).at(hz).unranked()
}

/// Levels for his signals at HZ, clear of TX, and at 1650 Hz, within its clearance: 1900 Hz is
/// the quietest clear of both; clear of 1650 Hz alone 1300 Hz would be, clear of HZ alone 1600 Hz.
fn two_signal_levels() -> FreeSlotStatus {
    all_free(&[(1300, 1), (1600, 0), (1900, 3)])
}

// Factor: otherStationPlace=twoSignals
// Proves: TC-039-010-P
#[test]
fn a_call_keeps_clear_of_both_his_signals_of_the_list() {
    let mut b = start(Ft8, TX, Some(two_signal_levels()), keys());
    // Of his ranking results the first in the list counts ('CL-039-05'): his CQ comes first.
    b.list(vec![cq(HIS).at(HZ), his_other(1650.0)]);
    assert_eq!(b.asked(), [Asked::TxOffset(1900.0), called(HIS)]);
    let choice = TxChoice {
        tx_offset_hz: 1900,
        level_db: Some(3),
    };
    assert_eq!(b.auto.tx_choice(), Some(choice));
}

// Factor: otherStationPlace=twoSignals, trigger=forCallFromCQ
// Proves: TC-039-010-P
#[test]
fn a_call_from_the_cq_moves_clear_of_both_his_signals_by_nearness() {
    // The CQ runs at 1300 Hz; his CQ at 1180 Hz is clear of it, his other message at 1350 Hz
    // within its clearance. Clear of both the nearest is 1450 Hz; clear of 1350 Hz alone it
    // would be 1250 Hz, and clear of 1180 Hz alone the CQ's offset would stay.
    let mut b = start(Ft8, 1300, Some(all_free(&[(1300, 0)])), cq_keys());
    b.list(vec![]);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
    assert_eq!(b.tx_offset(), 1300, "inconclusive: the CQ's offset");
    b.round(vec![cq(HIS).at(1180.0), his_other(1350.0)]);
    assert_eq!(b.asked(), [Asked::TxOffset(1450.0), called(HIS)]);
    let choice = b.auto.tx_choice().expect("a choice");
    assert_eq!(choice.tx_offset_hz, 1450);
}

// Factor: otherStationPlace=twoSignals, trigger=forMove
// Proves: TC-039-010-P
#[test]
fn a_move_keeps_clear_of_both_his_signals_of_his_newest_list() {
    // Auto calls him at HZ from TX; in his next period he does not answer and sends at HZ, clear
    // of TX, and at 1650 Hz, within its clearance: the clearance move takes 1900 Hz.
    let mut b = start(Ft8, TX, Some(all_free(&[(TX, 0)])), keys());
    b.list(vec![cq(HIS).at(HZ)]);
    assert_eq!(b.asked(), [called(HIS)]);
    b.set_free_slots(two_signal_levels());
    let at_hz = heard(standard(THIRD, HIS, "73")).at(HZ).unranked();
    b.round(vec![at_hz, his_other(1650.0)]);
    assert_eq!(b.asked(), [Asked::TxOffset(1900.0)]);
    assert!(b.active());
}

// Factor: floorLevels=belowFloor
// Proves: TC-039-010-P
#[test]
fn the_lowest_level_wins_also_below_the_floor() {
    let free = all_free(&[(2100, 0), (1900, -3)]);
    chosen((Ft8, TX, HZ), Some(free), (1900, Some(-3)));
}

// Factor: currentIsCandidate=false
// Proves: TC-039-010-P
#[test]
fn an_offset_off_the_grid_is_not_kept_but_measures_the_nearness() {
    for (tx, chosen_one) in [(1704, 1700), (1706, 1710)] {
        chosen(
            (Ft8, tx, HZ),
            Some(all_free(&[])),
            (chosen_one, Some(LOUD_DB)),
        );
    }
}

// Factor: stationOperatingMode=ft4
// Proves: TC-039-010-P
#[test]
fn in_ft4_the_width_and_the_bounds_are_those_of_ft4() {
    let free = all_free(&[(1570, 1), (1830, 1), (1560, 5)]);
    chosen((Ft4, TX, 1700.0), Some(free), (1560, Some(5)));
    // 2320 and 90 Hz go beyond the upper edge at 2400.
    let free = all_free(&[(2320, 1), (2310, 5)]);
    chosen((Ft4, TX, HZ), Some(free), (2310, Some(5)));
    chosen((Ft4, 2800, HZ), None, (2610, None));
}
