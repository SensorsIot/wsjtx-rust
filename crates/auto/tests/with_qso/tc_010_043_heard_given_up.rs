//! TC-010-043 'An OtherStation that hears the shack given up after leaveCalls UnansweredCalls',
//! verifying CL-010-45 of the QSO.

use wsjt_rust_qso::{LeaveReason, Leaving};

use crate::bench::*;

// Even an OtherStation that hears us must not tie up the transmitter by failing to answer.
// Proves: TC-010-043
#[test]
fn a_silent_station_that_hears_the_shack_is_given_up_at_the_call_that_reaches_leave_calls() {
    let mut b = Bench::with(
        keys(),
        |s| s.values.heard_by = Some(vec![HIS.into()]),
        |_| {},
        |_| {},
    );
    let leave_calls = keys().leave_calls.expect("leaveCalls");
    b.list(vec![cq(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS), "inconclusive: called");

    for call in 1..leave_calls {
        b.round(vec![cq(HIS)]);
        assert_eq!(
            b.ends(),
            [false; 0],
            "unanswered call {call} of {leave_calls}"
        );
        assert_eq!(b.other().as_deref(), Some(HIS));
        assert_eq!(b.left(), None);
    }
    b.round(vec![cq(HIS)]);
    assert_eq!(b.ends(), [false], "given up at call {leave_calls}");
    let left = Leaving {
        other_callsign: HIS.into(),
        leave_reason: LeaveReason::Repetitions,
    };
    assert_eq!(b.left(), Some(left));
}
