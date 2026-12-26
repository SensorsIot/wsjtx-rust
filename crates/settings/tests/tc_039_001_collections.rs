//! TC-039-001 'A member of a collection created, changed and deleted', verifying CL-039-01.
//!
//! Base run: the operator creates an operating strategy of his own over shackSettingsUI, made
//! from strategiesRevision as it stands.

mod common;

use common::*;
use wsjt_rust_settings::*;

use SettingsCollection as Coll;
use StationLetter::{A, B};

fn builtin_count() -> usize {
    builtin_operating_strategies().len()
}

fn own_names(v: &SettingsValues) -> Vec<String> {
    v.operating_strategies[builtin_count()..]
        .iter()
        .map(|s| s.name.clone())
        .collect()
}

// Proves: TC-039-001-P
#[test]
fn created_strategy_stands_last_counts_with_its_collection_and_is_kept() {
    let mut bench = Bench::new();
    let before = bench.values();
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    assert_taken(&bench.create_strategy(own_strategy("Yours")));
    let v = bench.values();
    assert_eq!(own_names(&v), ["Mine", "Yours"], "a new member at the end");
    assert_eq!(v.strategies_revision, before.strategies_revision + 2);
    assert_eq!(v.revision, before.revision, "counted by its own revision");
    let next = bench.restart().values();
    assert_eq!(next.operating_strategies, v.operating_strategies);
    assert_eq!(next.strategies_revision, v.strategies_revision);
}

// Factor: request=update
// Proves: TC-039-001-P
#[test]
fn updated_strategy_keeps_its_place_and_may_take_another_name() {
    let mut bench = Bench::new();
    for name in ["One", "Two", "Three"] {
        assert_taken(&bench.create_strategy(own_strategy(name)));
    }
    let mut two = changed(own_strategy("Second"));
    two.ranking_keys.minimum_snr_db = Some(-20);
    assert_taken(&bench.update_strategy("two", two.clone()));
    let v = bench.values();
    assert_eq!(own_names(&v), ["One", "Second", "Three"]);
    assert_eq!(v.operating_strategies[builtin_count() + 1], two);
}

// Factor: request=delete
// Proves: TC-039-001-P
#[test]
fn deleted_strategy_leaves_the_collection() {
    let mut bench = Bench::new();
    for name in ["One", "Two"] {
        assert_taken(&bench.create_strategy(own_strategy(name)));
    }
    let rev = bench.values().strategies_revision;
    assert_taken(&bench.delete_strategy("ONE"));
    let v = bench.values();
    assert_eq!(own_names(&v), ["Two"]);
    assert_eq!(v.strategies_revision, rev + 1);
}

// Factor: request=reset
// Proves: TC-039-001-P
#[test]
fn reset_puts_the_default_working_frequencies_back() {
    let mut bench = Bench::new();
    let defaults = bench.values().working_frequencies;
    let extra = frequency(OperatingMode::Ft8, "20m", 14_090_500);
    let rev = bench.values().revision;
    assert_taken(&bench.ask(op(), create_frequency(Some(rev), extra.clone())));
    assert!(bench.values().working_frequencies.contains(&extra));
    let rev = bench.values().revision;
    let reset = SettingsRequest::ResetFrequencies(ResetFrequencies {
        expected_revision: Some(rev),
    });
    assert_taken(&bench.ask(op(), reset));
    let v = bench.values();
    assert_eq!(v.working_frequencies, defaults);
    assert_eq!(
        v.revision,
        rev + 1,
        "working frequencies count with the settings"
    );
}

// Factor: request=takenOffAsWorked
// Proves: TC-039-001-P
#[test]
fn worked_exact_entry_is_taken_off_and_counts_with_the_wanted_list() {
    let mut bench = Bench::new();
    for p in ["K1ABC", "K1*", "W1AW"] {
        assert_taken(&bench.create_wanted(p));
    }
    let before = bench.values();
    assert_taken(&bench.ask(ranking(A), wanted_worked("K1ABC")));
    let v = bench.values();
    let patterns: Vec<&str> = v.wanted_list.iter().map(|w| w.pattern.as_str()).collect();
    assert_eq!(patterns, ["K1*", "W1AW"]);
    assert_eq!(v.wanted_list_revision, before.wanted_list_revision + 1);
    assert_eq!(v.revision, before.revision);
}

// Factor: collection=wantedList
// Proves: TC-039-001-P
#[test]
fn created_wanted_entry_takes_the_shack_time_and_stands_last() {
    let mut bench = Bench::new();
    bench.set_time(T0 + 1234);
    assert_taken(&bench.create_wanted("K1ABC"));
    bench.set_time(T0 + 5678);
    assert_taken(&bench.create_wanted("JA*"));
    let v = bench.values();
    assert_eq!(
        v.wanted_list,
        vec![
            WantedEntry {
                pattern: "K1ABC".into(),
                added_utc_ms: T0 + 1234
            },
            WantedEntry {
                pattern: "JA*".into(),
                added_utc_ms: T0 + 5678
            },
        ]
    );
    assert_eq!(
        v.wanted_list_revision,
        ShackSettings::WANTED_LIST_REVISION + 2
    );
    assert_eq!(bench.restart().values().wanted_list, v.wanted_list);
}

// Factor: collection=workingFrequencies
// Proves: TC-039-001-P
#[test]
fn created_frequency_stands_last_and_is_changed_and_deleted_by_its_key() {
    let mut bench = Bench::new();
    let f = frequency(OperatingMode::Ft4, "20m", 14_081_000);
    let rev = bench.values().revision;
    assert_taken(&bench.ask(op(), create_frequency(Some(rev), f.clone())));
    let v = bench.values();
    assert_eq!(v.working_frequencies.last(), Some(&f));
    assert_eq!(v.revision, rev + 1);

    let g = frequency(OperatingMode::Ft4, "20m", 14_082_000);
    let at = v.working_frequencies.len() - 1;
    assert_taken(&bench.ask(
        op(),
        update_frequency(Some(rev + 1), "FT4 20m 14081000", g.clone()),
    ));
    assert_eq!(bench.values().working_frequencies[at], g);
    let answer = bench.ask(
        op(),
        delete(Coll::WorkingFrequencies, Some(rev + 2), "FT4 20m 14082000"),
    );
    assert_taken(&answer);
    assert!(!bench.values().working_frequencies.contains(&g));
}

// Factor: request=update, collection=stationRecords
// Proves: TC-039-001-P
#[test]
fn station_update_of_its_letter_creates_then_changes_its_record() {
    let mut bench = Bench::new();
    let before = bench.values();
    assert_taken(&bench.ask(station(B), update_record(None, "B", record("B"))));
    let mut r = record("B");
    r.band = Some("40m".into());
    assert_taken(&bench.ask(station(B), update_record(None, "B", r.clone())));
    let v = bench.values();
    assert_eq!(v.station_records, vec![r.clone()]);
    assert_eq!(
        v.revision, before.revision,
        "a station's update counts as no change"
    );
    assert_eq!(bench.restart().values().station_records, vec![r]);
}

// Factor: request=update, collection=contestKeys
// Proves: TC-039-001-P
#[test]
fn contest_keys_updated_by_the_contest_id_count_with_the_settings() {
    let mut bench = Bench::new();
    let contest = contest_table()[0].clone();
    let keys = changed_keys(&contest);
    let rev = bench.values().revision;
    assert_taken(&bench.update_contest_keys(&contest.id, keys.clone()));
    let v = bench.values();
    assert_eq!(keys_of(contest_in(&v.contests, &contest.id).unwrap()), keys);
    assert_eq!(v.revision, rev + 1);
}

// Factor: request=delete, collection=contestKeys of an id without kept keys
// Proves: TC-039-001-E
#[test]
fn deleting_contest_keys_never_kept_changes_only_revision() {
    let mut bench = Bench::new();
    let before = bench.values();
    let id = contest_table()[1].id.clone();
    assert_taken(&bench.delete_contest_keys(&id));
    let mut expected = before.clone();
    expected.revision += 1;
    assert_eq!(bench.values(), expected);
}

// Proves: TC-039-001-N
#[test]
fn new_strategy_that_cannot_be_kept_fails_and_changes_nothing() {
    let mut bench = Bench::new();
    let before = bench.values();
    bench.fail_keepings();
    let f = failed(&bench.create_strategy(own_strategy("Mine")));
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values(), before);
}

// Proves: TC-039-001-N
#[test]
fn collection_the_senders_request_does_not_serve_is_refused() {
    let mut bench = Bench::new();
    let id = contest_table()[0].id.clone();
    let mut create_record = create_wanted(Some(0), "K1ABC");
    if let SettingsRequest::CreateEntry(c) = &mut create_record {
        c.collection = Coll::StationRecords;
        c.wanted = None;
    }
    let mut create_keys = create_wanted(Some(0), "K1ABC");
    if let SettingsRequest::CreateEntry(c) = &mut create_keys {
        c.collection = Coll::ContestKeys;
        c.wanted = None;
    }
    let rows: Vec<(SettingsConnection, SettingsRequest)> = vec![
        (
            op(),
            SettingsRequest::UpdateEntry(Box::new(update(Coll::WantedList, Some(0), "K1ABC"))),
        ),
        (op(), create_record),
        (op(), delete(Coll::StationRecords, Some(0), "A")),
        (op(), create_keys),
        (op(), update_record(Some(0), "A", record("A"))),
        (station(A), delete(Coll::StationRecords, None, "A")),
        (
            op(),
            update_contest_keys(
                Some(0),
                &id,
                ContestKeys {
                    ranking_keys: contest_table()[0].ranking_keys.clone(),
                    auto_keys: contest_table()[0].auto_keys,
                    operator_alert_sound: None,
                    highlights: contest_table()[0].highlights.clone(),
                },
            ),
        ),
    ];
    // The last row is served: it shows the others are refused for their collection only.
    let (last_connection, last) = rows.last().cloned().unwrap();
    for (connection, request) in &rows[..rows.len() - 1] {
        let answer = bench.ask(*connection, request.clone());
        assert_eq!(refusal(&answer), invalid("collection"), "{request:?}");
    }
    assert_taken(&bench.ask(last_connection, last));
}

// Proves: TC-039-001-N
#[test]
fn missing_or_foreign_member_and_wrong_revision_presence_are_refused_by_their_feature() {
    let mut bench = Bench::new();
    let srev = bench.values().strategies_revision;
    let no_member = SettingsRequest::CreateEntry(Box::new(CreateEntry {
        collection: Coll::OperatingStrategies,
        expected_revision: Some(srev),
        operating_strategy: None,
        wanted: None,
        frequency: None,
    }));
    let foreign = SettingsRequest::CreateEntry(Box::new(CreateEntry {
        collection: Coll::OperatingStrategies,
        expected_revision: Some(srev),
        operating_strategy: Some(own_strategy("Mine")),
        wanted: Some(WantedEntry {
            pattern: "K1ABC".into(),
            added_utc_ms: 0,
        }),
        frequency: None,
    }));
    let no_revision = create_strategy(None, own_strategy("Mine"));
    let rows = [
        (no_member, "operatingStrategy"),
        (foreign, "wanted"),
        (no_revision, "expectedRevision"),
    ];
    for (request, field) in rows {
        assert_eq!(
            refusal(&bench.ask(op(), request.clone())),
            invalid(field),
            "{request:?}"
        );
    }
    let answer = bench.ask(station(A), update_record(None, "B", record("B")));
    assert_eq!(
        refusal(&answer),
        invalid("key"),
        "a station updates only its own letter"
    );
    assert_taken(&bench.create_wanted("K1*"));
    let answer = bench.ask(ranking(A), wanted_worked("K1*"));
    assert_eq!(refusal(&answer), invalid("pattern"), "never a pattern");
}

// Proves: TC-039-001-E
#[test]
fn features_are_checked_in_their_order() {
    let mut bench = Bench::new();
    let no_revision_no_member = SettingsRequest::CreateEntry(Box::new(CreateEntry {
        collection: Coll::OperatingStrategies,
        expected_revision: None,
        operating_strategy: None,
        wanted: None,
        frequency: None,
    }));
    assert_eq!(
        refusal(&bench.ask(op(), no_revision_no_member)),
        invalid("expectedRevision")
    );
}

// Proves: TC-039-001-N
#[test]
fn selected_strategy_is_neither_deleted_nor_renamed() {
    let mut bench = Bench::new();
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    bench.shack(ShackAttribute::SelectedStrategies, |s| {
        s.selected_strategies = vec![own_strategy("Mine")]
    });
    let before = bench.values();
    for answer in [
        bench.delete_strategy("Mine"),
        bench.update_strategy("Mine", own_strategy("Renamed")),
    ] {
        let r = refused(&answer);
        assert_eq!(
            (r.reason, r.what_runs),
            (SettingsRefusal::InUse, Some(WhatRuns::Selection))
        );
    }
    assert_eq!(bench.values(), before);
    // Changed in place under its name, it is taken.
    assert_taken(&bench.update_strategy("Mine", changed(own_strategy("Mine"))));
}

// Proves: TC-039-001-E
#[test]
fn form_comes_before_the_selection_refusal() {
    let mut bench = Bench::new();
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    bench.shack(ShackAttribute::SelectedStrategies, |s| {
        s.selected_strategies = vec![own_strategy("Mine")]
    });
    let answer = bench.ask(op(), delete(Coll::OperatingStrategies, None, "Mine"));
    assert_eq!(refusal(&answer), invalid("expectedRevision"));
}

// Proves: TC-039-001-N
#[test]
fn key_the_collection_lacks_is_refused_as_unknown() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let rows = [
        (op(), delete(Coll::OperatingStrategies, Some(0), "Nobody")),
        (
            op(),
            update_strategy(Some(0), "Nobody", own_strategy("Nobody")),
        ),
        (op(), delete(Coll::WantedList, Some(0), "K1ABC")),
        (
            op(),
            delete(Coll::WorkingFrequencies, Some(rev), "FT8 20m 14075000"),
        ),
        (
            op(),
            update_contest_keys(
                Some(rev),
                "no_such_contest",
                changed_keys(&contest_table()[0]),
            ),
        ),
        (ranking(A), wanted_worked("K1ABC")),
    ];
    for (connection, request) in rows {
        let answer = bench.ask(connection, request.clone());
        assert_eq!(
            refusal(&answer),
            (SettingsRefusal::EntryUnknown, None),
            "{request:?}"
        );
    }
}

// Proves: TC-039-001-E
#[test]
fn own_strategies_are_taken_up_to_their_limit_and_then_the_collection_is_full() {
    let mut bench = Bench::new();
    let max = strategy_limits::OPERATING_STRATEGIES_MAX;
    for i in 0..max {
        assert_taken(&bench.create_strategy(own_strategy(&format!("Mine {i}"))));
    }
    let answer = bench.create_strategy(own_strategy("One more"));
    assert_eq!(refusal(&answer), (SettingsRefusal::CollectionFull, None));
    // A changed built-in stands beside them.
    assert_taken(&bench.update_strategy(&builtin_name(1), changed(builtin(&builtin_name(1)))));
}

// Proves: TC-039-001-E
#[test]
fn wanted_list_takes_entries_up_to_its_limit_and_then_is_full() {
    let mut bench = Bench::new();
    let max = strategy_limits::WANTED_LIST_MAX;
    for i in 0..max {
        assert_taken(&bench.create_wanted(&format!("K{i}ABC")));
    }
    assert_eq!(
        refusal(&bench.create_wanted("W1AW")),
        (SettingsRefusal::CollectionFull, None)
    );
}

// Proves: TC-039-001-E
#[test]
fn collection_full_comes_before_an_invalid_member() {
    let mut bench = Bench::new();
    for i in 0..strategy_limits::OPERATING_STRATEGIES_MAX {
        assert_taken(&bench.create_strategy(own_strategy(&format!("Mine {i}"))));
    }
    let answer = bench.create_strategy(own_strategy(" bad name"));
    assert_eq!(refusal(&answer), (SettingsRefusal::CollectionFull, None));
}

// Proves: TC-039-001-N
#[test]
fn member_outside_its_rule_is_refused_with_the_path_of_its_value() {
    let mut bench = Bench::new();
    let mut snr_low = own_strategy("Low");
    snr_low.ranking_keys.minimum_snr_db = Some(-51);
    let mut snr_high = own_strategy("High");
    snr_high.ranking_keys.minimum_snr_db = Some(50);
    let long = "x".repeat(strategy_limits::NAME_MAX + 1);
    let rows = [
        (own_strategy(" Mine"), "name"),
        (own_strategy("Mine "), "name"),
        (own_strategy(""), "name"),
        (own_strategy(&long), "name"),
        (own_strategy("Mäne"), "name"),
        (snr_low, "rankingKeys.minimumSnrDb"),
        (snr_high, "rankingKeys.minimumSnrDb"),
    ];
    for (s, field) in rows {
        assert_eq!(
            refusal(&bench.create_strategy(s.clone())),
            invalid(field),
            "{:?}",
            s.name
        );
    }
    let answer = bench.ask(station(A), update_record(None, "A", record("B")));
    assert_eq!(refusal(&answer), invalid("stationLetter"));
    let rev = bench.values().revision;
    let out_of_band = frequency(OperatingMode::Ft8, "20m", 14_350_001);
    let answer = bench.ask(op(), create_frequency(Some(rev), out_of_band));
    assert_eq!(refusal(&answer), invalid("dialFrequency"));
}

// Proves: TC-039-001-E
#[test]
fn member_values_at_the_edges_of_their_rules_are_taken() {
    let mut bench = Bench::new();
    let mut snr_low = own_strategy("Low");
    snr_low.ranking_keys.minimum_snr_db = Some(-50);
    let mut snr_high = own_strategy("High");
    snr_high.ranking_keys.minimum_snr_db = Some(49);
    for s in [
        snr_low,
        snr_high,
        own_strategy(&"x".repeat(strategy_limits::NAME_MAX)),
    ] {
        assert_taken(&bench.create_strategy(s));
    }
    let rev = bench.values().revision;
    let at_band_edge = frequency(OperatingMode::Ft8, "20m", 14_350_000);
    assert_taken(&bench.ask(op(), create_frequency(Some(rev), at_band_edge)));
    for p in ["K1ABC/P123456", "K", "*K?"] {
        assert_taken(&bench.create_wanted(p));
    }
    for p in ["K1ABC/P1234567", "123", "*1?", "k1abc", ""] {
        assert_eq!(
            refusal(&bench.create_wanted(p)),
            invalid("pattern"),
            "{p:?}"
        );
    }
}

fn worked_since(kind: WindowKind, first: Option<&str>, last: Option<&str>) -> WorkedSince {
    WorkedSince {
        kind,
        first_date: first.map(String::from),
        last_date: last.map(String::from),
    }
}

// Proves: TC-039-001-E
#[test]
fn worked_since_has_dates_exactly_with_from_to() {
    let mut bench = Bench::new();
    let with = |name: &str, w: WorkedSince| {
        let mut s = own_strategy(name);
        s.ranking_keys.worked_since = Some(w);
        s
    };
    let day = Some("2025-01-01");
    let later = Some("2025-12-31");
    let rows = [
        (
            with("All dated", worked_since(WindowKind::All, day, None)),
            "rankingKeys.workedSince.firstDate",
        ),
        (
            with("Today dated", worked_since(WindowKind::Today, None, later)),
            "rankingKeys.workedSince.lastDate",
        ),
        (
            with("From only", worked_since(WindowKind::FromTo, day, None)),
            "rankingKeys.workedSince.lastDate",
        ),
        (
            with("To only", worked_since(WindowKind::FromTo, None, later)),
            "rankingKeys.workedSince.firstDate",
        ),
        (
            with(
                "Too early",
                worked_since(WindowKind::FromTo, Some("1929-12-31"), later),
            ),
            "rankingKeys.workedSince.firstDate",
        ),
        (
            with(
                "Too late",
                worked_since(WindowKind::FromTo, day, Some("2100-01-01")),
            ),
            "rankingKeys.workedSince.lastDate",
        ),
        (
            with("Backwards", worked_since(WindowKind::FromTo, later, day)),
            "rankingKeys.workedSince.lastDate",
        ),
    ];
    for (s, field) in rows {
        assert_eq!(
            refusal(&bench.create_strategy(s.clone())),
            invalid(field),
            "{}",
            s.name
        );
    }
    assert_eq!(own_names(&bench.values()), Vec::<String>::new());
    for s in [
        with(
            "Widest",
            worked_since(WindowKind::FromTo, Some("1930-01-01"), Some("2099-12-31")),
        ),
        with("One day", worked_since(WindowKind::FromTo, day, day)),
        with("All", worked_since(WindowKind::All, None, None)),
        with("Today", worked_since(WindowKind::Today, None, None)),
    ] {
        assert_taken(&bench.create_strategy(s));
    }
}

// Proves: TC-039-001-E
#[test]
fn region_continents_stand_only_with_region_selected() {
    use Continent as C;
    let every = vec![C::Af, C::An, C::As, C::Eu, C::Na, C::Oc, C::Sa];
    let mut eight = every.clone();
    eight.push(C::Af);
    let mut bench = Bench::new();
    let with = |name: &str, region: RegionKind, continents: Vec<Continent>| {
        let mut s = own_strategy(name);
        s.ranking_keys.region = Some(region);
        s.ranking_keys.region_continents = continents;
        s
    };
    let rows = [
        (
            with("Dx with EU", RegionKind::Dx, vec![C::Eu]),
            "rankingKeys.regionContinents",
        ),
        (
            with("All with EU", RegionKind::All, vec![C::Eu]),
            "rankingKeys.regionContinents",
        ),
        (
            with("Selected none", RegionKind::Selected, vec![]),
            "rankingKeys.regionContinents",
        ),
        (
            with("Twice", RegionKind::Selected, vec![C::Eu, C::Na, C::Eu]),
            "rankingKeys.regionContinents[3]",
        ),
        (
            // Each standing once is no limit of its own: the member that repeats is named.
            with("Eight", RegionKind::Selected, eight),
            "rankingKeys.regionContinents[8]",
        ),
    ];
    for (s, field) in rows {
        assert_eq!(
            refusal(&bench.create_strategy(s.clone())),
            invalid(field),
            "{}",
            s.name
        );
    }
    assert_eq!(own_names(&bench.values()), Vec::<String>::new());
    for s in [
        with("Selected EU", RegionKind::Selected, vec![C::Eu]),
        with("Selected every", RegionKind::Selected, every),
        with("Dx", RegionKind::Dx, vec![]),
    ] {
        assert_taken(&bench.create_strategy(s));
    }
}

/// An operating strategy of the operator's own with these ranking keys changed.
fn with_keys(name: &str, change: impl FnOnce(&mut RankingKeys)) -> OperatingStrategy {
    let mut s = own_strategy(name);
    change(&mut s.ranking_keys);
    s
}

fn bands(names: &[String]) -> Option<OperatingStrategyBands> {
    Some(OperatingStrategyBands {
        bands: names.to_vec(),
    })
}

fn texts(items: &[&str]) -> Vec<String> {
    items.iter().map(|t| t.to_string()).collect()
}

/// Every WorkedBeforeThing.
const THINGS: [WorkedBeforeThing; 7] = [
    WorkedBeforeThing::Dxcc,
    WorkedBeforeThing::CallsignKey,
    WorkedBeforeThing::GridKey,
    WorkedBeforeThing::CqZone,
    WorkedBeforeThing::ItuZone,
    WorkedBeforeThing::Continent,
    WorkedBeforeThing::Prefix,
];

/// Every QSOValueCriterion.
const CRITERIA: [QSOValueCriterion; 16] = [
    QSOValueCriterion::MostWanted,
    QSOValueCriterion::NotWorkedBeforeDXCCEntity,
    QSOValueCriterion::NotWorkedBeforeDXCCEntityBand,
    QSOValueCriterion::NotWorkedBeforeDXCCEntityBandOperatingMode,
    QSOValueCriterion::NotWorkedBeforeCallsign,
    QSOValueCriterion::NotWorkedBeforeCallsignBand,
    QSOValueCriterion::NotWorkedBeforeGrid,
    QSOValueCriterion::NotWorkedBeforeGridBand,
    QSOValueCriterion::NotWorkedBeforeCQZone,
    QSOValueCriterion::NotWorkedBeforeItuZone,
    QSOValueCriterion::NotWorkedBeforeContinent,
    QSOValueCriterion::NotWorkedBeforePrefix,
    QSOValueCriterion::SnrBucket,
    QSOValueCriterion::Snr,
    QSOValueCriterion::Distance,
    QSOValueCriterion::HearsUs,
];

fn entity_entry(bands: Option<OperatingStrategyBands>) -> DXCCEntityEntry {
    DXCCEntityEntry {
        kind: DXCCEntityEntryKind::Prefix,
        value: "HB".into(),
        bands,
    }
}

// Proves: TC-039-001-E
#[test]
fn lists_of_ranking_keys_are_taken_at_their_limits() {
    let mut bench = Bench::new();
    for s in [
        with_keys("Bands", |k| {
            k.bands = bands(&adif_bands()[..strategy_limits::BANDS_MAX])
        }),
        with_keys("Things", |k| k.worked_before_thing = THINGS.to_vec()),
        with_keys("Entities", |k| {
            // An entry may stand twice.
            k.dxcc_entities.included = vec![entity_entry(None); strategy_limits::DXCC_ENTITIES_MAX]
        }),
        with_keys("Words", |k| {
            k.cq_directives.excluded = cq_words(strategy_limits::CQ_DIRECTIVES_MAX)
        }),
        with_keys("Order", |k| {
            assert_eq!(CRITERIA.len(), strategy_limits::ORDER_MAX);
            k.order = CRITERIA.to_vec()
        }),
    ] {
        assert_taken(&bench.create_strategy(s));
    }
}

// Proves: TC-039-001-N
#[test]
fn list_of_ranking_keys_or_its_member_outside_its_rule_is_refused_by_its_path() {
    use QSOValueCriterion as Q;
    let twice = texts(&["20m", "40m", "20m"]);
    let rows = [
        (
            with_keys("Band twice", |k| k.bands = bands(&twice)),
            "rankingKeys.bands.bands[3]",
        ),
        (
            with_keys("No band", |k| k.bands = bands(&texts(&["20m", "40M"]))),
            "rankingKeys.bands.bands[2]",
        ),
        (
            with_keys("Bands empty", |k| k.bands = bands(&[])),
            "rankingKeys.bands.bands",
        ),
        (
            with_keys("Bands too many", |k| {
                k.bands = bands(&adif_bands()[..=strategy_limits::BANDS_MAX])
            }),
            "rankingKeys.bands.bands",
        ),
        (
            // Each standing once is no limit of its own: the member that repeats is named.
            with_keys("Eight things", |k| {
                k.worked_before_thing = [&THINGS[..], &THINGS[..1]].concat()
            }),
            "rankingKeys.workedBeforeThing[8]",
        ),
        (
            with_keys("Entry's band twice", |k| {
                k.dxcc_entities.included = vec![entity_entry(None), entity_entry(bands(&twice))]
            }),
            "rankingKeys.dxccEntities.included[2].bands.bands[3]",
        ),
        (
            with_keys("Entities too many", |k| {
                k.dxcc_entities.included =
                    vec![entity_entry(None); strategy_limits::DXCC_ENTITIES_MAX + 1]
            }),
            "rankingKeys.dxccEntities.included",
        ),
        (
            with_keys("State twice", |k| {
                k.states.excluded = texts(&["CA", "NY", "CA"])
            }),
            "rankingKeys.states.excluded[3]",
        ),
        (
            with_keys("Word twice", |k| {
                k.cq_directives.included = texts(&["DX", "EU", "DX"])
            }),
            "rankingKeys.cqDirectives.included[3]",
        ),
        (
            with_keys("Words too many", |k| {
                k.cq_directives.excluded = cq_words(strategy_limits::CQ_DIRECTIVES_MAX + 1)
            }),
            "rankingKeys.cqDirectives.excluded",
        ),
        (
            with_keys("Criterion twice", |k| {
                k.order = vec![Q::Snr, Q::Distance, Q::Snr]
            }),
            "rankingKeys.order[3]",
        ),
        (
            with_keys("Order too long", |k| {
                k.order = vec![Q::Snr; strategy_limits::ORDER_MAX + 1]
            }),
            "rankingKeys.order",
        ),
    ];
    let mut bench = Bench::new();
    for (s, field) in rows {
        assert_eq!(
            refusal(&bench.create_strategy(s.clone())),
            invalid(field),
            "{}",
            s.name
        );
    }
    assert_eq!(own_names(&bench.values()), Vec::<String>::new());
}

/// A row: its name, the operating strategy, and None where it is taken, else the field of its
/// refusal.
type StrategyRow<'a> = (String, OperatingStrategy, Option<&'a str>);

/// The name of the operating strategy the rows change.
const EDGE: &str = "Edge";

/// Each row as an UpdateEntry of one operating strategy of the operator's own, so that the
/// collection never fills.
fn check_strategies(rows: Vec<StrategyRow>) {
    let mut bench = Bench::new();
    assert_taken(&bench.create_strategy(own_strategy(EDGE)));
    for (row, strategy, field) in rows {
        let before = bench.values();
        let answer = bench.update_strategy(EDGE, strategy.clone());
        assert_row(&answer, field, &row);
        let v = bench.values();
        match field {
            None => assert_eq!(v.operating_strategies.last(), Some(&strategy), "{row}"),
            Some(_) => assert_eq!(v, before, "{row}: changed nothing"),
        }
    }
}

const LEAVE_MODES: [LeaveMode; 3] = [LeaveMode::Calls, LeaveMode::UntilLogged, LeaveMode::Contest];

/// Auto keys within their rules, with the keys of this leaveMode and no other.
fn auto_keys(mode: LeaveMode) -> AutoKeys {
    let mut keys = own_strategy(EDGE).auto_keys;
    keys.leave_mode = mode;
    keys.leave_calls = (mode == LeaveMode::Calls).then_some(4);
    keys.leave_calls_heard = (mode == LeaveMode::Calls).then_some(8);
    keys.gone_minutes = (mode == LeaveMode::UntilLogged).then_some(10);
    keys.tx_changes = (mode == LeaveMode::Contest).then_some(2);
    keys
}

fn with_auto(keys: AutoKeys) -> OperatingStrategy {
    let mut strategy = own_strategy(EDGE);
    strategy.auto_keys = keys;
    strategy
}

// Proves: TC-039-001-E
#[test]
fn auto_keys_take_their_limits_and_refuse_the_first_value_beyond() {
    use LeaveMode::{Calls, Contest, UntilLogged};
    type Set = fn(&mut AutoKeys, i64);
    // The field, the leaveMode it is tried with, the last value taken on each side.
    let limits: [(&str, LeaveMode, i64, i64, Set); 12] = [
        ("autoKeys.leaveCalls", Calls, 1, 20, |k, n| {
            k.leave_calls = Some(n);
            k.leave_calls_heard = Some(40);
        }),
        // From leaveCalls, with leaveCalls inside its range and at its upper limit.
        ("autoKeys.leaveCallsHeard", Calls, 4, 40, |k, n| {
            k.leave_calls = Some(4);
            k.leave_calls_heard = Some(n);
        }),
        ("autoKeys.leaveCallsHeard", Calls, 20, 40, |k, n| {
            k.leave_calls = Some(20);
            k.leave_calls_heard = Some(n);
        }),
        ("autoKeys.goneMinutes", UntilLogged, 1, 60, |k, n| {
            k.gone_minutes = Some(n)
        }),
        ("autoKeys.txChanges", Contest, 1, 20, |k, n| {
            k.tx_changes = Some(n)
        }),
        ("autoKeys.moveEveryHeard", Calls, 0, 20, |k, n| {
            k.move_every_heard = n
        }),
        ("autoKeys.moveEveryNotHeard", Calls, 0, 20, |k, n| {
            k.move_every_not_heard = n
        }),
        ("autoKeys.moveEveryNoReports", Calls, 0, 20, |k, n| {
            k.move_every_no_reports = n
        }),
        ("autoKeys.cqWaitPeriods", Calls, 1, 20, |k, n| {
            k.cq_wait_periods = n
        }),
        ("autoKeys.retryMinutes", Calls, 1, 120, |k, n| {
            k.retry_minutes = n
        }),
        ("autoKeys.cqQuietPeriods", Calls, 0, 40, |k, n| {
            k.cq_quiet_periods = n
        }),
        ("autoKeys.cqCalls", Calls, 1, 99, |k, n| k.cq_calls = n),
    ];
    let mut rows = Vec::new();
    for (field, mode, low, high, set) in limits {
        for (value, refused) in [
            (low, None),
            (high, None),
            (low - 1, Some(field)),
            (high + 1, Some(field)),
        ] {
            let mut keys = auto_keys(mode);
            set(&mut keys, value);
            let row = format!("{field} = {value}, leaveCalls {:?}", keys.leave_calls);
            rows.push((row, with_auto(keys), refused));
        }
    }
    check_strategies(rows);
}

// Proves: TC-039-001-E
#[test]
fn keys_of_a_leave_mode_are_present_exactly_with_it() {
    type Set = fn(&mut AutoKeys, Option<i64>);
    // Each key with its leaveMode and a value within its range.
    let keys: [(&str, LeaveMode, i64, Set); 4] = [
        ("autoKeys.leaveCalls", LeaveMode::Calls, 4, |k, n| {
            k.leave_calls = n
        }),
        ("autoKeys.leaveCallsHeard", LeaveMode::Calls, 8, |k, n| {
            k.leave_calls_heard = n
        }),
        (
            "autoKeys.goneMinutes",
            LeaveMode::UntilLogged,
            10,
            |k, n| k.gone_minutes = n,
        ),
        ("autoKeys.txChanges", LeaveMode::Contest, 2, |k, n| {
            k.tx_changes = n
        }),
    ];
    let mut rows = Vec::new();
    for mode in LEAVE_MODES {
        let row = format!("{mode:?} with its own keys");
        rows.push((row, with_auto(auto_keys(mode)), None));
        for (field, own_mode, value, set) in keys {
            let mut changed = auto_keys(mode);
            let given = (mode != own_mode).then_some(value);
            set(&mut changed, given);
            let row = format!("{field} = {given:?} with {mode:?}");
            rows.push((row, with_auto(changed), Some(field)));
        }
    }
    check_strategies(rows);
}

// Proves: TC-039-001-E
#[test]
fn name_takes_every_printable_ascii_character_and_none_beyond() {
    let mut bench = Bench::new();
    for (name, field) in [
        ("a ~", None),
        ("!", None),
        ("a\u{1f}b", Some("name")),
        ("a\u{7f}b", Some("name")),
    ] {
        let answer = bench.create_strategy(own_strategy(name));
        assert_row(&answer, field, &format!("name {name:?}"));
    }
}

// Proves: TC-039-001-N
#[test]
fn ranking_key_an_operating_strategy_needs_is_refused_when_it_is_absent() {
    type Clear = fn(&mut RankingKeys);
    let needed: [(&str, Clear); 5] = [
        ("rankingKeys.workedBeforeScope", |k| {
            k.worked_before_scope = None
        }),
        ("rankingKeys.workedBeforeBasis", |k| {
            k.worked_before_basis = None
        }),
        ("rankingKeys.region", |k| k.region = None),
        ("rankingKeys.workedSince", |k| k.worked_since = None),
        ("rankingKeys.treat73AsCQ", |k| k.treat73_as_cq = None),
    ];
    check_strategies(
        needed
            .into_iter()
            .map(|(field, clear)| {
                (
                    format!("{field} absent"),
                    with_keys(EDGE, clear),
                    Some(field),
                )
            })
            .collect(),
    );
}

// Factor: strategyMinimum=minimumAbsent
// Proves: TC-039-001-N
#[test]
fn strategy_created_without_minimum_snr_db_is_refused() {
    let mut bench = Bench::new();
    let before = bench.values();
    let mut s = own_strategy("Mine");
    s.ranking_keys.minimum_snr_db = None;
    assert_eq!(
        refusal(&bench.create_strategy(s)),
        invalid("rankingKeys.minimumSnrDb")
    );
    assert_eq!(bench.values(), before, "changed nothing");
}

// Factor: strategySkipWorked=skipWorkedAbsent
// Proves: TC-039-001-N
#[test]
fn strategy_created_without_skip_worked_is_refused() {
    let mut bench = Bench::new();
    let before = bench.values();
    let mut s = own_strategy("Mine");
    s.ranking_keys.skip_worked = None;
    assert_eq!(
        refusal(&bench.create_strategy(s)),
        invalid("rankingKeys.skipWorked")
    );
    assert_eq!(bench.values(), before, "changed nothing");
}

// Factor: strategySkipWorked=skipWorkedGiven, skipWorked=false
// Proves: TC-039-001-P
#[test]
fn strategy_created_with_skip_worked_off_is_taken_with_it_off() {
    let mut bench = Bench::new();
    let mut s = own_strategy("Mine");
    s.ranking_keys.skip_worked = Some(false);
    assert_taken(&bench.create_strategy(s.clone()));
    let v = bench.values();
    assert_eq!(
        v.operating_strategies.iter().find(|x| x.name == "Mine"),
        Some(&s)
    );
}

// Factor: strategyMinimum=minimumOutOfRange
// Proves: TC-039-001-N
#[test]
fn strategy_created_with_minimum_snr_db_minus_51_is_refused() {
    let mut bench = Bench::new();
    let before = bench.values();
    let mut s = own_strategy("Mine");
    s.ranking_keys.minimum_snr_db = Some(-51);
    assert_eq!(
        refusal(&bench.create_strategy(s)),
        invalid("rankingKeys.minimumSnrDb")
    );
    assert_eq!(bench.values(), before, "changed nothing");
}

/// Asserts that an operating strategy created with these changes of its highlights is refused with
/// this field and changes nothing.
#[track_caller]
fn assert_highlights_refused(change: impl FnOnce(&mut Vec<HighlightEntry>), field: &str) {
    let mut bench = Bench::new();
    let before = bench.values();
    let mut s = own_strategy("Mine");
    change(&mut s.highlights);
    assert_eq!(refusal(&bench.create_strategy(s)), invalid(field));
    assert_eq!(bench.values(), before, "changed nothing");
}

// Factor: strategyHighlights=classLacking
// Proves: TC-039-001-N
#[test]
fn strategy_created_with_a_highlight_class_lacking_is_refused_by_the_list() {
    assert_highlights_refused(
        |h| {
            h.pop();
            assert_eq!(h.len(), 14);
        },
        "highlights",
    );
}

// Factor: strategyHighlights=classTwice
// Proves: TC-039-001-N
#[test]
fn strategy_created_with_a_highlight_class_twice_is_refused_by_the_second() {
    assert_highlights_refused(
        |h| h[2].highlight_class = h[0].highlight_class,
        "highlights[3].highlightClass",
    );
}

// Factor: strategyHighlights=classTwiceBeyond
// Proves: TC-039-001-N
#[test]
fn strategy_created_with_a_sixteenth_highlight_is_refused_by_it() {
    assert_highlights_refused(
        |h| {
            h.push(h[0].clone());
            assert_eq!(h.len(), 16);
        },
        "highlights[16].highlightClass",
    );
}

// Factor: strategyHighlights=withNewMultiplier
// Proves: TC-039-001-N
#[test]
fn strategy_created_with_the_class_of_a_contest_is_refused_by_it() {
    assert_highlights_refused(
        |h| h[2].highlight_class = HighlightClass::NewMultiplier,
        "highlights[3].highlightClass",
    );
}

// Factor: strategyHighlights=backgroundOtherForm
// Proves: TC-039-001-N
#[test]
fn strategy_created_with_a_background_in_capitals_is_refused_by_it() {
    assert_highlights_refused(
        |h| h[1].background = "#FFFF00".into(),
        "highlights[2].background",
    );
}

// Factor: strategyHighlights, each background at the edges of its form, and any order
// Proves: TC-039-001-E
#[test]
fn highlights_take_every_order_and_the_form_of_a_background_alone() {
    let with = |change: &dyn Fn(&mut Vec<HighlightEntry>)| {
        let mut strategy = own_strategy(EDGE);
        change(&mut strategy.highlights);
        strategy
    };
    let field = Some("highlights[2].background");
    let mut rows: Vec<StrategyRow> = vec![
        ("reversed".into(), with(&|h| h.reverse()), None),
        (
            "every class off".into(),
            with(&|h| h.iter_mut().for_each(|e| e.on = false)),
            None,
        ),
        (
            "a list outside its rule before its members".into(),
            with(&|h| {
                h.pop();
                h[1].background = String::new();
            }),
            Some("highlights"),
        ),
        ("no entry".into(), with(&|h| h.clear()), Some("highlights")),
    ];
    for (background, refused) in [
        (concat!("#", "000000"), None),
        ("#ffffff", None),
        ("#09af90", None),
        ("#09ag90", field),
        ("#/9af90", field),
        ("#:9af90", field),
        ("#`9af90", field),
        ("#09af9", field),
        ("#09af900", field),
        ("09af90", field),
        ("109af90", field),
        ("#é9af9", field),
        ("", field),
    ] {
        rows.push((
            format!("background {background:?}"),
            with(&|h| h[1].background = background.into()),
            refused,
        ));
    }
    check_strategies(rows);
}

// Proves: TC-039-001-E
#[test]
fn worked_since_takes_only_days_the_calendar_has() {
    let day = |first: &str| {
        with_keys(EDGE, |k| {
            k.worked_since = Some(worked_since(
                WindowKind::FromTo,
                Some(first),
                Some("2099-12-31"),
            ))
        })
    };
    let field = Some("rankingKeys.workedSince.firstDate");
    check_strategies(
        [
            ("2024-02-29", None),
            ("2025-02-29", field),
            ("2025-04-31", field),
            ("2025-13-01", field),
            ("2025-00-10", field),
            ("2025-01-00", field),
            ("2025-1-1", field),
            ("20250101", field),
            ("", field),
        ]
        .map(|(first, refused)| (format!("firstDate {first:?}"), day(first), refused))
        .to_vec(),
    );
}

// Proves: TC-039-001-E
#[test]
fn dxcc_entity_entries_take_their_rule_at_each_edge() {
    use DXCCEntityEntryKind::{DxccEntity, Prefix};
    let entry = |kind, value: &str| DXCCEntityEntry {
        kind,
        value: value.into(),
        bands: None,
    };
    let values = [
        (Prefix, "H".to_string(), true),
        (Prefix, "ABCDEFGHIJ/09".to_string(), true),
        (Prefix, "ABCDEFGHIJ/090".to_string(), false),
        (Prefix, "YZ".to_string(), true),
        (Prefix, String::new(), false),
        (Prefix, "hb".to_string(), false),
        (Prefix, "HB*".to_string(), false),
        (DxccEntity, "x".to_string(), true),
        // Characters, not bytes.
        (DxccEntity, "é".repeat(64), true),
        (DxccEntity, "é".repeat(65), false),
        (DxccEntity, "x".repeat(65), false),
        (DxccEntity, String::new(), false),
    ];
    type List = fn(&mut RankingKeys) -> &mut Vec<DXCCEntityEntry>;
    let lists: [(&str, &str, List); 2] = [
        (
            "rankingKeys.dxccEntities.included",
            "rankingKeys.dxccEntities.included[2].value",
            |k| &mut k.dxcc_entities.included,
        ),
        (
            "rankingKeys.dxccEntities.excluded",
            "rankingKeys.dxccEntities.excluded[2].value",
            |k| &mut k.dxcc_entities.excluded,
        ),
    ];
    let max = strategy_limits::DXCC_ENTITIES_MAX;
    let mut rows = Vec::new();
    for (path, value_path, list) in lists {
        for (kind, value, taken) in &values {
            let entries = vec![entity_entry(None), entry(*kind, value)];
            rows.push((
                format!("{path} {kind:?} {value:?}"),
                with_keys(EDGE, |k| *list(k) = entries),
                (!taken).then_some(value_path),
            ));
        }
        for (n, refused) in [(max, None), (max + 1, Some(path))] {
            rows.push((
                format!("{path} of {n}"),
                with_keys(EDGE, |k| *list(k) = vec![entity_entry(None); n]),
                refused,
            ));
        }
    }
    check_strategies(rows);
}

/// The two-letter codes of the 50 states and DC.
const STATES: &str = "AL AK AZ AR CA CO CT DE FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO \
                      MT NE NV NH NJ NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY \
                      DC";

// Proves: TC-039-001-E
#[test]
fn states_and_cq_words_take_their_rule_at_each_edge_in_both_lists() {
    type List = fn(&mut RankingKeys) -> &mut Vec<String>;
    let every: Vec<&str> = STATES.split_whitespace().collect();
    assert_eq!(every.len(), 51);
    let states: [(&str, List); 2] = [
        ("rankingKeys.states.included", |k| &mut k.states.included),
        ("rankingKeys.states.excluded", |k| &mut k.states.excluded),
    ];
    let words: [(&str, List); 2] = [
        ("rankingKeys.cqDirectives.included", |k| {
            &mut k.cq_directives.included
        }),
        ("rankingKeys.cqDirectives.excluded", |k| {
            &mut k.cq_directives.excluded
        }),
    ];
    // Each list, its members, and what follows its path in the field of the refusal.
    let mut cases: Vec<(&str, List, Vec<String>, Option<&str>)> = Vec::new();
    for (path, list) in states {
        cases.push((path, list, texts(&every), None));
        for outside in ["PR", "ca", "C", "CAL", ""] {
            cases.push((path, list, texts(&["CA", outside]), Some("[2]")));
        }
        cases.push((path, list, texts(&["CA", "CA"]), Some("[2]")));
    }
    let max = strategy_limits::CQ_DIRECTIVES_MAX;
    for (path, list) in words {
        cases.push((path, list, texts(&["A", "Z", "0", "9", "ABCDEFG8"]), None));
        for outside in ["ABCDEFGH9", "dx", "D-X", ""] {
            cases.push((path, list, texts(&["DX", outside]), Some("[2]")));
        }
        cases.push((path, list, texts(&["DX", "DX"]), Some("[2]")));
        cases.push((path, list, cq_words(max), None));
        cases.push((path, list, cq_words(max + 1), Some("")));
    }
    let fields: Vec<Option<String>> = cases
        .iter()
        .map(|(path, _, _, after)| after.map(|after| format!("{path}{after}")))
        .collect();
    let rows = cases
        .into_iter()
        .zip(&fields)
        .map(|((path, list, members, _), field)| {
            let row = format!("{path} = {members:?}");
            let strategy = with_keys(EDGE, |k| *list(k) = members);
            (row, strategy, field.as_deref())
        })
        .collect();
    check_strategies(rows);
}

// Factor: request=update, collection=contestKeys
// Proves: TC-039-001-N
#[test]
fn contest_keys_outside_their_rule_are_refused_by_their_path() {
    type Change = fn(&mut ContestKeys);
    let rows: [(&str, Change); 9] = [
        // Without newMultiplier, the class of a contest.
        ("highlights", |k| {
            k.highlights
                .retain(|e| e.highlight_class != HighlightClass::NewMultiplier)
        }),
        ("highlights[16].highlightClass", |k| {
            k.highlights[15].highlight_class = k.highlights[0].highlight_class
        }),
        ("rankingKeys.workedBeforeThing", |k| {
            k.ranking_keys.worked_before_thing = vec![WorkedBeforeThing::Dxcc]
        }),
        ("rankingKeys.workedBeforeScope", |k| {
            k.ranking_keys.worked_before_scope = Some(WorkedBeforeScope::Ever)
        }),
        ("rankingKeys.workedBeforeBasis", |k| {
            k.ranking_keys.worked_before_basis = Some(WorkedBeforeBasis::NotWorked)
        }),
        ("rankingKeys.region", |k| {
            k.ranking_keys.region = Some(RegionKind::All)
        }),
        ("rankingKeys.workedSince", |k| {
            k.ranking_keys.worked_since = Some(worked_since(WindowKind::All, None, None))
        }),
        ("rankingKeys.treat73AsCQ", |k| {
            k.ranking_keys.treat73_as_cq = Some(true)
        }),
        ("autoKeys.cqCalls", |k| k.auto_keys.cq_calls = 100),
    ];
    let mut bench = Bench::new();
    let contest = contest_table()[0].clone();
    let before = bench.values();
    for (field, change) in rows {
        let mut keys = keys_of(&contest);
        change(&mut keys);
        let answer = bench.update_contest_keys(&contest.id, keys);
        assert_row(&answer, Some(field), &format!("a contest's {field}"));
    }
    assert_eq!(bench.values(), before);
}

/// The limits of the bands in Hz: WSJT-X's table of the ADIF bands (ADIF_bands of
/// models/Bands.cpp), taken from ADIF 3.0.6. Without 2.5mm and 2mm, whose limits ADIF has changed
/// since, and submm, which that table lacks.
const BAND_LIMITS: [(&str, i64, i64); 30] = [
    ("2190m", 135_700, 137_800),
    ("630m", 472_000, 479_000),
    ("560m", 501_000, 504_000),
    ("160m", 1_800_000, 2_000_000),
    ("80m", 3_500_000, 4_000_000),
    ("60m", 5_060_000, 5_450_000),
    ("40m", 7_000_000, 7_300_000),
    ("30m", 10_100_000, 10_150_000),
    ("20m", 14_000_000, 14_350_000),
    ("17m", 18_068_000, 18_168_000),
    ("15m", 21_000_000, 21_450_000),
    ("12m", 24_890_000, 24_990_000),
    ("10m", 28_000_000, 29_700_000),
    ("8m", 40_000_000, 45_000_000),
    ("6m", 50_000_000, 54_000_000),
    ("5m", 54_000_001, 69_900_000),
    ("4m", 70_000_000, 71_000_000),
    ("2m", 144_000_000, 148_000_000),
    ("1.25m", 222_000_000, 225_000_000),
    ("70cm", 420_000_000, 450_000_000),
    ("33cm", 902_000_000, 928_000_000),
    ("23cm", 1_240_000_000, 1_300_000_000),
    ("13cm", 2_300_000_000, 2_450_000_000),
    ("9cm", 3_300_000_000, 3_500_000_000),
    ("6cm", 5_650_000_000, 5_925_000_000),
    ("3cm", 10_000_000_000, 10_500_000_000),
    ("1.25cm", 24_000_000_000, 24_250_000_000),
    ("6mm", 47_000_000_000, 47_200_000_000),
    ("4mm", 75_500_000_000, 81_000_000_000),
    ("1mm", 241_000_000_000, 250_000_000_000),
];

// Factor: collection=workingFrequencies
// Proves: TC-039-001-E
#[test]
fn working_frequency_takes_the_limits_of_each_band_and_refuses_the_next_hz() {
    let mut rows = Vec::new();
    for (band, low, high) in BAND_LIMITS {
        rows.extend([
            (band, low, None),
            (band, high, None),
            (band, low - 1, Some("dialFrequency")),
            (band, high + 1, Some("dialFrequency")),
        ]);
    }
    rows.push(("20M", 14_074_000, Some("band")));
    rows.push(("", 14_074_000, Some("band")));
    let mut bench = Bench::new();
    for (band, hz, field) in rows {
        let rev = bench.values().revision;
        let row = frequency(OperatingMode::Ft8, band, hz);
        let answer = bench.ask(op(), create_frequency(Some(rev), row));
        assert_row(&answer, field, &format!("{band:?} {hz} Hz"));
    }
}

// Factor: request=update, collection=stationRecords
// Proves: TC-039-001-E
#[test]
fn station_record_takes_its_rule_at_each_edge() {
    type Change = fn(&mut StationRecord);
    let rows: [(&str, Change, Option<&str>); 11] = [
        ("rxOffset 0", |r| r.rx_offset_hz = Some(0), None),
        (
            "rxOffset -1",
            |r| r.rx_offset_hz = Some(-1),
            Some("rxOffset"),
        ),
        ("rxOffset absent", |r| r.rx_offset_hz = None, None),
        ("txOffset 0", |r| r.tx_offset_hz = Some(0), None),
        (
            "txOffset -1",
            |r| r.tx_offset_hz = Some(-1),
            Some("txOffset"),
        ),
        ("txOffset absent", |r| r.tx_offset_hz = None, None),
        ("band absent", |r| r.band = None, None),
        (
            "band in capitals",
            |r| r.band = Some("20M".into()),
            Some("band"),
        ),
        (
            "the name of a strategy the settings do not hold",
            |r| r.selected_strategy_name = "Mine".into(),
            None,
        ),
        (
            "an empty strategy name",
            |r| r.selected_strategy_name = String::new(),
            None,
        ),
        (
            "a strategy name outside the rule of OperatingStrategy::name",
            |r| r.selected_strategy_name = " Zürich\n".repeat(strategy_limits::NAME_MAX),
            None,
        ),
    ];
    let mut bench = Bench::new();
    for (row, change, field) in rows {
        let mut r = record("A");
        change(&mut r);
        let before = bench.values();
        let answer = bench.ask(station(A), update_record(None, "A", r.clone()));
        assert_row(&answer, field, row);
        let v = bench.values();
        match field {
            None => assert_eq!(v.station_records, vec![r], "{row}"),
            Some(_) => assert_eq!(v, before, "{row}: changed nothing"),
        }
    }
}

// Proves: TC-039-001-N
#[test]
fn key_another_member_has_is_refused_as_existing() {
    let mut bench = Bench::new();
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    assert_taken(&bench.create_strategy(own_strategy("Yours")));
    assert_eq!(
        refusal(&bench.create_strategy(own_strategy("MINE"))),
        (SettingsRefusal::EntryExists, None),
        "keyed without regard to letter case"
    );
    assert_eq!(
        refusal(&bench.update_strategy("Yours", own_strategy("mine"))),
        (SettingsRefusal::EntryExists, None)
    );
    assert_taken(&bench.create_wanted("K1ABC"));
    assert_eq!(
        refusal(&bench.create_wanted("K1ABC")),
        (SettingsRefusal::EntryExists, None)
    );
    let rev = bench.values().revision;
    let existing = bench.values().working_frequencies[0].clone();
    let answer = bench.ask(op(), create_frequency(Some(rev), existing));
    assert_eq!(refusal(&answer), (SettingsRefusal::EntryExists, None));
}

// Proves: TC-039-001-E
#[test]
fn invalid_member_comes_before_an_existing_key() {
    let mut bench = Bench::new();
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    let mut again = own_strategy("Mine");
    again.ranking_keys.minimum_snr_db = Some(50);
    assert_eq!(
        refusal(&bench.create_strategy(again)),
        invalid("rankingKeys.minimumSnrDb")
    );
}

// Proves: TC-039-001-E
#[test]
fn existing_key_comes_before_a_revision_conflict() {
    let mut bench = Bench::new();
    let stale = bench.values().strategies_revision;
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    let answer = bench.ask(op(), create_strategy(Some(stale), own_strategy("Mine")));
    assert_eq!(refusal(&answer), (SettingsRefusal::EntryExists, None));
}

// Proves: TC-039-001-N
#[test]
fn request_from_another_revision_of_its_collection_is_refused() {
    let mut bench = Bench::new();
    let stale = bench.values().strategies_revision;
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    let answer = bench.ask(op(), create_strategy(Some(stale), own_strategy("Yours")));
    assert_eq!(refusal(&answer), (SettingsRefusal::RevisionConflict, None));
    // The collection's own revision counts, not the settings'.
    assert_taken(&bench.save(vec![SettingChange::HoldTx(true)]));
    assert_taken(&bench.create_strategy(own_strategy("Yours")));
    let wrev = bench.values().wanted_list_revision;
    assert_taken(&bench.create_wanted("K1ABC"));
    let answer = bench.ask(op(), create_wanted(Some(wrev), "W1AW"));
    assert_eq!(refusal(&answer), (SettingsRefusal::RevisionConflict, None));
}
