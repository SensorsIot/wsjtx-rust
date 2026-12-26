use super::*;

const FT8: OperatingMode = OperatingMode::Ft8;

/// A source from 0 on, tuned before it, with a flat noise of 40 dB in the periods named.
fn heard(periods: &[i64]) -> FreeSlots {
    let mut slots = FreeSlots::new(FT8);
    slots.dial_changed(-1000);
    slots.source_sample(SampleTime(0));
    for period in periods {
        slots.row(period * 15_000, &[40; DETAILED_LEVELS]);
    }
    slots
}

fn at<'a>(now_ms: i64, transmitted: &'a TransmitPeriods) -> Build<'a> {
    Build {
        now_ms,
        receives_in: PeriodParity::Even,
        transmitted,
    }
}

#[test]
fn a_quiet_band_is_one_slot_once_a_period_counts() {
    let transmitted = TransmitPeriods::default();
    let slots = heard(&[0]);
    let before = slots.build(&at(14_999, &transmitted));
    assert!(before.slots.is_empty());
    assert!(before.grid_offsets.iter().all(|o| o.level_db.is_none()));
    let after = slots.build(&at(15_000, &transmitted));
    let whole = FreeSlot {
        lo_hz: 300,
        hi_hz: 2700,
    };
    assert_eq!(after.slots, [whole]);
    assert_eq!(after.grid_offsets.len(), 236);
    // The floor lies 0.65 dB above the lowest levels.
    assert!(after.grid_offsets.iter().all(|o| o.level_db == Some(-1)));
}

#[test]
fn a_decoded_station_keeps_what_its_signal_overlaps_and_nothing_more() {
    let transmitted = TransmitPeriods::default();
    let mut slots = heard(&[0]);
    slots.station_decoded(0, 1000.0);
    let built = slots.build(&at(15_000, &transmitted));
    let ends: Vec<(i64, i64)> = built.slots.iter().map(|s| (s.lo_hz, s.hi_hz)).collect();
    assert_eq!(ends, [(300, 1000), (1050, 2700)]);
}

#[test]
fn a_period_counts_while_in_progress_only_when_it_is_complete() {
    let transmitted = TransmitPeriods::default();
    let mut slots = heard(&[0, 2]);
    assert!(!slots.counts(30_000, &at(44_000, &transmitted)));
    slots.period_complete(30_000);
    assert!(slots.counts(30_000, &at(44_000, &transmitted)));
    assert!(slots.counts(0, &at(44_000, &transmitted)));
}

#[test]
fn a_gap_is_filled_by_no_older_period() {
    let mut transmitted = TransmitPeriods::default();
    let slots = heard(&[0, 2, 4, 6, 8]);
    let now = 9 * 15_000;
    assert!(!slots.counts(0, &at(now, &transmitted)));
    transmitted.mark(60_000, FT8);
    assert!(!slots.counts(60_000, &at(now, &transmitted)));
    assert!(!slots.counts(0, &at(now, &transmitted)));
    assert!(slots.counts(30_000, &at(now, &transmitted)));
}

#[test]
fn no_period_counts_from_before_a_change_of_the_dial() {
    let transmitted = TransmitPeriods::default();
    let mut slots = heard(&[0, 2]);
    slots.dial_changed(1);
    assert!(!slots.counts(0, &at(46_000, &transmitted)));
    assert!(slots.counts(30_000, &at(46_000, &transmitted)));
}

#[test]
fn the_other_parity_is_judged_only_while_none_of_the_first_counts() {
    let mut transmitted = TransmitPeriods::default();
    let mut slots = heard(&[1]);
    assert!(!slots.counts(15_000, &at(29_999, &transmitted)), "not due");
    assert!(slots.counts(15_000, &at(30_000, &transmitted)));
    assert_eq!(slots.build(&at(30_000, &transmitted)).slots.len(), 1);

    slots.station_decoded(15_000, 1000.0);
    slots.row(30_000, &[40; DETAILED_LEVELS]);
    let of_other = slots.build(&at(44_999, &transmitted));
    assert_eq!(of_other.slots.len(), 2, "the station of the other parity");
    assert!(!slots.counts(15_000, &at(45_000, &transmitted)));
    assert!(slots.counts(30_000, &at(45_000, &transmitted)));
    let of_first = slots.build(&at(45_000, &transmitted));
    assert_eq!(of_first.slots.len(), 1, "the two are not mixed");

    transmitted.mark(30_000, FT8);
    assert!(slots.counts(15_000, &at(45_000, &transmitted)));
}

#[test]
fn the_period_in_progress_of_the_other_parity_counts_once_complete() {
    let transmitted = TransmitPeriods::default();
    let mut slots = heard(&[1]);
    slots.period_complete(15_000);
    assert!(slots.counts(15_000, &at(29_000, &transmitted)));
}
