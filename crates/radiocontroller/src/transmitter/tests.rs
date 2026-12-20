use super::*;

#[test]
fn the_shift_is_the_offset_rounded_down_to_500_less_1500() {
    let shift = |offset| shift_hz(SplitOperation::Rig, offset);
    assert_eq!(shift(499.9), -1500);
    assert_eq!(shift(500.0), -1000);
    assert_eq!(shift(1500.0), 0);
    assert_eq!(shift(1999.9), 0);
    assert_eq!(shift(2000.0), 500);
    assert_eq!(shift_hz(SplitOperation::FakeIt, 2750.0), 1000);
    assert_eq!(shift_hz(SplitOperation::NoSplit, 2750.0), 0);
}
