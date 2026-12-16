use super::*;

#[test]
fn a_period_takes_a_change_nine_seconds_after_it() {
    let mut dial = Dial::default();
    assert!(dial.set(Some(14.074e6), OperatingMode::Ft8, PassedTimeMs(0)));
    assert_eq!(dial.decoder_run_made(), Some(14.074e6));
    dial.advance(PassedTimeMs(9000));
    assert!(dial.set(Some(7.074e6), OperatingMode::Ft8, PassedTimeMs(20_000)));
    dial.advance(PassedTimeMs(28_999));
    assert_eq!(dial.decoder_run_made(), Some(14.074e6));
    assert!(dial.is_other_than(Some(14.074e6)));
    dial.advance(PassedTimeMs(29_000));
    assert_eq!(dial.decoder_run_made(), Some(7.074e6));
    assert!(!dial.is_other_than(Some(7.074e6)));
}

#[test]
fn a_take_after_an_earlier_change_takes_the_last_one() {
    let mut dial = Dial::default();
    assert!(dial.set(Some(14.074e6), OperatingMode::Ft8, PassedTimeMs(0)));
    assert!(dial.set(Some(7.074e6), OperatingMode::Ft8, PassedTimeMs(1000)));
    dial.advance(PassedTimeMs(9000));
    assert_eq!(dial.decoder_run_made(), Some(7.074e6));
}

#[test]
fn an_absence_is_neither_a_change_nor_another_one() {
    let mut dial = Dial::default();
    assert!(dial.set(Some(14.074e6), OperatingMode::Ft4, PassedTimeMs(0)));
    assert!(!dial.set(None, OperatingMode::Ft4, PassedTimeMs(10)));
    assert!(!dial.is_other_than(Some(7.074e6)));
    assert!(!dial.set(Some(14.074e6), OperatingMode::Ft4, PassedTimeMs(20)));
    assert!(!dial.is_other_than(None));
}
