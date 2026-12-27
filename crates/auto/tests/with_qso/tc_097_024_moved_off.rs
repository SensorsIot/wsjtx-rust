//! TC-097-024 "Another station on the Tx offset moved off". Base run: a third station comes up on
//! the Tx offset while the other station has not answered.
//!
//! The Tx offset is 1700 Hz, its signal 50 Hz wide. Without free slots a move goes to the nearest
//! offset that does not overlap it, the lower on a tie: 1650 Hz.

use wsjt_rust_settings::AutoKeys;

use crate::bench::*;

/// Auto has called HIS.
fn calling(auto_keys: AutoKeys) -> Bench {
    let mut b = Bench::new(auto_keys);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    b
}

/// A third station that cannot be called, at this frequency.
fn third(hz: f64) -> Heard {
    cq(OTHER).unranked().at(hz)
}

const MOVED: Asked = Asked::TxOffset(1650.0);

// Proves: TC-097-024-P
#[test]
fn a_station_whose_signal_overlaps_the_own_one_is_moved_off() {
    for hz in [1651.0, 1700.0, 1749.0] {
        let mut b = calling(keys());
        b.round(vec![third(hz)]);
        assert_eq!(b.asked(), [MOVED], "{hz} Hz");
    }
}

// Factor: onTxOffset=noneOnIt
// Proves: TC-097-024-N
#[test]
fn a_station_whose_signal_only_touches_the_own_one_moves_nothing() {
    for hz in [1650.0, 1750.0] {
        let mut b = calling(keys());
        b.round(vec![third(hz)]);
        assert_eq!(b.asked(), [], "{hz} Hz");
    }
}

// Factor: onTxOffset=noneOnIt; a list of the own parity, from the requirement
// Proves: TC-097-024-N
#[test]
fn a_station_in_a_period_of_the_own_parity_moves_nothing() {
    let mut b = calling(keys());
    b.own_list(vec![third(1700.0)]);
    assert_eq!(b.asked(), []);
}

// Factor: onTxOffset=otherStationOnIt
// Proves: TC-097-024-P
#[test]
fn the_other_stations_own_signal_makes_the_one_move_off_him() {
    let mut b = calling(keys());
    b.round(vec![cq(HIS).at(1710.0)]);
    let clear_of_him = Asked::TxOffset(1610.0);
    assert_eq!(b.asked(), [clear_of_him]);
}

/// HIS has sent this report, and nothing at the list before the third station comes up.
fn after_his_report(report: &str) -> Vec<Asked> {
    let mut b = calling(keys());
    b.round(vec![to_me(report)]);
    b.round(vec![]);
    assert_eq!(b.asked(), []);
    b.round(vec![third(1700.0)]);
    b.asked()
}

// Factor: moveHeld=heardClearly
// Proves: TC-097-024-N
#[test]
fn heard_above_the_limit_the_station_stays_where_it_is() {
    assert_eq!(after_his_report("-04"), [], "above clearlyHeardDb");
    assert_eq!(after_his_report("-05"), [MOVED], "at clearlyHeardDb");
}

// Factor: moveHeld=lastAnswered
// Proves: TC-097-024-N
#[test]
fn at_a_list_with_his_answer_the_tx_offset_stays() {
    let mut b = calling(keys());
    b.round(vec![to_me("-12"), third(1700.0)]);
    assert_eq!(b.asked(), []);
    b.round(vec![third(1700.0)]);
    assert_eq!(b.asked(), [MOVED], "at the next one without an answer");
}

// Proves: TC-097-024
#[test]
fn at_a_list_with_another_move_or_a_leaving_there_is_no_second_move() {
    let mut b = calling(AutoKeys {
        move_every_no_reports: 1,
        ..keys()
    });
    b.round(vec![third(1700.0)]);
    assert_eq!(b.asked(), [MOVED]);
    let leave_at_once = AutoKeys {
        leave_calls: Some(1),
        ..keys()
    };
    let mut b = calling(leave_at_once);
    b.round(vec![third(1700.0)]);
    assert_eq!(b.asked(), [Asked::Halt]);
    // The call of the next station brings the one change, clear of that station.
    let mut b = calling(leave_at_once);
    b.round(vec![cq(OTHER).at(1740.0)]);
    assert_eq!(b.asked(), [Asked::Halt]);
    b.list_again(vec![cq(OTHER)]);
    let clear_of_other = Asked::TxOffset(1640.0);
    assert_eq!(b.asked(), [clear_of_other, called(OTHER)]);
}

// Factor: duringCQ=true
// Proves: TC-097-024-P
#[test]
fn a_cq_is_moved_off_another_station_too() {
    let mut b = Bench::new(cq_keys());
    b.list(vec![]);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
    b.round(vec![third(1740.0)]);
    assert_eq!(b.asked(), [MOVED]);
    assert!(b.active());
    assert_eq!(b.other(), None);
}
