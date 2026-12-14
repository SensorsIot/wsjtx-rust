use super::*;

fn period(first_number: u32, next_number: u32) -> PeriodDecoded {
    PeriodDecoded {
        period_start_ms: 0,
        first_number,
        next_number,
        complete: true,
        transmit_period: false,
        decoded_late: false,
    }
}

#[test]
fn a_message_numbered_inside_the_period_without_a_drop_is_of_its_span() {
    let latest = Some((period(1, 3), 0));
    assert!(in_span(latest, 0, 1));
    assert!(in_span(latest, 0, 2));
    assert!(!in_span(latest, 0, 0));
    assert!(!in_span(latest, 0, 3));
}

#[test]
fn a_message_kept_after_a_drop_is_not_of_the_earlier_periods_span() {
    let latest = Some((period(0, 2), 0));
    assert!(!in_span(latest, 1, 0));
    assert!(!in_span(latest, 1, 1));
}

#[test]
fn without_a_period_no_message_is_of_a_span() {
    assert!(!in_span(None, 0, 0));
}
