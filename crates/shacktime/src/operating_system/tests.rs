use super::*;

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
