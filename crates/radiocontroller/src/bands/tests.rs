use super::*;

fn frequencies() -> Vec<WorkingFrequency> {
    [
        ("40m", OperatingMode::Ft8, 7_056_000),
        ("40m", OperatingMode::Ft8, 7_074_000),
        ("40m", OperatingMode::Ft4, 7_047_500),
        ("20m", OperatingMode::Ft8, 14_074_000),
        ("2m", OperatingMode::Ft8, 144_174_000),
    ]
    .into_iter()
    .map(
        |(band, operating_mode, dial_frequency_hz)| WorkingFrequency {
            operating_mode,
            band: band.to_owned(),
            dial_frequency_hz,
        },
    )
    .collect()
}

fn range(low_hz: i64, high_hz: i64) -> FrequencyRange {
    FrequencyRange { low_hz, high_hz }
}

#[test]
fn the_preferred_working_frequency_of_the_band_and_mode_else_the_first_is_the_dial() {
    let f = frequencies();
    // 7.056 MHz stands first, 7.074 MHz is the one WSJT-X marks preferred.
    assert_eq!(dial_of(&f, "40m", OperatingMode::Ft8), Some(7_074_000));
    assert_eq!(dial_of(&f, "40m", OperatingMode::Ft4), Some(7_047_500));
    assert_eq!(dial_of(&f, "20m", OperatingMode::Ft4), None);
    let unmarked = |dial_frequency_hz| WorkingFrequency {
        operating_mode: OperatingMode::Ft8,
        band: "30m".to_owned(),
        dial_frequency_hz,
    };
    let f = [unmarked(10_131_000), unmarked(10_133_000)];
    assert_eq!(dial_of(&f, "30m", OperatingMode::Ft8), Some(10_131_000));
}

#[test]
fn a_dial_is_outside_the_dial_range_or_every_transmit_range() {
    let dial = Some(range(100, 200));
    assert!(!outside_radio(100, dial, &[]));
    assert!(!outside_radio(200, dial, &[]));
    assert!(outside_radio(99, dial, &[]));
    assert!(outside_radio(201, dial, &[]));
    let tx = [range(110, 120), range(150, 160)];
    assert!(!outside_radio(150, dial, &tx));
    assert!(outside_radio(130, dial, &tx));
    assert!(!outside_radio(130, None, &[]));
}

#[test]
fn each_band_is_offered_once_in_the_order_of_its_first_frequency() {
    let offers = offers(
        &frequencies(),
        OperatingMode::Ft8,
        Some(range(0, 54_000_000)),
        &[],
    );
    let shown: Vec<(&str, bool)> = offers
        .iter()
        .map(|o| (o.band.as_str(), o.outside_radio))
        .collect();
    assert_eq!(shown, [("40m", false), ("20m", false), ("2m", true)]);
}

#[test]
fn the_kept_band_else_20m_else_the_first_offered_is_taken_up() {
    let f = frequencies();
    let up = |mode, kept| taken_up(&f, mode, kept);
    let some = |band: &str, dial| Some((band.to_owned(), dial));
    assert_eq!(up(OperatingMode::Ft8, Some("2m")), some("2m", 144_174_000));
    assert_eq!(up(OperatingMode::Ft8, None), some("20m", 14_074_000));
    assert_eq!(up(OperatingMode::Ft4, None), some("40m", 7_047_500));
    assert_eq!(taken_up(&[], OperatingMode::Ft8, Some("20m")), None);
}
