//! TC-039-001 'A member of a collection created, changed and deleted', verifying CL-039-01.
//!
//! Base run: the operator creates an operating strategy of his own over shackSettingsUI, made
//! from strategiesRevision as it stands.

mod common;

use common::*;
use wstx_settings::*;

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
fn request_that_cannot_be_kept_fails_and_changes_nothing() {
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
