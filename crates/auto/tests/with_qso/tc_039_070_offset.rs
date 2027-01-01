use wsjt_rust_settings::OperatingMode;

use crate::bench::*;

const FT8_SIGNAL_HZ: i64 = OperatingMode::Ft8.properties().signal_width_hz;

// Auto must move between unanswered calls and clear an occupied offset without losing the QSO.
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

    let mut overlap = cq(OTHER).unranked();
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
