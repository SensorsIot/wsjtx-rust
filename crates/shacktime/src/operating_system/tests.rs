use super::*;

#[test]
fn counts_are_rounded_to_whole_ms_outwards() {
    // The count, the frequency, the ms rounded down and rounded up.
    let cases = [
        (0, 10_000_000, 0, 0),
        (1, 10_000_000, 0, 1),
        (9_999, 10_000_000, 0, 1),
        (10_000, 10_000_000, 1, 1),
        (10_001, 10_000_000, 1, 2),
        (1, 3, 333, 334),
        (
            i64::MAX,
            10_000_000,
            922_337_203_685_477,
            922_337_203_685_478,
        ),
    ];
    for (count, frequency, down, up) in cases {
        assert_eq!(ms_rounded_down(count, frequency), down, "{count} down");
        assert_eq!(ms_rounded_up(count, frequency), up, "{count} up");
    }
}

#[test]
fn the_time_of_day_is_rounded_down_on_both_sides_of_the_epoch() {
    // Windows keeps the time of day in steps of 100 ns.
    let step = Duration::from_nanos(100);
    let ms = Duration::from_millis(1);
    let cases = [
        (UNIX_EPOCH, 0),
        (UNIX_EPOCH + ms - step, 0),
        (UNIX_EPOCH + ms, 1),
        (UNIX_EPOCH - step, -1),
        (UNIX_EPOCH - ms, -1),
        (UNIX_EPOCH - ms - step, -2),
    ];
    for (time, expected) in cases {
        assert_eq!(unix_ms_rounded_down(time), expected, "{time:?}");
    }
}

#[test]
fn the_performance_counter_runs_forward() {
    let frequency = performance_frequency();
    let before = performance_counter();
    let after = performance_counter();
    assert!(frequency > 0);
    assert!(before > 0 && after >= before, "{before} then {after}");
}
