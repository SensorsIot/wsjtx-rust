use super::*;

#[test]
fn a_value_comes_once_a_second_has_passed_and_stays_until_the_next() {
    let mut level = Level::default();
    level.start(PassedTimeMs(0));
    level.take(&[0.1; 1200], PassedTimeMs(999));
    assert_eq!(level.value_db(), None);
    // The mean power of both blocks: 10 log10(0.005 * 32768^2) is 67.3 dB.
    level.take(&[0.0; 1200], PassedTimeMs(1000));
    assert_eq!(level.value_db(), Some(67));
    assert_eq!(level.mark(), None);
    level.take(&[0.0; 1200], PassedTimeMs(1999));
    assert_eq!(level.value_db(), Some(67));
    level.take(&[0.0; 1200], PassedTimeMs(2000));
    assert_eq!(
        (level.value_db(), level.mark()),
        (Some(0), Some(LevelMark::Low))
    );
}

#[test]
fn full_scale_is_the_highest_value() {
    let mut level = Level::default();
    level.take(&[1.0, -1.0], PassedTimeMs(0));
    level.take(&[1.0, -1.0], PassedTimeMs(1000));
    assert_eq!(
        (level.value_db(), level.mark()),
        (Some(90), Some(LevelMark::High))
    );
    level.halt();
    assert_eq!((level.value_db(), level.mark()), (None, None));
}
