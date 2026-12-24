//! TC-039-022 "Auto moves its Tx offset". Base run: the other station does not hear the station and
//! does not answer; at the second unanswered call the Tx offset moves.

use wsjt_rust_settings::AutoKeys;

use crate::bench::*;

/// A value of its own for each PSK case; he is not left within the test.
fn moving() -> AutoKeys {
    AutoKeys {
        leave_calls: Some(20),
        leave_calls_heard: Some(20),
        move_every_heard: 3,
        move_every_not_heard: 2,
        move_every_no_reports: 1,
        ..keys()
    }
}

/// Auto has called HIS from TX; he sends spots and does not hear the station.
fn calling(auto_keys: AutoKeys) -> Bench {
    let mut b = Bench::new(auto_keys);
    b.psk(false);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    b
}

/// What Auto asks at each of the next `n` rounds with this list.
fn rounds(b: &mut Bench, n: usize, list: &[Heard]) -> Vec<Vec<Asked>> {
    let mut asked = Vec::new();
    for _ in 0..n {
        b.round(list.to_vec());
        asked.push(b.asked());
    }
    asked
}

fn moved(to: f64) -> Vec<Asked> {
    vec![Asked::TxOffset(to)]
}

fn none() -> Vec<Asked> {
    Vec::new()
}

// Proves: TC-039-022-P
#[test]
fn every_second_unanswered_call_moves_the_tx_offset() {
    let mut b = calling(moving());
    let expected = [none(), moved(1650.0), none(), moved(1600.0)];
    assert_eq!(rounds(&mut b, 4, &[]), expected);
}

// Factor: pskCase=heard
// Proves: TC-039-022-P
#[test]
fn while_he_hears_the_station_his_own_value_decides() {
    let mut b = calling(moving());
    b.psk(true);
    let expected = [none(), none(), moved(1650.0), none()];
    assert_eq!(rounds(&mut b, 4, &[]), expected);
}

// Factor: pskCase=noPSKSpots
// Proves: TC-039-022-P
#[test]
fn without_spots_of_his_the_value_without_reports_decides() {
    // Spots not in use; in use, but he is not known to send any.
    for in_use in [false, true] {
        let mut b = calling(moving());
        {
            let mut values = b.values.borrow_mut();
            values.psk_spots_in_use = in_use;
            values.sending_psk_spots.clear();
        }
        let expected = [moved(1650.0), moved(1600.0)];
        assert_eq!(rounds(&mut b, 2, &[]), expected, "in use: {in_use}");
    }
}

// Factor: otherStationAnswered=answeredOnce, moved=txOffsetKept
// Proves: TC-039-022-N
#[test]
fn after_his_first_answer_no_unanswered_call_moves() {
    let mut b = calling(moving());
    assert_eq!(rounds(&mut b, 1, &[to_me("-12")]), [none()]);
    assert_eq!(rounds(&mut b, 4, &[]), [none(), none(), none(), none()]);
}

// Factor: otherStationAnswered=answeredUnderContest, moveLeaveMode=underContest, moved=txOffsetKept
// Proves: TC-039-022-P
#[test]
fn under_contest_the_change_points_after_his_answer_count_without_a_move() {
    let mut b = calling(contest_keys());
    assert_eq!(rounds(&mut b, 1, &[to_me("-12")]), [none()]);
    for left in [2, 1, 1, 0, 0] {
        assert_eq!(rounds(&mut b, 1, &[]), [none()]);
        assert_eq!(b.remaining(), left);
    }
    assert_eq!(rounds(&mut b, 1, &[]), [vec![Asked::Halt]]);
}

// Factor: otherStationBusy=true, moved=txOffsetKept
// Proves: TC-039-022-N
#[test]
fn while_he_is_busy_no_unanswered_call_moves() {
    let mut b = calling(moving());
    let busy = heard(standard(OTHER, HIS, "-10")).unranked();
    assert_eq!(rounds(&mut b, 3, &[busy]), [none(), none(), none()]);
}

// Factor: moveEvery=moveEveryZero, moved=txOffsetKept
// Proves: TC-039-022-N
#[test]
fn a_value_of_zero_never_moves() {
    let mut b = calling(AutoKeys {
        move_every_not_heard: 0,
        ..moving()
    });
    assert_eq!(rounds(&mut b, 4, &[]), [none(), none(), none(), none()]);
}

// Factor: moved=txOffsetKept
// Proves: TC-039-022-P
#[test]
fn a_move_that_keeps_the_offset_is_tried_again_at_the_next_unanswered_call() {
    // Every offset of the first free slots overlaps the Tx offset.
    let shack = |s: &mut shack::Start| {
        s.values.free_slots = Some(free_slots(1660, 1740, &[(TX, 0)]));
    };
    let mut b = Bench::with(moving(), shack, |_| {}, |_| {});
    b.psk(false);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(rounds(&mut b, 2, &[]), [none(), none()]);
    b.set_free_slots(free_slots(500, 2650, &[(1900, 3)]));
    let expected = [moved(1900.0), none()];
    assert_eq!(rounds(&mut b, 2, &[]), expected, "counted anew after it");
}

// Factor: moveLeaveMode=underContest
// Proves: TC-039-022-P
#[test]
fn under_contest_the_tx_offset_moves_at_the_change_points() {
    let mut b = calling(contest_keys());
    let expected = [
        none(),
        moved(1650.0),
        none(),
        moved(1600.0),
        none(),
        vec![Asked::Halt],
    ];
    assert_eq!(rounds(&mut b, 6, &[]), expected);
}

/// No unanswered call moves.
fn still() -> AutoKeys {
    AutoKeys {
        move_every_not_heard: 0,
        ..moving()
    }
}

// Factor: otherStationNear=withinClearance
// Proves: TC-039-022-P
#[test]
fn his_signal_on_the_tx_offset_moves_it_at_that_list() {
    let mut b = calling(still());
    let near = cq(HIS).at(1710.0);
    assert_eq!(rounds(&mut b, 1, &[near]), [moved(1610.0)]);
    assert_eq!(rounds(&mut b, 1, &[cq(HIS).at(1710.0)]), [none()]);
}

// Factor: otherStationNear=withinClearance
// Proves: TC-039-022-E
#[test]
fn his_signal_less_than_100_hz_from_the_tx_offset_in_ft8_moves_it_and_at_100_hz_not() {
    let tx = TX as f64;
    for (his, moves) in [
        (tx + 99.0, true),
        (tx + 100.0, false),
        (tx - 99.0, true),
        (tx - 100.0, false),
    ] {
        let mut b = calling(still());
        let asked = rounds(&mut b, 1, &[cq(HIS).at(his)]).remove(0);
        if !moves {
            assert_eq!(asked, none(), "his signal at {his} Hz is clear");
            continue;
        }
        let [Asked::TxOffset(to)] = asked[..] else {
            panic!("his signal at {his} Hz: one move, not {asked:?}");
        };
        assert!((to - his).abs() >= 100.0, "{to} Hz is clear of {his} Hz");
    }
}

// Factor: otherStationNear=withinClearance, otherStationAnswered=answeredOnce; from the requirement
// Proves: TC-039-022-P
#[test]
fn his_signal_moves_it_also_after_his_answer_and_under_contest() {
    for auto_keys in [still(), contest_keys()] {
        let mut b = calling(auto_keys);
        assert_eq!(rounds(&mut b, 1, &[to_me("-12")]), [none()]);
        let near = to_me("-12").at(1710.0);
        assert_eq!(rounds(&mut b, 1, &[near]), [moved(1610.0)]);
    }
}

// Factor: otherStationNear=withinClearance, otherStationBusy=true; from the requirement
// Proves: TC-039-022-P
#[test]
fn his_signal_moves_it_also_while_he_is_busy() {
    let busy = || heard(standard(OTHER, HIS, "-10")).unranked();
    let mut b = calling(still());
    assert_eq!(rounds(&mut b, 1, &[busy()]), [none()]);
    assert_eq!(b.shack.borrow().qso.busy_with(), Some(OTHER));
    assert_eq!(b.tx_offset(), TX, "his becoming busy moves nothing");
    let on_tx = busy().at(TX as f64);
    let asked = rounds(&mut b, 1, &[on_tx]);
    assert_eq!(asked, [moved(1600.0)], "the nearest clear of him");
    assert_eq!(b.shack.borrow().qso.busy_with(), Some(OTHER));
}

// Factor: otherStationNear=withinClearance; the count of the moves, from the requirement
// Proves: TC-039-022-P
#[test]
fn a_move_off_his_signal_leaves_the_count_of_the_unanswered_calls() {
    let mut b = calling(AutoKeys {
        move_every_not_heard: 3,
        ..moving()
    });
    assert_eq!(rounds(&mut b, 1, &[]), [none()]);
    let near = cq(HIS).at(1710.0);
    assert_eq!(rounds(&mut b, 1, &[near]), [moved(1610.0)]);
    let asked = rounds(&mut b, 1, &[]);
    assert_eq!(asked, [moved(1560.0)], "the third unanswered call");
}
