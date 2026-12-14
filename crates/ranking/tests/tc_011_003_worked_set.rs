//! TC-011-003 'What has been worked and confirmed, per window', verifying CL-010-13.
//!
//! The worked set is seen through the strategy's filter of CL-097-02: notNew while the
//! DXCCEntity is WorkedBefore, a candidate while it is not.
//!
//! Base run: the window is all; the shack log holds one confirmed QSO with JA2ABC (Japan, PM96)
//! on 20m in FT8 of the day before the period; the strategy asks for the DXCCEntity not
//! WorkedBefore on this band by the basis notConfirmed; the CQ is of JA1XYZ; nothing changes.

mod common;

use common::*;
use wstx_ranking::band_picture::DecodedMessage;
use wstx_ranking::settings::{WindowKind, WorkedBeforeThing, WorkedSince};
use wstx_ranking::shack_log::ShackLogRecord;
use wstx_ranking::{
    RankedList, RankedMessage, RankingResultKind, SettingsAttribute, StationAttribute, WhyText,
    WorkedBeforeAttribute,
};

const YESTERDAY: &str = "20261213";
const CQ_JA: &str = "CQ JA1XYZ PM95";

fn base_record() -> ShackLogRecord {
    rec("JA2ABC", Some("20m"), YESTERDAY, "120000")
        .grid("PM96")
        .confirmed()
}

fn base() -> Setup {
    let mut setup = Setup::default();
    setup.keys.worked_before_thing = vec![WorkedBeforeThing::Dxcc];
    setup.records = vec![base_record()];
    setup
}

fn window(kind: WindowKind, first: Option<&str>, last: Option<&str>) -> Option<WorkedSince> {
    Some(WorkedSince {
        kind,
        first_date: first.map(|s| s.to_string()),
        last_date: last.map(|s| s.to_string()),
    })
}

fn rank(setup: Setup, message: DecodedMessage) -> RankedMessage {
    let mut bench = Bench::start(setup);
    let content = message.content.clone();
    let list = bench.period(vec![message]);
    ranked(&list, &content).clone()
}

fn assert_worked(r: &RankedMessage) {
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(r.why.as_deref(), Some(WhyText::NOT_NEW), "{r:#?}");
}

fn assert_new(r: &RankedMessage) {
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate), "{r:#?}");
}

fn with_record(record: ShackLogRecord) -> Setup {
    Setup {
        records: vec![record],
        ..base()
    }
}

fn only(list: &RankedList) -> &RankedMessage {
    ranked(list, CQ_JA)
}

// Proves: TC-011-003-P
#[test]
fn confirmed_record_of_the_window_makes_its_dxcc_entity_worked_before() {
    let mut bench = Bench::start(base());
    let list = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    assert_worked(only(&list));
    assert_eq!(bench.lists().len(), 1, "nothing changes: no list again");
}

// Factor: windowKind=today
// Proves: TC-011-003-P
#[test]
fn window_today_counts_only_records_of_the_periods_utc_date() {
    let mut setup = base();
    setup.keys.worked_since = window(WindowKind::Today, None, None);
    assert_new(&rank(setup, cq("JA1XYZ", Some("PM95"))));
}

// Factor: windowKind=today, a period in February
// Proves: TC-011-003-E
#[test]
fn window_today_counts_the_records_of_a_utc_date_in_february() {
    // (the period's start, the record's date, counted)
    let rows = [
        (utc_ms(2027, 2, 14, 12, 0, 0), "20270214", true),
        (utc_ms(2027, 2, 14, 12, 0, 0), "20270213", false),
        (utc_ms(2027, 2, 28, 12, 0, 0), "20270228", true),
        (utc_ms(2027, 2, 28, 12, 0, 0), "20270227", false),
    ];
    for (start, date, counted) in rows {
        let mut setup = base();
        setup.keys.worked_since = window(WindowKind::Today, None, None);
        setup.records = vec![rec("JA2ABC", Some("20m"), date, "110000").confirmed()];
        let mut bench = Bench::start(setup);
        bench.skip_to(start);
        let list = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
        if counted {
            assert_worked(only(&list));
        } else {
            assert_new(only(&list));
        }
    }
}

// Factor: windowKind=fromTo
// Proves: TC-011-003-P
#[test]
fn window_from_to_counts_records_from_the_first_to_the_last_date() {
    let mut setup = base();
    setup.keys.worked_since = window(WindowKind::FromTo, Some("2026-12-01"), Some("2026-12-13"));
    assert_worked(&rank(setup, cq("JA1XYZ", Some("PM95"))));
}

// Factor: windowKind=fromTo, at its edges
// Proves: TC-011-003-E
#[test]
fn window_from_to_includes_both_dates_and_nothing_beyond() {
    let rows = [
        ("2026-12-13", "2026-12-20", true),
        ("2026-12-01", "2026-12-13", true),
        ("2026-12-14", "2026-12-20", false),
        ("2026-12-01", "2026-12-12", false),
    ];
    for (first, last, counted) in rows {
        let mut setup = base();
        setup.keys.worked_since = window(WindowKind::FromTo, Some(first), Some(last));
        let r = rank(setup, cq("JA1XYZ", Some("PM95")));
        if counted {
            assert_worked(&r);
        } else {
            assert_new(&r);
        }
    }
}

// Factor: recordKind=unconfirmed
// Proves: TC-011-003-P
#[test]
fn record_not_confirmed_is_worked_not_confirmed() {
    let mut record = base_record();
    record.lotw_qsl_rcvd = None;
    assert_new(&rank(with_record(record), cq("JA1XYZ", Some("PM95"))));
}

// Factor: recordKind=confirmed in each QSL field
// Proves: TC-011-003-E
#[test]
fn y_or_v_in_any_of_the_three_qsl_fields_confirms_in_either_case() {
    type Set = fn(&mut ShackLogRecord);
    let rows: [(Set, bool); 5] = [
        (|r| r.qsl_rcvd = Some("Y".into()), true),
        (|r| r.eqsl_qsl_rcvd = Some("v".into()), true),
        (|r| r.lotw_qsl_rcvd = Some("V".into()), true),
        (|r| r.lotw_qsl_rcvd = Some("y".into()), true),
        (|r| r.lotw_qsl_rcvd = Some("N".into()), false),
    ];
    for (set, confirmed) in rows {
        let mut record = rec("JA2ABC", Some("20m"), YESTERDAY, "120000");
        set(&mut record);
        let r = rank(with_record(record), cq("JA1XYZ", Some("PM95")));
        if confirmed {
            assert_worked(&r);
        } else {
            assert_new(&r);
        }
    }
}

// Factor: recordKind=withoutBand
// Proves: TC-011-003-P
#[test]
fn record_without_band_is_never_on_this_band() {
    let mut record = base_record();
    record.band = None;
    assert_new(&rank(with_record(record), cq("JA1XYZ", Some("PM95"))));
}

// Factor: recordKind=withoutGrid
// Proves: TC-011-003-P
#[test]
fn record_without_grid_still_counts_for_its_other_keys() {
    let mut record = base_record();
    record.gridsquare = None;
    assert_worked(&rank(with_record(record), cq("JA1XYZ", Some("PM95"))));
}

// Factor: recordKind=callsignWithoutDXCCEntity
// Proves: TC-011-003-P
#[test]
fn callsign_without_dxcc_entity_counts_for_no_dxcc_key() {
    let record = rec("ZZ2ABC", Some("20m"), YESTERDAY, "120000").confirmed();
    assert_new(&rank(with_record(record), cq("JA1XYZ", Some("PM95"))));
}

// Factor: recordKind=waeEntity
// Proves: TC-011-003-P
#[test]
fn entity_of_the_wae_list_counts_apart_from_its_dxcc_entity() {
    // Sicily carries Italy's ADIF number, yet counts by its own name.
    let record = rec("IT9ABC", Some("20m"), YESTERDAY, "120000").confirmed();
    assert_new(&rank(with_record(record), cq("I1ABC", Some("JN61"))));
}

// Factor: recordKind=lowerCaseCallsign
// Proves: TC-011-003-P
#[test]
fn callsign_in_lower_case_counts_as_in_upper_case() {
    let record = rec("ja1xyz", Some("20m"), YESTERDAY, "120000").confirmed();
    let r = rank(with_record(record), cq("JA1XYZ", Some("PM95")));
    assert_eq!(r.rank, None);
    assert_eq!(r.why.as_deref(), Some(WhyText::WORKED));
}

// Factor: recordKind=a record with a submode
// Proves: TC-011-003-E
#[test]
fn record_counts_in_its_adif_mode_the_submode_only_under_mfsk() {
    // The station is in FT8; the record of JA1XYZ on 20m is not confirmed.
    // (mode, submode, worked on the band in FT8)
    let rows = [
        ("FT8", Some("FT4"), true),   // the mode FT8: its submode does not count
        ("MFSK", Some("FT4"), false), // under MFSK the submode FT4 counts
    ];
    for (mode, submode, worked) in rows {
        let record = rec("JA1XYZ", Some("20m"), YESTERDAY, "120000").mode(mode, submode);
        let r = rank(with_record(record), cq("JA1XYZ", Some("PM95")));
        if worked {
            assert_eq!(r.rank, None, "{mode} {submode:?}: {r:#?}");
            assert_eq!(
                r.why.as_deref(),
                Some(WhyText::WORKED),
                "{mode} {submode:?}"
            );
        } else {
            assert_new(&r);
        }
    }
}

fn state_setup(records: Vec<ShackLogRecord>) -> Setup {
    let mut setup = base();
    setup.keys.states.included = vec!["CT".into()];
    setup.records.extend(records);
    setup
}

// Factor: recordKind=withUSState
// Proves: TC-011-003-P
#[test]
fn us_state_of_a_callsign_comes_from_its_record() {
    let setup = state_setup(vec![
        rec("K1ABC", Some("40m"), YESTERDAY, "120000").state("CT")
    ]);
    assert_new(&rank(setup, cq("K1ABC", Some("FN42"))));
}

// Factor: recordKind=withUSState, several records naming a state
// Proves: TC-011-003-E
#[test]
fn us_state_is_that_of_the_latest_record_read_from_every_record() {
    // The later date decides.
    let setup = state_setup(vec![
        rec("K1ABC", Some("40m"), "20260101", "120000").state("NY"),
        rec("K1ABC", Some("40m"), "20250101", "120000").state("CT"),
    ]);
    let r = rank(setup, cq("K1ABC", Some("FN42")));
    assert_eq!(r.why.as_deref(), Some(WhyText::STATE_LIST));

    // Same date and confirmation: the later in the shack log, whatever its time.
    let setup = state_setup(vec![
        rec("K1ABC", Some("40m"), "20260101", "120000").state("NY"),
        rec("K1ABC", Some("40m"), "20260101", "110000").state("CT"),
    ]);
    assert_new(&rank(setup, cq("K1ABC", Some("FN42"))));

    // Whatever the window: a record outside today's window still gives the state.
    let mut setup = state_setup(vec![
        rec("K1ABC", Some("40m"), "20250101", "120000").state("CT")
    ]);
    setup.keys.worked_since = window(WindowKind::Today, None, None);
    assert_new(&rank(setup, cq("K1ABC", Some("FN42"))));
}

// Factor: setsChange=recordsChanged
// Proves: TC-011-003-P
#[test]
fn changed_records_change_the_worked_set() {
    let mut bench = Bench::start(base());
    bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    bench.log(WorkedBeforeAttribute::Records, |l| l.records.clear());
    let lists = bench.lists();
    assert_eq!(lists.len(), 2);
    assert_new(only(&lists[1]));
}

// Factor: setsChange=countryFileChanged
// Proves: TC-011-003-P
#[test]
fn changed_country_file_changes_the_worked_set() {
    let mut bench = Bench::start(base());
    bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    bench.settings(SettingsAttribute::CountryFileInUse, |s| {
        s.country_file_in_use
            .entries
            .push(entry("JA2", entity("Ogasawara")));
    });
    let lists = bench.lists();
    assert_eq!(lists.len(), 2);
    assert_new(only(&lists[1]));
}

// Factor: setsChange=logNotReady
// Proves: TC-011-003-P
#[test]
fn shack_log_not_ready_leaves_no_worked_set() {
    let mut bench = Bench::start(base());
    bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    bench.log(WorkedBeforeAttribute::LogReady, |l| l.log_ready = false);
    let lists = bench.lists();
    assert_eq!(lists.len(), 2);
    let r = only(&lists[1]);
    assert_eq!(r.rank, None);
    assert_eq!(r.why.as_deref(), Some(WhyText::LOG_UNREADABLE));
}

// Factor: setsChange=dateChanged, windowKind=today
// Proves: TC-011-003-P
#[test]
fn window_today_follows_the_utc_date_of_the_period_evaluated() {
    let mut setup = base();
    setup.keys.worked_since = window(WindowKind::Today, None, None);
    setup.records = vec![rec("JA2ABC", Some("20m"), T0_DATE, "110000").confirmed()];
    let mut bench = Bench::start(setup);
    bench.skip_to(T0 + 12 * 60 * MINUTE_MS - PERIOD_MS); // 23:59:45 on 2026-12-14
    let list = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    assert_worked(only(&list));
    let list = bench.period(vec![cq("JA1XYZ", Some("PM95"))]); // 00:00:00 on 2026-12-15
    assert_new(only(&list));
}

// Factor: setsChange=selectionChanged
// Proves: TC-011-003-P
#[test]
fn selection_bringing_another_window_changes_the_worked_set() {
    let mut setup = base();
    let mut today_keys = setup.keys.clone();
    today_keys.worked_since = window(WindowKind::Today, None, None);
    let today = strategy("Today", today_keys, setup.sound);
    setup.other_strategies = vec![today.clone()];
    let mut bench = Bench::start(setup);
    bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    bench.station(StationAttribute::SelectedStrategy, |s| {
        s.selected_strategy = Some(today)
    });
    let lists = bench.lists();
    assert_eq!(lists.len(), 2, "the latest period ranked again");
    assert_new(only(&lists[1]));
}

// Factor: the prefix key of a callsign
// Proves: TC-011-003-E
#[test]
fn prefix_key_is_formed_by_the_rule_of_cq_wpx() {
    let rows = [
        ("JA3XYZ", "JA3DEF/P", true),   // P dropped
        ("DL1XYZ", "DL1ABC/QRP", true), // QRP dropped
        ("K4XYZ", "K1ABC/4", true),     // a part and a single digit
        ("KH6XX", "KH6/K1ABC", true),   // the shorter of the first two parts
        ("KH6XX", "K1ABC/KH6", true),   // the shorter, on the right
        ("KH6XX", "KH6/VE3", true),     // equally long: the left one
        ("9XYZ", "9A/K1ABC", true),     // a part that begins with a digit is no single digit
        ("JA4XYZ", "JA3DEF", false),
    ];
    for (record_call, station, same) in rows {
        let mut setup = base();
        setup.keys.worked_before_thing = vec![WorkedBeforeThing::Prefix];
        setup.records = vec![rec(record_call, Some("20m"), YESTERDAY, "120000").confirmed()];
        let r = rank(setup, cq(station, None));
        if same {
            assert_worked(&r);
        } else {
            assert_new(&r);
        }
    }
}
