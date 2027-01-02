use wsjt_rust_receive::{FreeSlot, FreeSlotGridOffset, FreeSlotStatus};
use wsjt_rust_settings::OperatingMode;

use crate::bench::*;

const FT8_SIGNAL_HZ: i64 = OperatingMode::Ft8.properties().signal_width_hz;

/// A FreeSlot at each of these Tx offsets, just wide enough for a signal.
fn room_at(tx_offsets_hz: &[i64]) -> FreeSlotStatus {
    let slots = tx_offsets_hz.iter().map(|&hz| FreeSlot {
        lo_hz: hz,
        hi_hz: hz + FT8_SIGNAL_HZ,
    });
    let grid_offsets = tx_offsets_hz.iter().map(|&hz| FreeSlotGridOffset {
        tx_offset_hz: hz,
        level_db: Some(0),
        decoded: false,
    });
    FreeSlotStatus {
        slots: slots.collect(),
        grid_offsets: grid_offsets.collect(),
    }
}

// Auto must not move blindly onto another OtherStation: where it does not know a free place, it
// stays, also when the OtherStation called does not answer and a move is due after every call. A
// place that is free in the other periods, in which he does not transmit, tells nothing and moves
// nothing.
// Proves: TC-039-070
#[test]
fn without_a_free_slot_to_move_into_auto_stays_also_when_a_move_is_due_and_moves_once_there_is_one()
{
    const FREE_LATER: i64 = 900;
    const FREE_IN_THE_OTHER_PERIODS: i64 = 2100;
    for (known, free_slots) in [
        ("nothing is known of the free slots", None),
        ("no slot is free", Some(room_at(&[]))),
        ("the only free slot is its own", Some(room_at(&[TX]))),
    ] {
        let mut strategy = keys();
        strategy.move_every_no_psk_spots = 1;
        // He is heard in an even period, which is the shack's own until it calls him.
        let shack = |s: &mut shack::Start| s.values.own_parity = Even;
        let mut b = Bench::with(strategy, shack, |_| {}, |_| {});
        b.set_free_slots(Even, free_slots);
        b.set_free_slots(Odd, Some(room_at(&[FREE_IN_THE_OTHER_PERIODS])));
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), [called(HIS)], "{known}: the first call");
        assert_eq!(
            b.shack.borrow().values.borrow().own_parity,
            Odd,
            "inconclusive: he was heard in an odd period"
        );
        b.round(vec![]);
        assert_eq!(b.asked(), [], "{known}: a move is due, and Tx stays");
        assert_eq!(b.tx_offset_hz(), TX as f64, "{known}");

        b.set_free_slots(Even, Some(room_at(&[FREE_LATER])));
        b.round(vec![]);
        let moved = Asked::TxOffset(FREE_LATER as f64);
        assert_eq!(b.asked(), [moved], "{known} at first: then it moves");
        assert_eq!(b.other().as_deref(), Some(HIS), "{known}: he is called on");
    }
}

/// Auto has asked for one thing since the last time, a move clear of this offset; the new one.
#[track_caller]
fn moved_from(b: &mut Bench, before: f64, why: &str) -> f64 {
    let asked = b.asked();
    let [Asked::TxOffset(moved)] = asked[..] else {
        panic!("one move of Tx {why}: {asked:?}");
    };
    assert!((moved - before).abs() >= FT8_SIGNAL_HZ as f64, "{why}");
    moved
}

// Else Auto goes on calling on a place where he does not hear us, because it was switched on only
// during the calls.
// Proves: TC-039-070
#[test]
fn auto_switched_on_during_a_call_moves_tx_as_if_it_had_made_the_calls_before() {
    let mut strategy = keys();
    strategy.leave_calls = Some(9);
    strategy.move_every_no_psk_spots = 3;
    let mut b = Bench::new(strategy);
    b.set_free_slots(Even, Some(room_at(&[TX, 900])));
    b.switch_auto_off();
    let mut his_cq = cq(HIS).message;
    his_cq.period_start_ms = T0 + b.list(vec![cq(HIS)]);
    assert_eq!(b.double_click(&his_cq), None);
    for _ in 0..2 {
        b.round(vec![]);
    }

    b.switch_auto_on();
    assert_eq!(b.asked(), [], "two calls are made, both by hand");
    b.round(vec![]);
    let moved = moved_from(&mut b, TX as f64, "after the third call");

    b.switch_auto_off();
    b.switch_auto_on();
    for call in [4, 5] {
        b.round(vec![]);
        assert_eq!(b.asked(), [], "after call {call}");
    }
    b.round(vec![]);
    moved_from(&mut b, moved, "after the sixth call");
    assert_eq!(b.other().as_deref(), Some(HIS), "still the same call");
}
