//! TC-124-002 'A worked exact entry reported, a pattern kept', verifying CL-124-03.
//!
//! Base run: the wanted list holds the exact entry K1ABC, added at 11:00:00; the shack log's
//! records change by a QSO with K1ABC from 11:30:00 to 11:31:30.

mod common;

use common::*;
use wsjt_rust_ranking::settings::WantedWorked;
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_ranking::SettingsAttribute;

const ADDED: i64 = T0 - 60 * MINUTE_MS;

fn base() -> Setup {
    Setup {
        wanted: vec![wanted("K1ABC", ADDED)],
        ..Setup::default()
    }
}

fn logged(setup: Setup, record: ShackLogRecord) -> Vec<WantedWorked> {
    let mut bench = Bench::start(setup);
    bench.log(|l| l.records.push(record));
    bench.wanted_worked()
}

fn worked(pattern: &str) -> WantedWorked {
    WantedWorked {
        pattern: pattern.into(),
    }
}

/// A QSO with K1ABC that started at this time on the day of T0; the record names no end.
fn k1abc_from(time_on: &str) -> ShackLogRecord {
    rec("K1ABC", Some("20m"), T0_DATE, time_on)
}

/// The QSO of the base run, which starts and ends after the entry was added.
fn k1abc_after() -> ShackLogRecord {
    k1abc_from("113000").ended(T0_DATE, "113130")
}

// Proves: TC-124-002-P
#[test]
fn qso_with_an_exact_entry_after_it_was_added_is_reported() {
    assert_eq!(logged(base(), k1abc_after()), vec![worked("K1ABC")]);
}

// Factor: listEntry=exactWorkedBeforeAdded
// Proves: TC-124-002-N
#[test]
fn qso_that_ended_a_second_before_the_entry_was_added_is_not_reported() {
    let record = k1abc_from("105800").ended(T0_DATE, "105959");
    assert!(logged(base(), record).is_empty());
}

// Factor: listEntry=exactStartedBeforeEndedAfter
// Proves: TC-124-002-P
#[test]
fn qso_that_started_before_and_ended_after_the_adding_is_reported() {
    let record = k1abc_from("105800").ended(T0_DATE, "110030");
    assert_eq!(logged(base(), record), vec![worked("K1ABC")]);
}

// Factor: listEntry=exactStartedBeforeEndedAfter, the end at the second of addedUTCMs
// Proves: TC-124-002-E
#[test]
fn qso_that_ended_at_the_moment_the_entry_was_added_is_reported() {
    let record = k1abc_from("105800").ended(T0_DATE, "110000");
    assert_eq!(logged(base(), record), vec![worked("K1ABC")]);
}

// Factor: listEntry=exactWithoutEndStartedAfter
// Proves: TC-124-002-P
#[test]
fn record_without_an_end_that_started_after_the_adding_is_reported() {
    assert_eq!(logged(base(), k1abc_from("113000")), vec![worked("K1ABC")]);
}

// Factor: listEntry=a record without an end that starts before the entry was added
// Proves: TC-124-002-N
#[test]
fn record_without_an_end_that_started_before_the_adding_is_not_reported() {
    assert!(logged(base(), k1abc_from("105959")).is_empty());
}

// Factor: listEntry=exactWorked and exactWorkedBeforeAdded, dates in January and April, over midnight
// Proves: TC-124-002-E
#[test]
fn qso_end_is_compared_with_the_moment_added_on_dates_outside_december() {
    // (the entry added at, the record's start and end, reported)
    let noon = utc_ms(2027, 1, 10, 12, 0, 0);
    let midnight = utc_ms(2027, 1, 10, 0, 0, 0);
    let april = utc_ms(2026, 4, 15, 12, 0, 0);
    let rows = [
        (noon, ("20270109", "115800"), ("20270109", "120000"), false),
        (noon, ("20270110", "115800"), ("20270110", "120000"), true),
        (april, ("20260415", "115800"), ("20260415", "120000"), true),
        (april, ("20260415", "115800"), ("20260415", "115959"), false),
        (
            midnight,
            ("20270109", "235900"),
            ("20270110", "000030"),
            true,
        ),
    ];
    for (added, (date, time_on), (date_off, time_off), reported) in rows {
        let setup = Setup {
            wanted: vec![wanted("K1ABC", added)],
            ..Setup::default()
        };
        let record = rec("K1ABC", Some("20m"), date, time_on).ended(date_off, time_off);
        let expected = if reported {
            vec![worked("K1ABC")]
        } else {
            vec![]
        };
        assert_eq!(logged(setup, record), expected, "{date_off} {time_off}");
    }
}

// Factor: listEntry=exactWorkedWithSuffix
// Proves: TC-124-002-N
#[test]
fn qso_with_the_callsign_and_a_suffix_leaves_the_exact_entry() {
    let record = rec("K1ABC/P", Some("20m"), T0_DATE, "113000");
    assert!(logged(base(), record).is_empty());
}

// Factor: listEntry=patternWorked
// Proves: TC-124-002-N
#[test]
fn pattern_is_never_reported() {
    let setup = Setup {
        wanted: vec![wanted("K1*", ADDED)],
        ..base()
    };
    assert!(logged(setup, k1abc_after()).is_empty());
}

// Factor: trigger=wantedListChanged
// Proves: TC-124-002-P
#[test]
fn changed_wanted_list_reports_an_entry_already_worked() {
    let setup = Setup {
        wanted: vec![],
        records: vec![k1abc_after()],
        ..base()
    };
    let mut bench = Bench::start(setup);
    assert!(bench.wanted_worked().is_empty());
    bench.settings(SettingsAttribute::WantedList, |s| {
        s.wanted_list = vec![wanted("K1ABC", ADDED)]
    });
    assert_eq!(bench.wanted_worked(), vec![worked("K1ABC")]);
}

// Factor: trigger=shackStart
// Proves: TC-124-002-N
#[test]
fn shack_start_with_the_qso_and_the_entry_already_held_reports_nothing() {
    let setup = Setup {
        records: vec![k1abc_after()],
        ..base()
    };
    let mut bench = Bench::start(setup);
    // A period evaluated after the start: ranking has read the records and the wanted list.
    bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    assert!(
        bench.wanted_worked().is_empty(),
        "{:?}",
        bench.wanted_worked()
    );
}

// Factor: listEntry=exactWorked on another band, in another mode, by another station
// Proves: TC-124-002-E
#[test]
fn qso_on_any_band_in_any_mode_by_any_station_counts() {
    let mut record = rec("K1ABC", Some("40m"), T0_DATE, "113000").ft4();
    record.station_callsign = Some("HB9XYZ".into());
    assert_eq!(logged(base(), record), vec![worked("K1ABC")]);
}

// Factor: trigger=recordsChanged again, then the entry taken off
// Proves: TC-124-002-E
#[test]
fn reported_at_each_change_while_on_the_list_and_not_after() {
    let mut bench = Bench::start(base());
    bench.log(|l| l.records.push(k1abc_after()));
    bench.log(|l| l.records.push(rec("W1AW", Some("20m"), T0_DATE, "114000")));
    assert_eq!(
        bench.wanted_worked(),
        vec![worked("K1ABC"), worked("K1ABC")]
    );

    bench.settings(SettingsAttribute::WantedList, |s| s.wanted_list.clear());
    bench.log(|l| l.records.push(rec("W2XYZ", Some("20m"), T0_DATE, "115000")));
    assert_eq!(
        bench.wanted_worked().len(),
        2,
        "no report once the entry is off the list"
    );
}
