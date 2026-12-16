use super::*;

#[test]
fn the_latest_sixteen_are_kept() {
    let mut periods = TransmitPeriods::default();
    for period in 0..17 {
        periods.mark(period * 30_000 + 9000, OperatingMode::Ft8);
    }
    assert!(!periods.contains(0, OperatingMode::Ft8));
    assert!((1..17).all(|p| periods.contains(p * 30_000, OperatingMode::Ft8)));
    assert!(!periods.contains(45_000, OperatingMode::Ft8));
    assert!(periods.contains(37_500, OperatingMode::Ft4));
    assert!(!periods.contains(30_000, OperatingMode::Ft4));
    periods.forget();
    assert!(!periods.contains(30_000, OperatingMode::Ft8));
}
