use super::*;

#[test]
fn the_waveform_lasts_the_frame() {
    for (mode, receive_mode) in [
        (OperatingMode::Ft8, wsjt_rust_receive::OperatingMode::Ft8),
        (OperatingMode::Ft4, wsjt_rust_receive::OperatingMode::Ft4),
    ] {
        let tones =
            wsjt_rust_receive::tones(receive_mode, &[false; wsjt_rust_receive::MESSAGE_BITS]);
        let samples = wsjt_rust_receive::waveform(receive_mode, &tones, 1500.0, 48_000);
        assert_eq!(
            samples.len() as i64,
            timing(mode).frame_ms * SAMPLES_PER_MS,
            "{mode:?}"
        );
    }
}

#[test]
fn the_window_closes_at_its_percentage_or_with_the_waveform() {
    let ft8 = timing(OperatingMode::Ft8);
    assert!(ft8.may_start(11_249));
    assert!(!ft8.may_start(11_250));
    let ft4 = timing(OperatingMode::Ft4);
    assert!(ft4.may_start(5339));
    assert!(!ft4.may_start(5340));
}

#[test]
fn periods_start_at_whole_multiples_also_before_1970() {
    let period = Period::at(OperatingMode::Ft4, 22_499);
    assert_eq!(
        (period.start_ms, period.parity()),
        (15_000, PeriodParity::Even)
    );
    let period = Period::at(OperatingMode::Ft4, 22_500);
    assert_eq!(
        (period.start_ms, period.parity()),
        (22_500, PeriodParity::Odd)
    );
    let period = Period::at(OperatingMode::Ft8, -1);
    assert_eq!(
        (period.start_ms, period.parity()),
        (-15_000, PeriodParity::Odd)
    );
}

#[test]
fn neighbouring_periods_do_not_overlap() {
    let ft8 = Period::at(OperatingMode::Ft8, 0);
    assert!(ft8.overlaps(&Period::at(OperatingMode::Ft4, 14_999)));
    assert!(!ft8.overlaps(&Period::at(OperatingMode::Ft4, 15_000)));
    assert!(!ft8.overlaps(&Period::at(OperatingMode::Ft8, -1)));
}

#[test]
fn the_percentage_is_rounded_down() {
    assert_eq!(period_gone_pct(OperatingMode::Ft8, 15_149), 0);
    assert_eq!(period_gone_pct(OperatingMode::Ft8, 15_150), 1);
    assert_eq!(period_gone_pct(OperatingMode::Ft8, 29_999), 99);
}
