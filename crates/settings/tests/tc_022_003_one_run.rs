//! TC-022-003 'One run of the shack for its settings', verifying CL-005-01.
//!
//! Base run: every part was kept at the end of the last run and can be used; the saved
//! strategies are read as saved; no directory is named; qsoComment kept with
//! retainQSOComment off; no StationRecord kept.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::*;
use wsjt_rust_settings::*;

/// A run that changes every part through the settings' own requests; its files.
fn run_that_keeps_every_part() -> (Bench, SettingsValues) {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![
        SettingChange::Callsign("HB9BLA".into()),
        SettingChange::GridLocator("JN47".into()),
        SettingChange::QsoComment(Some("tnx".into())),
        SettingChange::DisplaySetting(DisplaySettingChange::Theme(Theme::Day)),
    ]));
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    assert_taken(&bench.create_wanted("K1ABC"));
    let contest = contest_table()[0].clone();
    assert_taken(&bench.update_contest_keys(&contest.id, changed_keys(&contest)));
    assert_taken(&bench.replace_contests(vec![own_contest("alpha_test", "Alpha Test"), contest]));
    let mw = most_wanted_json(&[(1, 246), (2, 518)]);
    assert_taken(&bench.fetch_most_wanted(Some(200), Some(mw.as_bytes())));
    assert_taken(&bench.fetch_country_file(Some(200), Some(CTY_TEXT.as_bytes())));
    let values = bench.values();
    (bench, values)
}

// Proves: TC-022-003-P
#[test]
fn start_takes_every_part_kept_at_the_end_of_the_last_run() {
    let (bench, before) = run_that_keeps_every_part();
    let mut expected = before.clone();
    expected.qso_comment = None;
    let next = bench.restart().values();
    assert_eq!(next, expected);
    assert_eq!(
        next.run_directory,
        files::run_in(None, false),
        "the program's"
    );
    assert!(next.unusable_saved.is_empty() && next.renamed_strategies.is_empty());
    assert_eq!(next.country_file_status.source, CountryFileSource::Fetched);
}

// Factor: kept=false
// Proves: TC-022-003-P
#[test]
fn first_start_gives_every_part_as_its_definition_gives_it() {
    let bench = Bench::asking();
    let v = bench.values();
    assert_eq!(
        (v.callsign.as_str(), v.grid_locator.as_str()),
        (ShackSettings::CALLSIGN, ShackSettings::GRID_LOCATOR)
    );
    assert_eq!(v.revision, ShackSettings::REVISION);
    assert_eq!(v.strategies_revision, ShackSettings::STRATEGIES_REVISION);
    assert_eq!(v.wanted_list_revision, ShackSettings::WANTED_LIST_REVISION);
    assert_eq!(v.retain_qso_comment, ShackSettings::RETAIN_QSO_COMMENT);
    assert_eq!(v.retain_tx_power, ShackSettings::RETAIN_TX_POWER);
    assert_eq!(
        v.retain_propagation_mode,
        ShackSettings::RETAIN_PROPAGATION_MODE
    );
    assert_eq!(v.slice_count, ShackSettings::SLICE_COUNT);
    assert_eq!(v.psk_spots_read, ShackSettings::PSK_SPOTS_READ);
    assert_eq!(v.psk_spots_used, ShackSettings::PSK_SPOTS_USED);
    assert_eq!(
        v.reception_reports_sent,
        ShackSettings::RECEPTION_REPORTS_SENT
    );
    assert_eq!(v.call_first, ShackSettings::CALL_FIRST);
    assert_eq!(v.hold_tx, ShackSettings::HOLD_TX);
    assert_eq!(v.repetition_limit, ShackSettings::REPETITION_LIMIT);
    assert_eq!(v.fox_verification_url, ShackSettings::FOX_VERIFICATION_URL);
    assert_eq!(v.enable_ap, ShackSettings::ENABLE_AP);
    assert_eq!(v.decode_depth, ShackSettings::DECODE_DEPTH);
    assert_eq!(v.super_fox_tolerance, ShackSettings::SUPER_FOX_TOLERANCE);
    assert_eq!(v.split, ShackSettings::SPLIT);
    assert_eq!(v.remember_tune_level, ShackSettings::REMEMBER_TUNE_LEVEL);
    assert_eq!(
        v.kept_common_audio_drive,
        ShackSettings::KEPT_COMMON_AUDIO_DRIVE
    );
    assert_eq!(v.web_bind, ShackSettings::WEB_BIND);
    assert_eq!(
        v.most_wanted_attribution,
        ShackSettings::MOST_WANTED_ATTRIBUTION
    );
    let d = v.display_settings;
    assert_eq!(
        (d.theme, d.waterfall_rows, d.zero_db, d.gain_db, d.speed),
        (
            DisplaySettings::THEME,
            DisplaySettings::WATERFALL_ROWS,
            DisplaySettings::ZERO_DB,
            DisplaySettings::GAIN_DB,
            DisplaySettings::SPEED
        )
    );
    assert_eq!(
        (
            d.flatten,
            d.spectrum_line,
            d.distance_in_miles,
            d.alert_sound,
            d.alert_notification
        ),
        (
            DisplaySettings::FLATTEN,
            DisplaySettings::SPECTRUM_LINE,
            DisplaySettings::DISTANCE_IN_MILES,
            DisplaySettings::ALERT_SOUND,
            DisplaySettings::ALERT_NOTIFICATION
        )
    );
    assert_eq!(
        (
            d.tx_messages_to_rx_frequency,
            d.show_fox_codes,
            d.signal_height_px
        ),
        (
            DisplaySettings::TX_MESSAGES_TO_RX_FREQUENCY,
            DisplaySettings::SHOW_FOX_CODES,
            None
        )
    );
    let absent = [
        &v.operator_callsign,
        &v.qso_comment,
        &v.gui_client,
        &v.station_ui_shown,
        &v.settings_directory,
        &v.psk_spots_broker,
        &v.input_audio_endpoint,
        &v.output_audio_endpoint,
        &v.flex_radio_address,
        &v.flex_discovery_address,
        &v.tqsl_path,
        &v.web_origin,
        &v.contest_selected_at,
    ];
    assert!(v.selected_contest.is_none() && v.selection_end.is_none());
    assert!(absent.iter().all(|a| a.is_none()), "{absent:?}");
    assert!(v.radio.is_none() && v.shack_continent.is_none() && v.flex_register_port.is_none());
    assert!(
        v.station_records.is_empty() && v.station_ui_places.is_empty() && v.cq_words.is_empty()
    );
    assert_eq!(v.lotw_station_locations, []);
    assert!(
        v.kept_audio_drives.is_empty()
            && v.kept_tune_levels.is_empty()
            && v.kept_tx_powers.is_empty()
    );
    assert!(
        v.shack_id.len() == 7
            && v.shack_id
                .chars()
                .all(|c| matches!(c, '0'..='9' | 'a'..='f'))
    );
    assert_eq!(
        v.operating_strategies,
        builtin_operating_strategies(),
        "no saved strategy"
    );
    assert!(v.wanted_list.is_empty() && v.most_wanted_list_in_use.is_none());
    assert_eq!(v.contests, contest_table());
    assert_eq!(v.country_file_status.source, CountryFileSource::Bundled);
    assert_eq!(
        v.udp_targets,
        vec![UDPTarget {
            address: "127.0.0.1".into(),
            port: 2237,
            enabled: true,
            messages: vec![
                UDPMessage::Heartbeat,
                UDPMessage::Status,
                UDPMessage::Decode,
                UDPMessage::Clear,
                UDPMessage::QsoLogged,
                UDPMessage::LoggedAdif,
                UDPMessage::Close,
            ],
            multicast_ttl: 1,
            multicast_interface: None,
        }]
    );
    assert!(v.unusable_saved.is_empty() && v.renamed_strategies.is_empty());
}

/// WSJT-X's default working frequencies, its FT8 and FT4 rows of every region
/// (default_frequency_list of models/FrequencyList.cpp at the behaviour baseline).
fn wsjtx_default_frequencies() -> Vec<WorkingFrequency> {
    use OperatingMode::{Ft4, Ft8};
    let rows: [(OperatingMode, &str, i64); 37] = [
        (Ft8, "160m", 1_840_000),
        (Ft8, "80m", 3_567_000),
        (Ft8, "80m", 3_573_000),
        (Ft4, "80m", 3_575_000),
        (Ft4, "80m", 3_568_000),
        (Ft8, "60m", 5_357_000),
        (Ft4, "60m", 5_357_000),
        (Ft8, "40m", 7_056_000),
        (Ft8, "40m", 7_074_000),
        (Ft4, "40m", 7_047_500),
        (Ft8, "30m", 10_131_000),
        (Ft8, "30m", 10_136_000),
        (Ft4, "30m", 10_140_000),
        (Ft8, "20m", 14_074_000),
        (Ft8, "20m", 14_090_000),
        (Ft4, "20m", 14_080_000),
        (Ft8, "17m", 18_095_000),
        (Ft8, "17m", 18_100_000),
        (Ft4, "17m", 18_104_000),
        (Ft8, "15m", 21_074_000),
        (Ft8, "15m", 21_091_000),
        (Ft4, "15m", 21_140_000),
        (Ft8, "12m", 24_911_000),
        (Ft8, "12m", 24_915_000),
        (Ft4, "12m", 24_919_000),
        (Ft8, "10m", 28_074_000),
        (Ft8, "10m", 28_091_000),
        (Ft4, "10m", 28_180_000),
        (Ft8, "6m", 50_313_000),
        (Ft4, "6m", 50_318_000),
        (Ft8, "6m", 50_323_000),
        (Ft8, "4m", 70_154_000),
        (Ft4, "2m", 144_170_000),
        (Ft8, "2m", 144_174_000),
        (Ft8, "1.25m", 222_174_000),
        (Ft8, "70cm", 432_174_000),
        (Ft8, "23cm", 1_296_174_000),
    ];
    let mut v: Vec<WorkingFrequency> = rows
        .iter()
        .map(|(m, b, hz)| frequency(*m, b, *hz))
        .collect();
    v.sort_by_key(|f| (f.dial_frequency_hz, f.operating_mode == OperatingMode::Ft4));
    v
}

// Factor: kept=false, the working frequencies
// Proves: TC-022-003-P
#[test]
fn first_start_gives_wsjtx_default_working_frequencies() {
    let mut got = Bench::asking().values().working_frequencies;
    got.sort_by_key(|f| (f.dial_frequency_hz, f.operating_mode == OperatingMode::Ft4));
    assert_eq!(got, wsjtx_default_frequencies());
}

// Factor: kept=false, shackId
// Proves: TC-022-003-E
#[test]
fn shack_id_drawn_at_the_first_start_is_kept_from_run_to_run() {
    let mut bench = Bench::asking();
    let id = bench.values().shack_id;
    assert_taken(&files::create_settings(&mut bench));
    assert_eq!(bench.restart().values().shack_id, id, "kept with the new");
    assert_taken(&bench.save(vec![SettingChange::HoldTx(true)]));
    assert_eq!(bench.restart().values().shack_id, id);
}

// Factor: strategiesRead=builtinOtherCase
// Proves: TC-022-003-P
#[test]
fn saved_strategy_with_a_builtins_name_in_another_case_is_read_as_a_copy() {
    let lower = builtin_name(4).to_lowercase();
    let storage = Rc::new(RefCell::new(StorageState::default()));
    storage.borrow_mut().put(
        None,
        KeptPart::OperatingStrategies {
            strategies: vec![own_strategy(&lower), own_strategy(&format!("{lower} copy"))],
            strategies_revision: 2,
        },
    );
    let mut bench = Bench::start(Setup::default(), storage);
    let v = bench.values();
    let renamed = format!("{lower} copy 2");
    let names: Vec<String> = v.operating_strategies[builtin_operating_strategies().len()..]
        .iter()
        .map(|s| s.name.clone())
        .collect();
    assert_eq!(names, vec![renamed.clone(), format!("{lower} copy")]);
    assert_eq!(
        v.renamed_strategies,
        vec![RenamedStrategy {
            saved_name: lower.clone(),
            read_name: renamed
        }]
    );
    assert_eq!(
        v.operating_strategies[4],
        builtin(&builtin_name(4)),
        "the built-in unchanged"
    );
    // Until the next change of the strategies.
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    assert!(bench.values().renamed_strategies.is_empty());
}

// Factor: strategiesRead=builtinOtherCase, the first copy name free
// Proves: TC-022-003-E
#[test]
fn first_free_copy_name_is_a_blank_and_copy() {
    let upper = builtin_name(5).to_lowercase();
    assert_ne!(upper, builtin_name(5), "a name that letter case changes");
    let storage = Rc::new(RefCell::new(StorageState::default()));
    storage.borrow_mut().put(
        None,
        KeptPart::OperatingStrategies {
            strategies: vec![own_strategy(&upper)],
            strategies_revision: 1,
        },
    );
    let v = Bench::start(Setup::default(), storage).values();
    assert_eq!(v.renamed_strategies[0].read_name, format!("{upper} copy"));
}

// Factor: strategiesRead=builtinChanged
// Proves: TC-022-003-P
#[test]
fn saved_strategy_with_exactly_a_builtins_name_is_that_builtin_changed() {
    let name = builtin_name(4);
    let mine = changed(builtin(&name));
    let storage = Rc::new(RefCell::new(StorageState::default()));
    storage.borrow_mut().put(
        None,
        KeptPart::OperatingStrategies {
            strategies: vec![mine.clone()],
            strategies_revision: 1,
        },
    );
    let v = Bench::start(Setup::default(), storage).values();
    let mut expected = builtin_operating_strategies();
    expected[4] = mine;
    assert_eq!(v.operating_strategies, expected);
    assert!(v.renamed_strategies.is_empty());
}

// Factor: unusablePart=each of the six parts a directory holds
// Proves: TC-022-003-N
#[test]
fn part_that_cannot_be_read_counts_as_never_kept_and_is_named() {
    let (bench, kept) = run_that_keeps_every_part();
    let fresh = Bench::new().values();
    let parts = [
        (SavedPart::ShackSettings, KeptPartKind::ShackSettings),
        (
            SavedPart::OperatingStrategies,
            KeptPartKind::OperatingStrategies,
        ),
        (SavedPart::WantedList, KeptPartKind::WantedList),
        (SavedPart::MostWantedList, KeptPartKind::MostWantedList),
        (SavedPart::ContestFile, KeptPartKind::ContestFile),
        (SavedPart::CountryFile, KeptPartKind::CountryFile),
    ];
    for (saved, kind) in parts {
        let good = bench.storage.borrow().get(None, kind);
        bench
            .storage
            .borrow_mut()
            .put_read(None, kind, KeptRead::Unreadable);
        let next = bench.restart();
        let v = next.values();
        assert_eq!(v.unusable_saved, vec![saved], "{saved:?}");
        match saved {
            SavedPart::ShackSettings => {
                assert_eq!(v.callsign, fresh.callsign);
                assert_eq!(v.revision, ShackSettings::REVISION);
                assert_ne!(v.shack_id, kept.shack_id, "shackId drawn anew");
                assert_eq!(v.operating_strategies, kept.operating_strategies);
            }
            SavedPart::OperatingStrategies => {
                assert_eq!(v.operating_strategies, builtin_operating_strategies());
                assert_eq!(v.callsign, kept.callsign);
            }
            SavedPart::WantedList => assert!(v.wanted_list.is_empty()),
            SavedPart::MostWantedList => assert!(v.most_wanted_list_in_use.is_none()),
            SavedPart::ContestFile => {
                // The shipped file, each contest with the keys kept for its id ('CL-098-02').
                let mut shipped = contest_table();
                let keys = changed_keys(&shipped[0]);
                shipped[0].ranking_keys = keys.ranking_keys;
                shipped[0].auto_keys = keys.auto_keys;
                shipped[0].operator_alert_sound = keys.operator_alert_sound;
                shipped[0].highlights = keys.highlights;
                assert_eq!(v.contests, shipped);
            }
            SavedPart::CountryFile => {
                assert_eq!(v.country_file_status, fresh.country_file_status);
                assert_eq!(v.wanted_list, kept.wanted_list);
            }
            SavedPart::SettingsDirectory => {
                unreachable!("the small file, no part of a directory: settings_files.rs")
            }
        }
        assert_eq!(
            next.storage.borrow().get(None, kind),
            KeptRead::Unreadable,
            "{saved:?} left as it is until its next change"
        );
        bench.storage.borrow_mut().put_read(None, kind, good);
    }
}

// Factor: unusablePart=shackSettings, by a value outside its rule
// Proves: TC-022-003-N
#[test]
fn shack_settings_with_a_value_outside_its_rule_cannot_be_used() {
    let rows: [fn(&mut KeptShackSettings); 3] = [
        |k| k.callsign = "x".into(),
        |k| k.display_settings.gain_db = 200,
        |k| k.station_records = vec![record("A"), record("A")],
    ];
    for (i, f) in rows.into_iter().enumerate() {
        let storage = storage_with_shack(f);
        let v = Bench::start(Setup::default(), storage).values();
        assert_eq!(v.unusable_saved, vec![SavedPart::ShackSettings], "row {i}");
        assert_eq!(v.revision, ShackSettings::REVISION, "row {i}");
    }
}

// Factor: unusablePart=noPart, the two rules of a change only
// Proves: TC-022-003-E
#[test]
fn slice_count_above_the_offer_and_a_radio_off_the_list_are_taken_at_the_start() {
    let storage = storage_with_shack(|k| {
        k.slice_count = 5;
        k.radio = Some(cat("Gone Rig"));
        k.callsign = "HB9BLA".into();
    });
    let v = Bench::start(Setup::default(), storage).values();
    assert!(v.unusable_saved.is_empty(), "{:?}", v.unusable_saved);
    assert_eq!(
        (v.slice_count, v.radio, v.callsign.as_str()),
        (5, Some(cat("Gone Rig")), "HB9BLA")
    );
}

// Factor: unusablePart=operatingStrategies, by their rules
// Proves: TC-022-003-E
#[test]
fn saved_strategies_are_taken_whole_up_to_their_limit_or_not_at_all() {
    let max = strategy_limits::OPERATING_STRATEGIES_MAX;
    let many = |n: usize| {
        (0..n)
            .map(|i| own_strategy(&format!("Mine {i}")))
            .collect::<Vec<_>>()
    };
    let start = |strategies: Vec<OperatingStrategy>| {
        let storage = Rc::new(RefCell::new(StorageState::default()));
        storage.borrow_mut().put(
            None,
            KeptPart::OperatingStrategies {
                strategies,
                strategies_revision: 1,
            },
        );
        Bench::start(Setup::default(), storage).values()
    };
    let v = start(many(max));
    assert!(v.unusable_saved.is_empty());
    assert_eq!(
        v.operating_strategies.len(),
        builtin_operating_strategies().len() + max
    );
    let refused_rows = [
        many(max + 1),
        vec![own_strategy("Mine"), own_strategy("MINE")],
        vec![own_strategy("Mine"), own_strategy(" bad")],
    ];
    for strategies in refused_rows {
        let v = start(strategies);
        assert_eq!(v.unusable_saved, vec![SavedPart::OperatingStrategies]);
        assert_eq!(
            v.operating_strategies,
            builtin_operating_strategies(),
            "none taken"
        );
    }
}

// Factor: changedAfter=ofUnusablePart
// Proves: TC-022-003-P
#[test]
fn change_after_an_unusable_part_keeps_it_aside_first_and_the_change_in_its_place() {
    let storage = Rc::new(RefCell::new(StorageState::default()));
    storage
        .borrow_mut()
        .put_read(None, KeptPartKind::ShackSettings, KeptRead::Unreadable);
    let mut bench = Bench::start(Setup::default(), storage);
    assert_taken(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
    let st = bench.storage.borrow();
    assert_eq!(
        st.set_aside,
        vec![(None, KeptPartKind::ShackSettings, KeptRead::Unreadable)],
        "kept aside, never deleted"
    );
    let KeptRead::Read(KeptPart::ShackSettings(kept)) = st.get(None, KeptPartKind::ShackSettings)
    else {
        panic!("the change kept in its place")
    };
    assert_eq!(kept.callsign, "HB9BLA");
    drop(st);
    assert_eq!(
        bench.values().unusable_saved,
        vec![SavedPart::ShackSettings],
        "for the run"
    );
}

// Factor: changedAfter=ofUnusablePart, its keeping aside fails
// Proves: TC-022-003-N
#[test]
fn change_whose_keeping_aside_fails_fails_as_one_that_cannot_be_kept() {
    let storage = Rc::new(RefCell::new(StorageState::default()));
    storage
        .borrow_mut()
        .put_read(None, KeptPartKind::ShackSettings, KeptRead::Unreadable);
    let mut bench = Bench::start(Setup::default(), storage);
    let before = bench.values();
    bench.fail_keepings();
    let f = failed(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values(), before);
    assert_eq!(
        bench
            .storage
            .borrow()
            .get(None, KeptPartKind::ShackSettings),
        KeptRead::Unreadable
    );
}

// Factor: commentRetained=true
// Proves: TC-022-003-P
#[test]
fn comment_is_taken_while_retain_is_on() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![
        SettingChange::RetainQsoComment(true),
        SettingChange::QsoComment(Some("tnx".into())),
    ]));
    assert_eq!(bench.restart().values().qso_comment.as_deref(), Some("tnx"));
}

// Factor: directoryNamed=namedAndThere
// Proves: TC-022-003-P
#[test]
fn settings_are_taken_from_the_directory_the_small_file_names() {
    let storage = storage_with_shack(|k| k.callsign = "DL1ABC".into());
    let mut theirs = kept_from(&Bench::new().values());
    theirs.callsign = "HB9BLA".into();
    storage.borrow_mut().named_directory = Some("D:/shack".into());
    storage
        .borrow_mut()
        .put(Some("D:/shack"), KeptPart::ShackSettings(Box::new(theirs)));
    let mut bench = Bench::start(Setup::default(), storage);
    let v = bench.values();
    assert_eq!(v.callsign, "HB9BLA");
    assert_eq!(v.settings_directory.as_deref(), Some("D:/shack"));
    assert_eq!(v.unusable_saved, vec![]);
    let run = files::run_in(Some("D:/shack".into()), false);
    assert_eq!(v.run_directory, run);
    // A change of settingsDirectory leaves it for the rest of the run.
    assert_taken(&bench.save(vec![SettingChange::SettingsDirectory(None)]));
    assert_eq!(bench.values().run_directory, run);
}

// Factor: directoryNamed=namedAndThere, the directory holds no settings
// Proves: TC-022-003-E
#[test]
fn named_directory_without_settings_counts_as_never_kept() {
    let storage = storage_with_shack(|k| k.callsign = "DL1ABC".into());
    storage.borrow_mut().named_directory = Some("D:/empty".into());
    let v = Bench::start(Setup::default(), storage).values();
    assert_eq!(v.callsign, ShackSettings::CALLSIGN);
    assert!(v.unusable_saved.is_empty());
}

// Factor: stationRecordKept=true
// Proves: TC-022-003-P
#[test]
fn kept_station_record_is_taken_with_the_shack_settings() {
    let mut bench = Bench::start(Setup::default(), storage_with_shack(|_| ()));
    let mut r = record("C");
    r.tx_power = Some("50 W".into());
    assert_taken(&bench.ask(
        station(StationLetter::C),
        update_record(None, "C", r.clone()),
    ));
    assert_eq!(bench.restart().values().station_records, vec![r]);
}
