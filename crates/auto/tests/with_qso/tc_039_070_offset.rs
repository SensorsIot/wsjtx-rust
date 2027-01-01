use wsjt_rust_receive::{FreeSlot, FreeSlotGridOffset, FreeSlotStatus};
use wsjt_rust_settings::OperatingMode;

use crate::bench::*;

const FT8_SIGNAL_HZ: i64 = OperatingMode::Ft8.properties().signal_width_hz;

/// One FreeSlot, just wide enough for a signal at this Tx offset.
fn room_at(tx_offset_hz: i64) -> FreeSlotStatus {
    FreeSlotStatus {
        slots: vec![FreeSlot {
            lo_hz: tx_offset_hz,
            hi_hz: tx_offset_hz + FT8_SIGNAL_HZ,
        }],
        grid_offsets: vec![FreeSlotGridOffset {
            tx_offset_hz,
            level_db: Some(0),
            decoded: false,
        }],
    }
}

// Auto must not move blindly onto another station: where it does not know a free place, it stays, also
// when the station called does not answer and a move is due after every call.
// Proves: TC-039-070
#[test]
fn without_a_free_slot_to_move_into_auto_stays_also_when_a_move_is_due_and_moves_once_there_is_one()
{
    const FREE_LATER: i64 = 900;
    let none_free = FreeSlotStatus {
        slots: Vec::new(),
        grid_offsets: Vec::new(),
    };
    for (known, free_slots) in [
        ("nothing is known of the free slots", None),
        ("no slot is free", Some(none_free)),
        ("the only free slot is its own", Some(room_at(TX))),
    ] {
        let mut strategy = keys();
        strategy.move_every_no_psk_spots = 1;
        let mut b = Bench::new(strategy);
        b.set_free_slots(free_slots);
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), [called(HIS)], "{known}: the first call");
        b.round(vec![]);
        assert_eq!(b.asked(), [], "{known}: a move is due, and Tx stays");
        assert_eq!(b.tx_offset_hz(), TX as f64, "{known}");

        b.set_free_slots(Some(room_at(FREE_LATER)));
        b.round(vec![]);
        let moved = Asked::TxOffset(FREE_LATER as f64);
        assert_eq!(b.asked(), [moved], "{known} at first: then it moves");
        assert_eq!(b.other().as_deref(), Some(HIS), "{known}: he is called on");
    }
}
