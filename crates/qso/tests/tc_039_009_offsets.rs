//! TC-039-009 "Offsets, Hold Tx and Call 1st". Base run: a CallStation with another station's CQ,
//! Hold Tx off and Auto off.

mod common;

use common::*;
use wstx_receive::free_slot_range::{FT8_HIGH_HZ, FT8_LOW_HZ};
use wstx_receive::FreeSlotStatus;
use wstx_settings::SettingChange;

/// What a start asks of the Rx and of the Tx offset.
fn asked(b: &mut Bench) -> (Vec<f64>, Vec<f64>) {
    let calls = b.take();
    (rx_offsets(&calls), tx_offsets(&calls))
}

// Proves: TC-039-009-P
#[test]
fn a_call_moves_both_offsets_onto_his_rounded_frequency_and_takes_the_other_parity() {
    for (his_parity, own) in [(Even, Odd), (Odd, Even)] {
        let mut b = Bench::with(|s| s.values.own_parity = his_parity);
        let period = b.next_period(his_parity);
        b.call_of(his_cq().hz(1234.6), period);
        let calls = b.take();
        assert_eq!(rx_offsets(&calls), [1235.0]);
        assert_eq!(tx_offsets(&calls), [1235.0]);
        assert_eq!(b.rx_offset_hz(), 1235, "receive has taken it");
        assert_eq!(b.values.borrow().own_parity, own);
        let at = |of: Call| calls.iter().position(|c| *c == of);
        let parity = at(Call::OwnParity(own)).expect("transmit is told the parity");
        let message = at(message_call("K1ABC HB9BLA JN47", Some(HIS)));
        assert!(parity < message.expect("the message"), "{calls:?}");
    }
}

// Factor: trigger=noSelection
// Proves: TC-039-009-N
#[test]
fn a_cq_moves_no_offset_and_keeps_the_parity() {
    for parity in [Even, Odd] {
        let mut b = Bench::with(|s| s.values.own_parity = parity);
        b.start_cq();
        assert_eq!(asked(&mut b), (vec![], vec![]));
        assert_eq!(b.values.borrow().own_parity, parity);
    }
}

// Factor: trigger=noSelection; a station Call 1st takes, from the requirement
// Proves: TC-039-009-N
#[test]
fn an_answer_to_the_cq_moves_no_offset_and_keeps_the_parity() {
    let mut b = Bench::in_state(State::Calling);
    b.hear(to_me("FN42"));
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(asked(&mut b), (vec![], vec![]));
    assert_eq!(b.values.borrow().own_parity, Odd);
}

/// Free slots whose quietest offset is 2000 Hz once those on the Tx offset of 1234 Hz and near a
/// signal at 1500 Hz are left out.
fn slots() -> FreeSlotStatus {
    let quieter = [(1230, -2), (1550, -1), (2000, 3), (900, 4)];
    free_slots(FT8_LOW_HZ, FT8_HIGH_HZ, &quieter)
}

/// A QSO called on his CQ at HZ, whose Tx offset is there, with these free slots.
fn called(free: FreeSlotStatus, change: impl FnOnce(&mut Start)) -> Bench {
    let mut b = Bench::with(|s| {
        s.values.free_slots = Some(free);
        change(s);
    });
    b.call(his_cq());
    b.values.borrow_mut().tx_offset_hz = HZ;
    b.take();
    b
}

// Factor: trigger=busyMove
// Proves: TC-039-009-P
#[test]
fn a_busy_other_station_moves_the_tx_offset_to_the_quietest_place_clear_of_him() {
    let mut b = called(slots(), |_| {});
    b.hear(standard(OTHER, HIS, "-12").hz(1500.0));
    assert_eq!(asked(&mut b), (vec![], vec![2000.0]));
    assert!(b.active());
    // The same callsign again asks nothing; another one moves again, off the present offset.
    b.hear(standard(OTHER, HIS, "-12").hz(1500.0));
    assert_eq!(asked(&mut b), (vec![], vec![]));
    b.hear(standard("G4ABC", HIS, "-12").hz(1500.0));
    let (_, again) = asked(&mut b);
    assert_eq!(again, [1230.0], "1230 Hz is free again and the quietest");
}

// Factor: trigger=busyMoveNoneFree
// Proves: TC-039-009-N
#[test]
fn a_busy_other_station_moves_nothing_when_no_place_is_left() {
    // The condition the real receive cannot be made to show: no grid offset but those on the Tx
    // offset.
    let mut b = called(free_slots(1200, 1270, &[]), |_| {});
    b.hear(standard(OTHER, HIS, "-12").hz(1500.0));
    assert_eq!(b.qso.busy_with(), Some(OTHER));
    assert_eq!(asked(&mut b), (vec![], vec![]));
}

// Factor: holdTxOn=true
// Proves: TC-039-009-P
#[test]
fn hold_tx_keeps_the_tx_offset_at_a_start() {
    let mut b = Bench::with(|s| s.settings[3] = SettingChange::HoldTx(true));
    b.call(his_cq());
    assert_eq!(asked(&mut b), (vec![HZ], vec![]));
}

// Factor: underAuto=true
// Proves: TC-039-009-P
#[test]
fn under_auto_a_start_keeps_the_tx_offset_auto_chose() {
    let mut b = Bench::with(|s| s.values.auto_on = true);
    b.call(his_cq());
    assert_eq!(asked(&mut b), (vec![HZ], vec![]));
}

// Factor: offsetMessage=exception
// Proves: TC-039-009-P
#[test]
fn a_call_on_a_message_to_the_shack_and_a_hound_s_call_keep_the_tx_offset() {
    let mut b = Bench::new();
    b.call(to_me("-12"));
    assert_eq!(asked(&mut b), (vec![HZ], vec![]));
    let mut b = Bench::under(Activity::Hound);
    b.call(his_cq());
    assert_eq!(asked(&mut b), (vec![HZ], vec![]));
}

// Factor: trigger=busyMove, holdTxOn=true; from the requirement
// Factor: trigger=busyMove, underAuto=true; from the requirement
// Proves: TC-039-009-P
#[test]
fn a_busy_other_station_moves_the_tx_offset_with_hold_tx_and_under_auto_too() {
    let held = |s: &mut Start| s.settings[3] = SettingChange::HoldTx(true);
    let auto = |s: &mut Start| s.values.auto_on = true;
    for mut b in [called(slots(), held), called(slots(), auto)] {
        b.hear(standard(OTHER, HIS, "-12").hz(1500.0));
        assert_eq!(asked(&mut b), (vec![], vec![2000.0]));
    }
}
