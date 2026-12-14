//! TC-124-002 'A worked exact entry reported, a pattern kept', verifying CL-124-03.
//!
//! Base run: the wanted list holds the exact entry K1ABC, added at 11:00:00; the shack log's
//! records change by a QSO with K1ABC that starts at 11:30:00.

mod common;

use common::*;
use wstx_ranking::settings::WantedWorked;
use wstx_ranking::shack_log::ShackLogRecord;
use wstx_ranking::{SettingsAttribute, WorkedBeforeAttribute};

const ADDED: i64 = T0 - 60 * MINUTE_MS;

fn base() -> Setup {
    Setup {
        wanted: vec![wanted("K1ABC", ADDED)],
        ..Setup::default()
    }
}

fn logged(setup: Setup, record: ShackLogRecord) -> Vec<WantedWorked> {
    let mut bench = Bench::start(setup);
    bench.log(WorkedBeforeAttribute::Records, |l| l.records.push(record));
    bench.wanted_worked()
}

fn worked(pattern: &str) -> WantedWorked {
    WantedWorked {
        pattern: pattern.into(),
    }
}

fn k1abc_at(time_on: &str) -> ShackLogRecord {
    rec("K1ABC", Some("20m"), T0_DATE, time_on)
}

// Proves: TC-124-002-P
#[test]
fn qso_with_an_exact_entry_after_it_was_added_is_reported() {
    assert_eq!(logged(base(), k1abc_at("113000")), vec![worked("K1ABC")]);
}

// Factor: listEntry=exactWorkedBeforeAdded
// Proves: TC-124-002-N
#[test]
fn qso_that_started_before_the_entry_was_added_is_not_reported() {
    assert!(logged(base(), k1abc_at("105959")).is_empty());
}

// Factor: listEntry=exactWorked at the second of addedUTCMs
// Proves: TC-124-002-E
#[test]
fn qso_that_starts_at_the_moment_the_entry_was_added_is_reported() {
    assert_eq!(logged(base(), k1abc_at("110000")), vec![worked("K1ABC")]);
}

// Factor: listEntry=exactWorked and exactWorkedBeforeAdded, dates in January and April
// Proves: TC-124-002-E
#[test]
fn qso_start_is_compared_with_the_moment_added_on_dates_outside_december() {
    // (the entry added at, the record's qso_date and time_on, reported)
    let rows = [
        (utc_ms(2027, 1, 10, 12, 0, 0), "20270109", "120000", false),
        (utc_ms(2027, 1, 10, 12, 0, 0), "20270110", "120000", true),
        (utc_ms(2026, 4, 15, 12, 0, 0), "20260415", "120000", true),
        (utc_ms(2026, 4, 15, 12, 0, 0), "20260415", "115959", false),
    ];
    for (added, date, time_on, reported) in rows {
        let setup = Setup {
            wanted: vec![wanted("K1ABC", added)],
            ..Setup::default()
        };
        let record = rec("K1ABC", Some("20m"), date, time_on);
        let expected = if reported {
            vec![worked("K1ABC")]
        } else {
            vec![]
        };
        assert_eq!(logged(setup, record), expected, "{date} {time_on}");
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
    assert!(logged(setup, k1abc_at("113000")).is_empty());
}

// Factor: trigger=wantedListChanged
// Proves: TC-124-002-P
#[test]
fn changed_wanted_list_reports_an_entry_already_worked() {
    let setup = Setup {
        wanted: vec![],
        records: vec![k1abc_at("113000")],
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
        records: vec![k1abc_at("113000")],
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

// Factor: trigger=logReadyChanged
// Proves: TC-124-002-N
#[test]
fn shack_log_becoming_ready_reports_nothing() {
    let setup = Setup {
        log_ready: false,
        records: vec![k1abc_at("113000")],
        ..base()
    };
    let mut bench = Bench::start(setup);
    bench.log(WorkedBeforeAttribute::LogReady, |l| l.log_ready = true);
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
    bench.log(WorkedBeforeAttribute::Records, |l| {
        l.records.push(k1abc_at("113000"))
    });
    bench.log(WorkedBeforeAttribute::Records, |l| {
        l.records.push(rec("W1AW", Some("20m"), T0_DATE, "114000"))
    });
    assert_eq!(
        bench.wanted_worked(),
        vec![worked("K1ABC"), worked("K1ABC")]
    );

    bench.settings(SettingsAttribute::WantedList, |s| s.wanted_list.clear());
    bench.log(WorkedBeforeAttribute::Records, |l| {
        l.records.push(rec("W2XYZ", Some("20m"), T0_DATE, "115000"))
    });
    assert_eq!(
        bench.wanted_worked().len(),
        2,
        "no report once the entry is off the list"
    );
}
