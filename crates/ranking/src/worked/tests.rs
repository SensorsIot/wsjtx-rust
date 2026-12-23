use std::sync::Arc;

use super::*;
use crate::settings::CountryFile;

pub(crate) fn record(call: &str, date: &str, band: Option<&str>, mode: &str) -> ShackLogRecord {
    ShackLogRecord {
        call: call.to_string(),
        gridsquare: Some("FN42".to_string()),
        mode: mode.to_string(),
        submode: None,
        rst_sent: None,
        rst_rcvd: None,
        qso_date: date.to_string(),
        time_on: "120000".to_string(),
        qso_date_off: None,
        time_off: None,
        band: band.map(str::to_string),
        freq: None,
        station_callsign: None,
        my_gridsquare: None,
        tx_pwr: None,
        comment: None,
        name: None,
        operator: None,
        prop_mode: None,
        sat_name: None,
        sat_mode: None,
        freq_rx: None,
        stx: None,
        stx_string: None,
        srx: None,
        contest_id: None,
        srx_string: None,
        class: None,
        arrl_sect: None,
        state: None,
        lotw_qsl_sent: "N".to_string(),
        lotw_qslsdate: None,
        lotw_qsl_rcvd: None,
        lotw_qslrdate: None,
        qsl_rcvd: None,
        qslrdate: None,
        qsl_rcvd_via: None,
        eqsl_qsl_rcvd: None,
        eqsl_qslrdate: None,
        app_wsjtrust_contact_id: "id".to_string(),
    }
}

fn empty_file() -> CountryFile {
    CountryFile {
        dxcc_entities: Vec::new(),
        entries: Vec::new(),
    }
}

#[test]
fn dates_and_moments() {
    assert_eq!(date_of_ms(0), "19700101");
    let r = record("K1ABC", "20261214", None, "FT8");
    let start = record_start_ms(&r).unwrap();
    assert_eq!(date_of_ms(start), "20261214");
    assert_eq!(moment_ms("2026-12-14T12:00:00Z"), Some(start));
    let mut short = r.clone();
    short.time_on = "1200".to_string();
    assert_eq!(record_start_ms(&short), Some(start));
    short.qso_date = "2026-12-14".to_string();
    assert_eq!(record_start_ms(&short), None);
}

#[test]
fn the_end_of_a_record_is_its_start_where_it_lacks_one() {
    let mut r = record("K1ABC", "20261214", None, "FT8");
    let start = record_start_ms(&r);
    assert_eq!(record_end_ms(&r), start);
    r.time_off = Some("000130".to_string());
    assert_eq!(record_end_ms(&r), start);
    r.qso_date_off = Some("20261215".to_string());
    assert_eq!(record_end_ms(&r), moment_ms("2026-12-15T00:01:30Z"));
}

#[test]
fn a_record_counts_ever_on_its_band_and_in_its_mode() {
    let file = Arc::new(empty_file());
    let index = CountryIndex::new(&file);
    let records = [record("k1abc", "20261214", Some("20M"), "FT8")];
    let set = WorkedSet::new(&records, &index, None, 0);
    let key = || Key::Callsign("K1ABC".to_string());
    let basis = WorkedBeforeBasis::NotWorked;
    let ft8 = OperatingMode::Ft8;
    assert!(!set.not_worked_before(key(), WorkedBeforeScope::Ever, basis, None, ft8));
    assert!(!set.not_worked_before(key(), WorkedBeforeScope::ThisBand, basis, Some("20m"), ft8));
    assert!(set.not_worked_before(key(), WorkedBeforeScope::ThisBand, basis, Some("40m"), ft8));
    assert!(set.not_worked_before(
        key(),
        WorkedBeforeScope::BandOperatingMode,
        basis,
        Some("20m"),
        OperatingMode::Ft4
    ));
    assert!(!set.not_worked_before(key(), WorkedBeforeScope::ThisBand, basis, None, ft8));
    assert!(set.not_worked_before(
        key(),
        WorkedBeforeScope::Ever,
        WorkedBeforeBasis::NotConfirmed,
        None,
        ft8
    ));
    assert_eq!(
        set.result("K1ABC", Some("20m"), ft8),
        WorkedBeforeResult::WorkedThisBandAndOperatingMode
    );
    assert_eq!(
        set.result("K1ABC", Some("20m"), OperatingMode::Ft4),
        WorkedBeforeResult::WorkedOtherBandOrOperatingMode
    );
    assert_eq!(
        set.result("W9XYZ", Some("20m"), ft8),
        WorkedBeforeResult::NotWorked
    );
}

#[test]
fn the_submode_is_the_mode_and_a_confirmation_counts() {
    let file = Arc::new(empty_file());
    let index = CountryIndex::new(&file);
    let mut r = record("K1ABC", "20261214", Some("20m"), "MFSK");
    r.submode = Some("FT4".to_string());
    r.lotw_qsl_rcvd = Some("y".to_string());
    let set = WorkedSet::new(&[r], &index, None, 0);
    assert_eq!(
        set.result("K1ABC", Some("20m"), OperatingMode::Ft4),
        WorkedBeforeResult::WorkedThisBandAndOperatingMode
    );
    assert!(!set.not_worked_before(
        Key::Callsign("K1ABC".to_string()),
        WorkedBeforeScope::Ever,
        WorkedBeforeBasis::NotConfirmed,
        None,
        OperatingMode::Ft4
    ));
}

#[test]
fn a_submode_counts_only_under_mode_mfsk() {
    let mut mfsk = record("K1ABC", "20261214", Some("20m"), "mfsk");
    mfsk.submode = Some("ft4".to_string());
    assert_eq!(record_mode(&mfsk), "FT4");
    let mut cw = record("K1ABC", "20261214", Some("20m"), "CW");
    cw.submode = Some("PCW".to_string());
    assert_eq!(record_mode(&cw), "CW");
    let mut bare = record("K1ABC", "20261214", Some("20m"), "MFSK");
    bare.submode = Some(" ".to_string());
    assert_eq!(record_mode(&bare), "MFSK");
    assert_eq!(
        record_mode(&record("K1ABC", "20261214", None, "ft8")),
        "FT8"
    );
}

#[test]
fn a_window_takes_its_records_and_the_state_takes_every_record() {
    let file = Arc::new(empty_file());
    let index = CountryIndex::new(&file);
    let mut old = record("K1ABC", "20260101", Some("20m"), "FT8");
    old.state = Some("ma".to_string());
    let today = record("W9XYZ", "20261214", Some("20m"), "FT8");
    let moment = moment_ms("2026-12-14T15:00:00Z").unwrap();
    let window = WorkedSince {
        kind: WindowKind::Today,
        first_date: None,
        last_date: None,
    };
    let set = WorkedSet::new(&[old, today], &index, Some(&window), moment);
    assert_eq!(
        set.result("K1ABC", Some("20m"), OperatingMode::Ft8),
        WorkedBeforeResult::NotWorked
    );
    assert_ne!(
        set.result("W9XYZ", Some("20m"), OperatingMode::Ft8),
        WorkedBeforeResult::NotWorked
    );
    assert_eq!(set.state("K1ABC"), Some("MA"));

    let range = WorkedSince {
        kind: WindowKind::FromTo,
        first_date: Some("2026-01-01".to_string()),
        last_date: Some("2026-01-31".to_string()),
    };
    let records = [record("K1ABC", "20260101", Some("20m"), "FT8")];
    let set = WorkedSet::new(&records, &index, Some(&range), moment);
    assert_ne!(
        set.result("K1ABC", Some("20m"), OperatingMode::Ft8),
        WorkedBeforeResult::NotWorked
    );
}

#[test]
fn the_state_of_the_latest_record_a_confirmed_one_first() {
    let file = Arc::new(empty_file());
    let index = CountryIndex::new(&file);
    let mut a = record("K1ABC", "20261201", None, "FT8");
    a.state = Some("MA".to_string());
    a.qsl_rcvd = Some("Y".to_string());
    let mut b = record("K1ABC", "20261201", None, "FT8");
    b.state = Some("NH".to_string());
    let mut c = record("K1ABC", "20261101", None, "FT8");
    c.state = Some("VT".to_string());
    let set = WorkedSet::new(&[a, b, c], &index, None, 0);
    assert_eq!(set.state("K1ABC"), Some("MA"));
}

#[test]
fn a_record_without_a_grid_marks_its_callsign() {
    let file = Arc::new(empty_file());
    let index = CountryIndex::new(&file);
    let mut r = record("K1ABC", "20261201", None, "FT8");
    r.gridsquare = None;
    let set = WorkedSet::new(&[r], &index, None, 0);
    assert!(set.has_gridless("K1ABC"));
}
