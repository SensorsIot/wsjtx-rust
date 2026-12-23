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
fn a_working_frequency_is_one_of_the_band_and_mode_to_the_hz() {
    let f = frequencies();
    let working = |band, mode, dial| is_working(&f, band, mode, dial);
    assert!(working("40m", OperatingMode::Ft8, 7_056_000.0));
    assert!(!working("40m", OperatingMode::Ft8, 7_056_001.0));
    assert!(!working("40m", OperatingMode::Ft4, 7_056_000.0));
    assert!(!working("20m", OperatingMode::Ft8, 7_056_000.0));
}

#[test]
fn the_offers_of_a_band_stand_together_its_dial_first_and_at_most_one_is_desired() {
    // Another row of 40 m after those of the other bands, still offered with its band.
    let mut f = frequencies();
    f.push(WorkingFrequency {
        operating_mode: OperatingMode::Ft8,
        band: "40m".to_owned(),
        dial_frequency_hz: 7_080_000,
    });
    let desired_of = |band, desired| {
        let dial_range = Some(range(7_060_000, 54_000_000));
        offers(&f, OperatingMode::Ft8, band, desired, dial_range, &[])
    };
    let offered = desired_of(Some("40m"), Some(7_056_000.0));
    let shown: Vec<_> = offered
        .iter()
        .map(|o| {
            (
                o.band.as_str(),
                o.dial_frequency_hz,
                o.outside_radio,
                o.desired,
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("40m", 7_074_000, false, false),
            ("40m", 7_056_000, true, true),
            ("40m", 7_080_000, false, false),
            ("20m", 14_074_000, false, false),
            ("2m", 144_174_000, true, false),
        ]
    );
    for (band, desired) in [
        (None, None),
        (Some("40m"), Some(7_057_000.0)),
        (Some("20m"), Some(7_056_000.0)),
    ] {
        assert!(desired_of(band, desired).iter().all(|o| !o.desired));
    }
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
