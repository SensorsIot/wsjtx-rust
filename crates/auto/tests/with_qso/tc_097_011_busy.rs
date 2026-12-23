//! TC-097-011 "The busy station". Base run: the other station stays in another QSO, and no call
//! meanwhile counts.

use wsjt_rust_settings::AutoKeys;

use crate::bench::*;

/// Auto has called HIS, one call has gone unanswered, and three more while he is busy; a move comes
/// at each second unanswered call.
fn busy_for_three_calls() -> Bench {
    let mut b = Bench::new(AutoKeys {
        move_every_no_reports: 2,
        ..keys()
    });
    b.list(vec![cq(HIS)]);
    b.round(vec![]);
    assert_eq!(b.remaining(), 2);
    b.asked();
    b.round(vec![heard(standard(OTHER, HIS, "-10")).unranked()]);
    b.round(vec![]);
    b.round(vec![heard(standard(OTHER, HIS, "-10")).unranked()]);
    b
}

// Proves: TC-097-011-P
#[test]
fn while_he_is_busy_no_call_counts_and_none_moves_the_tx_offset() {
    let mut b = busy_for_three_calls();
    assert_eq!(b.remaining(), 2);
    assert_eq!(b.asked(), []);
    assert_eq!(b.other().as_deref(), Some(HIS));
}

// Factor: pauseEnd=busyEnded
// Proves: TC-097-011-P
#[test]
fn once_he_is_not_busy_the_counts_go_on_from_where_they_stood() {
    let mut b = busy_for_three_calls();
    b.round(vec![cq(HIS)]);
    assert_eq!(b.remaining(), 1);
    let asked = b.asked();
    assert!(matches!(asked[..], [Asked::TxOffset(_)]), "{asked:?}");
    b.round(vec![]);
    assert_eq!(b.asked(), [Asked::Halt]);
}
