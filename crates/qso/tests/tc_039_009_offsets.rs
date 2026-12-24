//! TC-039-009 "Offsets, Hold Tx and Call 1st". Base run: a CallStation with another station's CQ,
//! Hold Tx off, Auto off, his message not to the shack's callsign, and his signal clear of the Tx
//! offset. The Tx offset a start takes is TxOffsetChoice's ('CL-039-09'), clear of his signal.

mod common;

use common::*;
use wsjt_rust_qso::free_slot_choice_limits::CLEARANCE_HZ;
use wsjt_rust_qso::{tx_offset_choice, ChoicePurpose};
use wsjt_rust_receive::free_slot_limits::FT8_SIGNAL_HZ;
use wsjt_rust_receive::free_slot_range::{FT8_HIGH_HZ, FT8_LOW_HZ};
use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::SettingChange;

/// What a start asks of the Rx and of the Tx offset.
fn asked(b: &mut Bench) -> (Vec<f64>, Vec<f64>) {
    let calls = b.take();
    (rx_offsets(&calls), tx_offsets(&calls))
}

/// How far apart two FT8 offsets are at least to be clear of each other ('CL-039-09').
fn clearance() -> f64 {
    (CLEARANCE_HZ + FT8_SIGNAL_HZ) as f64
}

/// Free slots of counted periods for a start on his signal at HZ: the quietest offsets 1140 and
/// 1330 Hz lie within his clearance, so the quietest clear of him is 1340 Hz.
fn start_slots() -> FreeSlotStatus {
    let quieter = [(1140, -9), (1330, -9), (1340, -3), (2000, 0), (900, 4)];
    free_slots(FT8_LOW_HZ, FT8_HIGH_HZ, &quieter)
}

fn uncounted() -> FreeSlotStatus {
    uncounted_slots()
}

/// His signal for the runs whose Tx offset lies near him; the nearest offsets clear of him are
/// 1140 and 1340 Hz, each exactly the clearance away.
const NEAR_HZ: f64 = 1240.0;

/// Free slots whose quietest offsets are far from NEAR_HZ and 1140 Hz is quieter than 1340 Hz:
/// a choice by nearness, not by level, tells them apart.
fn near_slots() -> FreeSlotStatus {
    let quieter = [(600, -20), (2200, -20), (1140, -5), (1340, 10)];
    free_slots(FT8_LOW_HZ, FT8_HIGH_HZ, &quieter)
}

/// The shack with these free slots, this Tx offset and Hold Tx so.
fn shack(free: FreeSlotStatus, tx_hz: f64, hold_tx: bool) -> impl FnOnce(&mut Start) {
    move |s: &mut Start| {
        s.values.free_slots = Some(free);
        s.values.tx_offset_hz = tx_hz;
        s.settings[3] = SettingChange::HoldTx(hold_tx);
    }
}

// Proves: TC-039-009-P
#[test]
fn a_call_moves_the_rx_offset_onto_him_and_the_tx_offset_to_the_quietest_place_clear_of_him() {
    for (his_parity, own) in [(Even, Odd), (Odd, Even)] {
        let mut b = Bench::with(|s| {
            shack(start_slots(), TX_HZ, false)(s);
            s.values.own_parity = his_parity;
        });
        let period = b.next_period(his_parity);
        b.call_of(his_cq().hz(1234.6), period);
        let calls = b.take();
        assert_eq!(rx_offsets(&calls), [1235.0], "his frequency, rounded");
        assert_eq!(
            tx_offsets(&calls),
            [1340.0],
            "the quietest candidate clear of him"
        );
        assert_eq!(b.rx_offset_hz(), 1235, "receive has taken it");
        assert_eq!(b.values.borrow().own_parity, own);
        let at = |of: Call| calls.iter().position(|c| *c == of);
        let parity = at(Call::OwnParity(own)).expect("transmit is told the parity");
        let message = at(message_call("K1ABC HB9BLA JN47", Some(HIS)));
        assert!(parity < message.expect("the message"), "{calls:?}");
    }
}

// Factor: trigger=selection; without a counted period, from 'CL-039-09'
// Proves: TC-039-009-P
#[test]
fn a_call_without_a_counted_period_takes_the_tx_offset_by_nearness() {
    // The current Tx offset is a candidate: the choice equals it and asks nothing.
    let mut b = Bench::with(shack(uncounted(), TX_HZ, false));
    b.call(his_cq().hz(NEAR_HZ));
    assert_eq!(asked(&mut b), (vec![NEAR_HZ], vec![]));
    // Within his clearance: the nearest candidate clear of him.
    let mut b = Bench::with(shack(uncounted(), 1260.0, false));
    b.call(his_cq().hz(NEAR_HZ));
    assert_eq!(asked(&mut b), (vec![NEAR_HZ], vec![1340.0]));
    // Off the grid, between two candidates equally near: the lower.
    let mut b = Bench::with(shack(uncounted(), 1705.0, false));
    b.call(his_cq().hz(NEAR_HZ));
    assert_eq!(asked(&mut b), (vec![NEAR_HZ], vec![1700.0]));
}

// Factor: trigger=noSelection
// Proves: TC-039-009-N
#[test]
fn a_cq_moves_no_offset_and_keeps_the_parity() {
    for parity in [Even, Odd] {
        let mut b = Bench::with(|s| {
            shack(start_slots(), TX_HZ, false)(s);
            s.values.own_parity = parity;
        });
        b.start_cq();
        assert_eq!(asked(&mut b), (vec![], vec![]));
        assert_eq!(b.values.borrow().own_parity, parity);
    }
}

// Factor: trigger=callFirst, offsetMessage=toShack, hisSignal=withinClearanceOfTx
// Proves: TC-039-009-P
#[test]
fn call_first_moves_a_tx_offset_within_his_clearance_to_the_nearest_place_clear_of_him() {
    let mut b = Bench::in_state_with(State::Calling, shack(near_slots(), 1260.0, false));
    b.hear(to_me("FN42").hz(NEAR_HZ));
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(
        asked(&mut b),
        (vec![], vec![1340.0]),
        "1340 Hz is nearer than 1140 Hz"
    );
    assert_eq!(b.values.borrow().own_parity, Odd);
}

// Factor: trigger=callFirst, offsetMessage=toShack; from the requirement
// Proves: TC-039-009-N
#[test]
fn call_first_keeps_a_tx_offset_clear_of_him_and_the_rx_offset() {
    let mut b = Bench::in_state_with(State::Calling, shack(start_slots(), TX_HZ, false));
    b.hear(to_me("FN42"));
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(asked(&mut b), (vec![], vec![]));
    assert_eq!(b.values.borrow().own_parity, Odd);
}

/// A signal of his clear of the Tx offset TX_HZ.
const CLEAR_HZ: f64 = 1500.0;

/// He is called on his CQ, the Tx offset is then at TX_HZ, and he answers one callsign and then a
/// further one at `his_hz`: no offset is asked for, although a move had a free slot to take, and
/// the QSO goes on.
#[track_caller]
fn no_offset_moves_while_he_becomes_busy(his_hz: f64, change: impl FnOnce(&mut Start)) {
    let free = near_slots();
    let mut b = Bench::with(|s| {
        shack(free.clone(), TX_HZ, false)(s);
        change(s);
    });
    b.call(his_cq());
    b.values.borrow_mut().tx_offset_hz = TX_HZ;
    let to_send = b.text();
    b.take();
    let his_signals = [his_hz as i64];
    let a_move = tx_offset_choice(
        Some(&free),
        Ft8,
        TX_HZ,
        &his_signals,
        ChoicePurpose::ForMove,
    );
    assert!(a_move.is_some(), "inconclusive: no free slot for a move");
    for with in [OTHER, "G4ABC"] {
        b.hear(standard(with, HIS, "-12").hz(his_hz));
        assert_eq!(b.qso.busy_with(), Some(with));
        b.transmit();
        assert_eq!(asked(&mut b), (vec![], vec![]), "busy with {with}");
        assert_eq!(b.other().as_deref(), Some(HIS));
        assert_eq!(b.text(), to_send, "the QSO goes on");
        assert!(b.active());
    }
}

// Factor: trigger=otherStationBusy
// Proves: TC-039-009-N
#[test]
fn an_other_station_that_becomes_busy_moves_no_offset() {
    no_offset_moves_while_he_becomes_busy(CLEAR_HZ, |_| {});
}

// Factor: trigger=otherStationBusy, holdTxOn=true
// Proves: TC-039-009-N
#[test]
fn an_other_station_that_becomes_busy_moves_no_offset_with_hold_tx() {
    no_offset_moves_while_he_becomes_busy(CLEAR_HZ, |s| {
        s.settings[3] = SettingChange::HoldTx(true);
    });
}

// Factor: trigger=otherStationBusy, underAuto=true
// Proves: TC-039-009-N
#[test]
fn an_other_station_that_becomes_busy_moves_no_offset_under_auto() {
    no_offset_moves_while_he_becomes_busy(CLEAR_HZ, |s| s.values.auto_on = true);
}

// Factor: trigger=otherStationBusy, hisSignal=withinClearanceOfTx
// Proves: TC-039-009-N
#[test]
fn an_other_station_that_becomes_busy_within_the_clearance_moves_no_offset() {
    no_offset_moves_while_he_becomes_busy(TX_HZ - clearance() + 10.0, |_| {});
}

// Factor: hisSignal=twoSignals, holdTxOn=true
// Proves: TC-039-009-P
#[test]
fn hold_tx_moves_the_tx_offset_clear_of_both_his_signals_of_the_called_period() {
    // His CQ at 1180 Hz is clear of the Tx offset at 1300 Hz, his other message at 1350 Hz is
    // within its clearance. Clear of both the nearest is 1450 Hz; clear of 1350 Hz alone it would
    // be 1250 Hz, and clear of 1180 Hz alone the Tx offset would stay.
    let mut b = Bench::with(shack(start_slots(), 1300.0, true));
    let period = b.next_period(Even);
    let other = standard(OTHER, HIS, "RR73").hz(1350.0);
    b.hear_all(period, vec![other, his_cq().hz(1180.0)]);
    b.take();
    b.call_of(his_cq().hz(1180.0), period);
    let (rx, tx) = asked(&mut b);
    assert_eq!(rx, [1180.0]);
    assert_eq!(tx, [1450.0], "the nearest clear of both");
}

// Factor: holdTxOn=true
// Proves: TC-039-009-P
#[test]
fn hold_tx_keeps_a_tx_offset_clear_of_him_at_a_start() {
    let mut b = Bench::with(shack(start_slots(), TX_HZ, true));
    b.call(his_cq());
    assert_eq!(asked(&mut b), (vec![HZ], vec![]));
}

// Factor: hisSignal=withinClearanceOfTx
// Proves: TC-039-009-P
#[test]
fn hold_tx_moves_a_tx_offset_within_his_clearance_to_the_nearest_place_clear_of_him() {
    let mut b = Bench::with(shack(near_slots(), 1260.0, true));
    b.call(his_cq().hz(NEAR_HZ));
    let (rx, tx) = asked(&mut b);
    assert_eq!(rx, [NEAR_HZ]);
    assert_eq!(tx, [1340.0], "the nearest, not the quietest");
}

// Factor: hisSignal=withinClearanceOfTx; the clearance from 'CL-039-09'
// Proves: TC-039-009-E
#[test]
fn hold_tx_keeps_a_tx_offset_exactly_the_clearance_from_him_and_moves_one_just_inside() {
    let below = NEAR_HZ - clearance();
    let above = NEAR_HZ + clearance();
    for (tx_hz, expected) in [
        (below, vec![]),
        (below + 10.0, vec![below]),
        (above, vec![]),
        (above - 10.0, vec![above]),
    ] {
        let mut b = Bench::with(shack(near_slots(), tx_hz, true));
        b.call(his_cq().hz(NEAR_HZ));
        let (_, tx) = asked(&mut b);
        assert_eq!(tx, expected, "the Tx offset at {tx_hz} Hz");
    }
}

// Factor: underAuto=true
// Proves: TC-039-009-P
#[test]
fn under_auto_a_start_keeps_the_tx_offset_auto_chose() {
    let mut b = Bench::with(|s| {
        shack(start_slots(), TX_HZ, false)(s);
        s.values.auto_on = true;
    });
    b.call(his_cq());
    assert_eq!(asked(&mut b), (vec![HZ], vec![]));
}

// Factor: underAuto=true, holdTxOn=true, hisSignal=withinClearanceOfTx; from the requirement
// Proves: TC-039-009-N
#[test]
fn under_auto_a_start_moves_no_tx_offset_whatever_hold_tx_is() {
    for hold_tx in [false, true] {
        let mut b = Bench::with(|s| {
            shack(near_slots(), 1260.0, hold_tx)(s);
            s.values.auto_on = true;
        });
        b.call(his_cq().hz(NEAR_HZ));
        assert_eq!(asked(&mut b), (vec![NEAR_HZ], vec![]), "Hold Tx {hold_tx}");
    }
}

// Factor: offsetMessage=toShack
// Proves: TC-039-009-P
#[test]
fn a_call_on_a_message_to_the_shack_keeps_a_tx_offset_clear_of_him() {
    let mut b = Bench::with(shack(start_slots(), TX_HZ, false));
    b.call(to_me("-12"));
    assert_eq!(asked(&mut b), (vec![HZ], vec![]));
}

// Factor: offsetMessage=toShack, hisSignal=withinClearanceOfTx; from the requirement
// Proves: TC-039-009-P
#[test]
fn a_call_on_a_message_to_the_shack_moves_a_tx_offset_within_his_clearance_to_the_nearest_place() {
    let mut b = Bench::with(shack(near_slots(), 1260.0, false));
    b.call(to_me("-12").hz(NEAR_HZ));
    assert_eq!(asked(&mut b), (vec![NEAR_HZ], vec![1340.0]));
}

// Factor: offsetMessage=hound
// Proves: TC-039-009-P
#[test]
fn a_hound_s_call_moves_no_tx_offset_by_the_start() {
    let mut b = Bench::with(|s| {
        shack(start_slots(), TX_HZ, false)(s);
        s.values.activity = Activity::Hound;
    });
    b.call(his_cq());
    assert_eq!(asked(&mut b), (vec![HZ], vec![]));
}
