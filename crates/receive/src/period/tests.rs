use super::*;

#[test]
fn samples_keep_their_places_and_full_scale_is_limited() {
    let mut period = Period::new(0, OperatingMode::Ft4, 89_998, ClockCorrectionMs(0));
    period.take(&[0.5, -1.0, 1.0, 0.25]);
    assert_eq!(period.next_place, 90_002);
    assert_eq!(&period.audio()[89_997..], [0, 16_384, -32_768]);
    assert_eq!(period.audio().len(), 90_000);
}

#[test]
fn the_numbers_span_the_messages_written() {
    let mut period = Period::new(0, OperatingMode::Ft8, 0, ClockCorrectionMs(0));
    period.written(4);
    period.written(5);
    assert_eq!(period.numbers, Some((4, 6)));
}
