//! TC-039-059 "Auto's status at its start and at each change". Base run: each value of the status
//! changes as the rule that keeps it says.

use wsjt_rust_auto::{LeaveCount, LeaveReason, Leaving, RetryPause, WaitReason};
use wsjt_rust_qso::TxChoice;

use crate::bench::*;

// Proves: TC-039-059-P
#[test]
fn each_value_of_the_status_follows_what_auto_does() {
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS)]);
    let choice = TxChoice {
        tx_offset_hz: TX,
        level_db: None,
    };
    assert_eq!(b.auto.tx_choice(), Some(choice), "kept, by nearness");
    let count = |remaining| {
        Some(LeaveCount {
            remaining,
            staying: false,
        })
    };
    assert_eq!(b.auto.leave_count(), count(3));
    b.round(vec![]);
    assert_eq!(b.auto.leave_count(), count(2));
    b.round(vec![]);
    assert_eq!(b.auto.left(), None);
    let left_at = b.round(vec![]);
    assert_eq!(b.auto.leave_count(), None, "no QSO is in progress");
    let left = Leaving {
        other_callsign: HIS.into(),
        leave_reason: LeaveReason::Repetitions,
    };
    assert_eq!(b.auto.left(), Some(&left));
    let pause = RetryPause {
        other_callsign: HIS.into(),
        band: Some(BAND.into()),
        operating_mode: Ft8,
        end_ms: T0 + left_at + keys().retry_minutes * MINUTES,
    };
    assert_eq!(b.auto.retry_pauses(), [pause]);
    assert_eq!(b.auto.wait_reason(), None);
    b.set_receive_ready(false);
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoReceive));
    b.set_receive_ready(true);
    assert_eq!(b.auto.wait_reason(), None);
}

// Factor: trigger=atAutoStart
// Proves: TC-039-059-P
#[test]
fn every_value_is_absent_or_empty_when_auto_starts() {
    let b = Bench::new(cq_keys());
    assert_eq!(b.auto.wait_reason(), None);
    assert_eq!(b.auto.left(), None);
    assert_eq!(b.auto.retry_pauses(), []);
    assert_eq!(b.auto.leave_count(), None);
    assert_eq!(b.auto.cq_pause_left(), None);
    assert_eq!(b.auto.tx_choice(), None);
}

// Factor: trigger=atAutoStartWithReason
// Proves: TC-039-059-P
#[test]
fn a_reason_that_holds_when_auto_starts_is_named_at_once() {
    let b = Bench::with(keys(), |_| {}, |v| v.receive_ready = false, |_| {});
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoReceive));
}
