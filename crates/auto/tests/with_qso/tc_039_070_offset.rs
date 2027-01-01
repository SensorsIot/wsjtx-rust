use wsjt_rust_settings::OperatingMode;

use crate::bench::*;

const FT8_SIGNAL_HZ: i64 = OperatingMode::Ft8.properties().signal_width_hz;

// Auto must move between UnansweredCalls and clear an occupied offset without losing the QSO.
// Proves: TC-039-070
#[test]
fn a_move_for_an_unanswered_call_then_interference_after_progress() {
    let mut strategy = keys();
    strategy.move_every_no_psk_spots = 1;
    let mut b = Bench::new(strategy);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.auto.tx_choice(), None);

    b.round(vec![]);
    let moved = b
        .auto
        .tx_choice()
        .expect("a move after the first call")
        .tx_offset_hz;
    assert!((moved - TX).abs() >= FT8_SIGNAL_HZ);
    assert_eq!(b.asked(), [Asked::TxOffset(moved as f64)]);

    let mut overlap = cq(OTHER).not_called();
    overlap.message.frequency_hz = moved as f64;
    b.round(vec![to_me("-12"), overlap.clone()]);
    assert_eq!(b.asked(), [], "our last message got through");

    b.round(vec![overlap]);
    let clear = b
        .auto
        .tx_choice()
        .expect("a move off the other signal")
        .tx_offset_hz;
    assert!((clear - moved).abs() >= FT8_SIGNAL_HZ);
    assert_eq!(b.asked(), [Asked::TxOffset(clear as f64)]);
    assert_eq!(b.other().as_deref(), Some(HIS));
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
