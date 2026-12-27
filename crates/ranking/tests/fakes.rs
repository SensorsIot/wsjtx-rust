//! The tests of the TestFakes and the fixtures themselves; they carry no TestTag.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::*;
use wsjt_rust_ranking::qso::KeptCallsign;
use wsjt_rust_ranking::settings::{Continent, HighlightClass, WantedWorked};
use wsjt_rust_ranking::{RankedList, SettingsSeam, StationSeam, WorkedBeforeSeam};

#[test]
fn grid_centre_is_the_middle_of_the_four_character_square() {
    assert_eq!(grid_centre("JN47"), (47.5, 9.0));
    assert_eq!(grid_centre("AA00"), (-89.5, -179.0));
    assert_eq!(grid_centre("RR99"), (89.5, 179.0));
}

#[test]
fn locator_centre_of_six_characters_is_the_middle_of_the_subsquare() {
    assert_eq!(locator_centre("JN47"), grid_centre("JN47"));
    let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
    assert!(close(
        locator_centre("JN47AA"),
        (47.0 + 1.0 / 48.0, 8.0 + 1.0 / 24.0)
    ));
    assert!(close(locator_centre("JN47PK"), (47.4375, 9.0 + 7.0 / 24.0)));
    assert!(close(
        locator_centre("JN47XX"),
        (48.0 - 1.0 / 48.0, 10.0 - 1.0 / 24.0)
    ));
}

#[test]
fn utc_ms_counts_the_days_of_every_year_and_month() {
    assert_eq!(utc_ms(1970, 1, 1, 0, 0, 0), 0);
    assert_eq!(utc_ms(2026, 12, 14, 12, 0, 0), T0);
    // 2000-03-01T00:00:00Z is 951868800 s, after the leap day of a year divisible by 400.
    assert_eq!(utc_ms(2000, 3, 1, 0, 0, 0), 951_868_800_000);
    assert_eq!(
        utc_ms(2027, 3, 1, 0, 0, 0) - utc_ms(2027, 2, 28, 0, 0, 0),
        86_400_000
    );
    assert_eq!(
        utc_ms(2026, 12, 14, 11, 23, 45) - utc_ms(2026, 12, 14, 0, 0, 0),
        41_025_000
    );
}

#[test]
fn reference_distance_and_azimuth_on_the_sphere() {
    // A quarter of a great circle: pi/2 * 6371 = 10007.54 km.
    let quarter = km_raw((0.0, 0.0), (0.0, 90.0));
    assert!((quarter - 10_007.543).abs() < 0.01, "{quarter}");
    assert_eq!(round_half_up(quarter), 10_008);
    assert_eq!(azimuth_deg((0.0, 0.0), (0.0, 90.0)), 90);
    assert_eq!(azimuth_deg((0.0, 0.0), (10.0, 0.0)), 0);
    assert_eq!(azimuth_deg((0.0, 0.0), (-10.0, 0.0)), 180);
    assert_eq!(azimuth_deg((0.0, 0.0), (0.0, -90.0)), 270);
    assert_eq!(round_half_up(2.5), 3);
    assert_eq!(round_half_up(2.49), 2);
    assert_eq!(miles(1.609344 * 100.0), 100);
}

#[test]
fn fake_settings_gives_its_values_and_records_wanted_worked() {
    let setup = Setup::default();
    let state = Rc::new(RefCell::new(SettingsState {
        callsign: setup.callsign.clone(),
        grid_locator: setup.grid_locator.clone(),
        operating_strategies: vec![setup.strategy()],
        contests: Vec::new(),
        selected_contest: None,
        contest_selected_at: None,
        most_wanted_list_in_use: None,
        country_file_in_use: country_file().into(),
        wanted_list: vec![wanted("K1ABC", T0)],
        shack_continent: Some(Continent::Oc),
        cq_words: vec!["POTA".into()],
        display_settings: display_settings(true),
        wanted_worked: Vec::new(),
    }));
    let mut fake = FakeSettings(state.clone());
    assert_eq!(fake.callsign(), SHACK_CALL);
    assert_eq!(fake.operating_strategies()[0].name, STRATEGY_NAME);
    assert_eq!(fake.shack_continent(), Some(Continent::Oc));
    assert!(fake.display_settings().distance_in_miles);
    state.borrow_mut().callsign = "DL1ABC".into();
    assert_eq!(fake.callsign(), "DL1ABC", "a change shows at once");
    fake.wanted_worked(WantedWorked {
        pattern: "K1ABC".into(),
    });
    assert_eq!(state.borrow().wanted_worked.len(), 1);
}

#[test]
fn fake_station_and_log_give_their_values() {
    let kept = KeptCallsign {
        callsign: "K1ABC".into(),
        was_logged: true,
        answers: Some(1),
    };
    let station = Rc::new(RefCell::new(StationState {
        selected_strategy: Setup::default().strategy(),
        band: Some("20m".into()),
        operating_mode: wsjt_rust_ranking::settings::OperatingMode::Ft8,
        auto_on: false,
        other_callsign: None,
        kept_callsigns: vec![kept.clone()],
    }));
    let fake = FakeStation(station.clone());
    assert_eq!(fake.band().as_deref(), Some("20m"));
    assert_eq!(fake.kept_callsigns(), [kept]);
    station.borrow_mut().auto_on = true;
    assert!(fake.auto_on());

    let log = Rc::new(RefCell::new(LogState {
        records: vec![rec("K1ABC", Some("20m"), T0_DATE, "120000")
            .confirmed()
            .ft4()]
        .into(),
    }));
    let fake = FakeWorkedBefore(log);
    let records = fake.records();
    assert_eq!(records[0].lotw_qsl_rcvd.as_deref(), Some("Y"));
    assert_eq!(records[0].mode, "MFSK");
    assert_eq!(records[0].submode.as_deref(), Some("FT4"));
}

#[test]
fn test_country_file_has_one_entry_for_each_key() {
    let file = country_file();
    let mut keys: Vec<&str> = file.entries.iter().map(|e| e.key.as_str()).collect();
    let n = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), n);
    assert!(file.entries.iter().all(|e| !e.exact));
    assert!(country_file_without("Japan")
        .entries
        .iter()
        .all(|e| e.key != "JA"));
}

#[test]
fn shipped_highlights_are_read_whole_from_the_model() {
    let strategy = strategy_highlights();
    let contest = contest_highlights();
    for (list, classes) in [(&strategy, 15), (&contest, 16)] {
        let found: std::collections::HashSet<_> = list.iter().map(|e| e.highlight_class).collect();
        assert_eq!((list.len(), found.len()), (classes, classes), "{list:#?}");
        assert!(list.iter().any(|e| e.on) && list.iter().any(|e| !e.on));
        assert!(list
            .iter()
            .all(|e| e.background.len() == 7 && e.background.starts_with('#')));
    }
    let new_multiplier = |e: &&_| {
        let e: &wsjt_rust_ranking::settings::HighlightEntry = e;
        e.highlight_class == HighlightClass::NewMultiplier
    };
    assert_eq!(strategy.iter().filter(new_multiplier).count(), 0);
    assert_eq!(contest.iter().filter(new_multiplier).count(), 1);
}

#[test]
fn message_builders_write_the_text_as_wsjtx_shows_it() {
    assert_eq!(cq("K1ABC", Some("FN42")).content, "CQ K1ABC FN42");
    assert_eq!(
        cq_word("DX", "K1ABC", Some("FN42")).content,
        "CQ DX K1ABC FN42"
    );
    assert_eq!(
        std_msg(SHACK_CALL, "K1ABC", exch_report(-10)).content,
        "HB9BLA K1ABC -10"
    );
    assert_eq!(
        std_fields(call(SHACK_CALL), hash_unresolved(), exch_report(-5)).content,
        "HB9BLA <...> -05"
    );
    assert_eq!(
        dxpedition("K1ABC", SHACK_CALL, "KH1/KH7Z", -12).content,
        "K1ABC RR73; HB9BLA <KH1/KH7Z> -12"
    );
}

/// The self-test of the separate reading of the ports in `common`.
#[test]
fn a_list_of_band_activity_alone_is_read_once_and_leaves_those_of_both_ports() {
    let mut bench = Bench::start(Setup::default());
    let both = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    let alone = with_other_highlights(both.clone());
    let record = |list: &RankedList| {
        bench
            .out
            .borrow_mut()
            .band_activity_lists
            .push(list.clone())
    };
    record(&alone);
    assert_eq!(bench.given_to_band_activity_alone(), [alone]);
    assert_eq!(bench.given_to_band_activity_alone(), []);
    assert_eq!(bench.lists(), [both]);
}
