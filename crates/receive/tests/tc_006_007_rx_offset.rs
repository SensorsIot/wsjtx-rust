//! TC-006-007: the Rx offset kept, and changed as the QSO and the waterfall ask for it (CL-006-10).
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::Bench;
use wsjt_rust_receive::rx_offset_range::{MAXIMUM_HZ, MINIMUM_HZ};
use wsjt_rust_receive::SetRxOffset;

/// The Rx offset at the shack's start without a stored one (CL-006-10).
const WITHOUT_STORED_HZ: i64 = 1500;

#[derive(Debug, Clone, Copy, PartialEq)]
enum AskedBy {
    Waterfall,
    Qso,
}
use AskedBy::{Qso, Waterfall};

/// Asks for this frequency, and gives the Rx offset after it.
fn asked(b: &mut Bench, by: AskedBy, frequency_hz: f64) -> i64 {
    let request = SetRxOffset { frequency_hz };
    match by {
        Waterfall => b.receive.set_rx_offset_by_waterfall(request),
        Qso => b.receive.set_rx_offset_by_qso(request),
    }
    b.receive.rx_offset_hz()
}

fn under_auto(auto_on: bool) -> Bench {
    let mut b = Bench::stored(Some(1200), |w| w.auto_on = auto_on);
    b.start_audio();
    b
}

// Proves: TC-006-007-P
#[test]
fn stored_offset_stands_until_the_waterfall_asks_for_another() {
    let mut b = under_auto(false);
    assert_eq!(b.receive.rx_offset_hz(), 1200);
    assert_eq!(asked(&mut b, Waterfall, 1800.0), 1800);
    assert_eq!(asked(&mut b, Waterfall, 700.0), 700);
    b.feed_silence(common::samples_of_ms(16_000));
    assert_eq!(b.receive.rx_offset_hz(), 700, "the last one taken stands");
}

// Factor: askedBy=qso, underAuto=true
// Proves: TC-006-007-P
#[test]
fn request_of_the_qso_is_taken_under_auto() {
    let mut b = under_auto(true);
    assert_eq!(asked(&mut b, Qso, 1800.0), 1800);
}

// Factor: underAuto=true
// Proves: TC-006-007-N
#[test]
fn request_of_the_waterfall_is_refused_under_auto() {
    let mut b = under_auto(true);
    assert_eq!(asked(&mut b, Waterfall, 1800.0), 1200);
    b.set(|w| w.auto_on = false);
    assert_eq!(asked(&mut b, Waterfall, 1800.0), 1800);
}

// Factor: frequencyAsked=outsideRange
// Factor: frequencyAsked=outsideRange, askedBy=qso; from the requirement
// Proves: TC-006-007-N
#[test]
fn frequency_beyond_the_range_is_refused() {
    let mut b = under_auto(false);
    for by in [Waterfall, Qso] {
        for beyond in [MINIMUM_HZ - 1, MAXIMUM_HZ + 1, 0, -300] {
            assert_eq!(asked(&mut b, by, beyond as f64), 1200, "{by:?} {beyond}");
        }
    }
}

// Factor: storedOffset=belowRange
// Factor: storedOffset=aboveRange
// Factor: no offset is stored; from the requirement
// Factor: the ends of the range are stored; from the requirement
// Proves: TC-006-007-E
#[test]
fn offset_at_the_start_is_the_stored_one_brought_into_the_range() {
    let rows = [
        (Some(100), MINIMUM_HZ),
        (Some(9000), MAXIMUM_HZ),
        (None, WITHOUT_STORED_HZ),
        (Some(MINIMUM_HZ), MINIMUM_HZ),
        (Some(MAXIMUM_HZ), MAXIMUM_HZ),
    ];
    for (stored, expected) in rows {
        let b = Bench::stored(stored, |_| ());
        assert_eq!(b.receive.rx_offset_hz(), expected, "{stored:?}");
    }
}

// Factor: base run, at the edges of the rounding and of the range; from the requirement
// Proves: TC-006-007-E
#[test]
fn frequency_is_rounded_to_whole_hz_before_the_range_decides() {
    let (low, high) = (MINIMUM_HZ, MAXIMUM_HZ);
    let rows = [
        (1500.4, 1500),
        (1500.5, 1501),
        (low as f64, low),
        (low as f64 - 0.5, low),
        (low as f64 - 0.6, 1200),
        (high as f64, high),
        (high as f64 + 0.4, high),
        (high as f64 + 0.5, 1200),
    ];
    for (frequency, expected) in rows {
        let mut b = under_auto(false);
        assert_eq!(
            asked(&mut b, Waterfall, frequency),
            expected,
            "{frequency} Hz"
        );
    }
}

// Factor: base run, receive not ready; from the requirement
// Proves: TC-006-007-E
#[test]
fn request_is_taken_while_receive_is_not_ready() {
    let mut b = Bench::new();
    assert!(!b.receive.receive_ready());
    assert_eq!(asked(&mut b, Waterfall, 1800.0), 1800);
    assert_eq!(asked(&mut b, Qso, 900.0), 900);
}
