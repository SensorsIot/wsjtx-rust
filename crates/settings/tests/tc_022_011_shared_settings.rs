//! TC-022-011 'The shack's settings read and changed by its stations', verifying CL-005-07.
//!
//! Base run: a change the operator asks for over shackSettingsUI, from the revision as it
//! stands; no view change.

mod common;

use common::*;
use wsjt_rust_settings::*;

use SettingsConnection as C;
use StationLetter::A;

// Proves: TC-022-011-P
#[test]
fn asked_change_counts_once_for_every_station_and_revision_is_kept() {
    let mut bench = Bench::new();
    assert_eq!(
        bench.values().revision,
        ShackSettings::REVISION,
        "0 while never kept"
    );
    assert_taken(&bench.save(vec![SettingChange::CallFirst(false)]));
    assert_taken(&bench.save(vec![SettingChange::HoldTx(true)]));
    let v = bench.values();
    assert_eq!(
        v.revision,
        ShackSettings::REVISION + 2,
        "one higher with each change"
    );
    assert!(
        !v.call_first && v.hold_tx,
        "every reader finds the change at once"
    );
    assert_eq!(
        bench.restart().values().revision,
        v.revision,
        "kept with the settings"
    );
}

// Factor: change=recordUpdatedMeanwhile
// Proves: TC-022-011-E
#[test]
fn record_updated_meanwhile_raises_no_revision_and_refuses_nothing() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let answer = bench.ask(station(A), update_record(None, "A", record("A")));
    assert_taken(&answer);
    assert_eq!(bench.values().revision, rev);
    let answer = bench.ask(op(), save(Some(rev), vec![SettingChange::HoldTx(true)]));
    assert_taken(&answer);
}

// Factor: change=catPlaceKeptMeanwhile
// Proves: TC-022-011-E
#[test]
fn cat_place_kept_meanwhile_raises_no_revision_and_refuses_nothing() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let place = cat_place("COM4", 9600);
    let kept = save(None, vec![SettingChange::CatPlace(Some(place.clone()))]);
    assert_taken(&bench.ask(C::RadioControllerSettings, kept));
    let v = bench.values();
    assert_eq!(v.cat_place, Some(place.clone()), "every reader finds it");
    assert_eq!(v.revision, rev, "it counts as no change");
    let answer = bench.ask(op(), save(Some(rev), vec![SettingChange::HoldTx(true)]));
    assert_taken(&answer);
    let next = bench.restart().values();
    assert_eq!(next.cat_place, Some(place), "kept to the next run");
    assert_eq!(next.revision, rev + 1);
}

// Factor: viewChange=taken
// Proves: TC-022-011-P
#[test]
fn view_change_is_taken_without_revision_and_a_form_change_from_before_still_is() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let views = [
        vec![SettingChange::StationUIShown(Some("B".into()))],
        vec![SettingChange::StationUIPlaces(vec![place("A")])],
        vec![
            SettingChange::DisplaySetting(DisplaySettingChange::ZeroDb(5)),
            SettingChange::DisplaySetting(DisplaySettingChange::GainDb(60)),
            SettingChange::DisplaySetting(DisplaySettingChange::Speed(2.0)),
            SettingChange::DisplaySetting(DisplaySettingChange::SignalHeightPx(Some(12))),
        ],
    ];
    for changes in views {
        assert_taken(&bench.save_view(changes));
        assert_eq!(
            bench.values().revision,
            rev,
            "a view change leaves revision"
        );
    }
    let v = bench.values();
    assert_eq!(v.station_ui_shown.as_deref(), Some("B"));
    assert_eq!(v.display_settings.gain_db, 60);
    assert_eq!(
        bench.restart().values().station_ui_shown.as_deref(),
        Some("B"),
        "kept"
    );
    let answer = bench.ask(op(), save(Some(rev), vec![SettingChange::HoldTx(true)]));
    assert_taken(&answer);
}

// Factor: viewChange=taken, with a revision
// Proves: TC-022-011-N
#[test]
fn view_change_with_a_revision_is_refused_by_its_form() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let answer = bench.ask(
        op(),
        save(
            Some(rev),
            vec![SettingChange::StationUIShown(Some("B".into()))],
        ),
    );
    assert_eq!(refusal(&answer), invalid("expectedRevision"));
}

// Proves: TC-022-011-N
#[test]
fn view_value_with_another_value_is_no_view_change_and_needs_its_revision() {
    let mut bench = Bench::new();
    let answer = bench.save_view(vec![
        SettingChange::StationUIShown(Some("B".into())),
        SettingChange::HoldTx(true),
    ]);
    assert_eq!(refusal(&answer), invalid("expectedRevision"));
}

// Factor: viewChange=taken, never revisionConflict
// Proves: TC-022-011-E
#[test]
fn view_change_after_other_changes_is_never_a_revision_conflict() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::HoldTx(true)]));
    assert_taken(&bench.save_view(vec![SettingChange::StationUIShown(Some("C".into()))]));
}

// Proves: TC-022-011-P
#[test]
fn waterfall_adjustment_over_settings_ui_is_a_view_change() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let answer = bench.ask(
        C::SettingsUI(A),
        save(
            None,
            vec![SettingChange::DisplaySetting(DisplaySettingChange::ZeroDb(
                -3,
            ))],
        ),
    );
    assert_taken(&answer);
    assert_eq!(bench.values().display_settings.zero_db, -3);
    assert_eq!(bench.values().revision, rev);
}

// Proves: TC-022-011-P
#[test]
fn contest_chosen_over_settings_ui_leaves_the_revision() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let contest = contest_table()[0].id.clone();
    for id in [Some(contest.as_str()), None] {
        assert_taken(&bench.ask(C::SettingsUI(StationLetter::B), select_contest(id)));
        assert_eq!(bench.values().revision, rev, "{id:?}");
    }
    let answer = bench.ask(op(), save(Some(rev), vec![SettingChange::HoldTx(true)]));
    assert_taken(&answer);
}

// Proves: TC-022-011-N
#[test]
fn contest_is_chosen_over_settings_ui_alone() {
    let mut bench = Bench::new();
    // While Auto is on: the connection is judged first.
    bench.shack(ShackAttribute::AutoOnAtStations, |s| {
        s.auto_on_at_stations = vec![true]
    });
    let before = bench.values();
    for connection in [
        C::ShackSettingsUI,
        C::RadioControllerSettings,
        C::StationSettings(A),
        C::RankingSettings(A),
        C::QsoSettings(A),
        C::AutoSettings(A),
        C::ReceiveSettings(A),
        C::BandPictureSettings(A),
        C::ShackLogSettings,
    ] {
        let contest = contest_table()[0].id.clone();
        for id in [Some(contest.as_str()), None] {
            let answer = bench.ask(connection, select_contest(id));
            assert_eq!(
                refusal(&answer),
                (SettingsRefusal::InvalidSettings, None),
                "{connection:?}"
            );
            assert_eq!(bench.values(), before, "{connection:?}");
        }
    }
}

// Proves: TC-022-011-N
#[test]
fn settings_ui_carries_no_other_save_and_no_request_of_another_kind() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let ui = C::SettingsUI(A);
    let theme = save(
        None,
        vec![SettingChange::DisplaySetting(DisplaySettingChange::Theme(
            Theme::Day,
        ))],
    );
    assert_eq!(
        refusal(&bench.ask(ui, theme)),
        invalid("displaySettings.theme")
    );
    let with_rev = save(
        Some(rev),
        vec![SettingChange::DisplaySetting(DisplaySettingChange::ZeroDb(
            1,
        ))],
    );
    assert_eq!(
        refusal(&bench.ask(ui, with_rev)),
        invalid("expectedRevision")
    );
    let of_another_kind = [
        SettingsRequest::ListAudioEndpoints(ListAudioEndpoints),
        SettingsRequest::ResetFrequencies(ResetFrequencies {
            expected_revision: Some(rev),
        }),
        SettingsRequest::ReplaceContestFile(ReplaceContestFile {
            contests: contest_table(),
        }),
        SettingsRequest::UseShippedContests(UseShippedContests),
        SettingsRequest::UpdateMostWanted(UpdateMostWanted),
        SettingsRequest::UpdateCountryFile(UpdateCountryFile),
        wanted_worked("K1ABC"),
    ];
    let before = bench.values();
    for request in of_another_kind {
        assert_eq!(
            refusal(&bench.ask(ui, request.clone())),
            (SettingsRefusal::InvalidSettings, None),
            "{request:?}"
        );
        assert_eq!(bench.values(), before, "{request:?}");
    }
}

// Factor: wantedEntry=created
// Proves: TC-022-011-P
#[test]
fn wanted_entry_created_over_settings_ui_counts_with_the_wanted_list_alone() {
    let mut bench = Bench::new();
    let before = bench.values();
    bench.set_time(T0 + 5_000);
    let request = create_wanted(Some(before.wanted_list_revision), "K1ABC");
    assert_taken(&bench.ask(C::SettingsUI(A), request));
    let after = bench.values();
    let entry = WantedEntry {
        pattern: "K1ABC".into(),
        added_utc_ms: T0 + 5_000,
    };
    assert_eq!(
        after.wanted_list,
        [entry],
        "added when the settings take it"
    );
    assert_eq!(after.wanted_list_revision, before.wanted_list_revision + 1);
    assert_eq!(after.revision, before.revision);
    let next = bench.restart().values();
    assert_eq!(next.wanted_list, after.wanted_list, "kept to the next run");
}

// Factor: wantedEntry=deleted
// Proves: TC-022-011-P
#[test]
fn wanted_entry_deleted_over_settings_ui_counts_with_the_wanted_list_alone() {
    let mut bench = Bench::new();
    assert_taken(&bench.create_wanted("K1*"));
    assert_taken(&bench.create_wanted("K1ABC"));
    let before = bench.values();
    let request = delete(
        SettingsCollection::WantedList,
        Some(before.wanted_list_revision),
        "K1ABC",
    );
    assert_taken(&bench.ask(C::SettingsUI(StationLetter::B), request));
    let after = bench.values();
    assert_eq!(
        after.wanted_list,
        before.wanted_list[..1],
        "the entry of that very key alone"
    );
    assert_eq!(after.wanted_list_revision, before.wanted_list_revision + 1);
    assert_eq!(after.revision, before.revision);
}

/// Each with the revision it needs, and without: the connection is judged first.
// Proves: TC-022-011-N
#[test]
fn settings_ui_carries_no_entry_of_another_collection_and_no_update() {
    use SettingsCollection as S;
    let mut bench = Bench::new();
    assert_taken(&bench.create_strategy(own_strategy("Mine")));
    assert_taken(&bench.create_wanted("K1ABC"));
    let v = bench.values();
    let row = v.working_frequencies[0].clone();
    let mode = match row.operating_mode {
        OperatingMode::Ft8 => "FT8",
        OperatingMode::Ft4 => "FT4",
    };
    let row_key = format!("{mode} {} {}", row.band, row.dial_frequency_hz);
    let contest = contest_table()[0].clone();
    let create_empty = |collection, rev| {
        SettingsRequest::CreateEntry(Box::new(CreateEntry {
            collection,
            expected_revision: rev,
            operating_strategy: None,
            wanted: None,
            frequency: None,
        }))
    };
    let requests = |strategies: Option<i64>, wanted: Option<i64>, settings: Option<i64>| {
        vec![
            create_strategy(strategies, own_strategy("Other")),
            create_frequency(settings, frequency(OperatingMode::Ft8, "20m", 14_071_000)),
            create_empty(S::StationRecords, settings),
            create_empty(S::ContestKeys, settings),
            delete(S::OperatingStrategies, strategies, "Mine"),
            delete(S::WorkingFrequencies, settings, &row_key),
            delete(S::StationRecords, settings, "A"),
            delete(S::ContestKeys, settings, &contest.id),
            update_strategy(strategies, "Mine", changed(own_strategy("Mine"))),
            SettingsRequest::UpdateEntry(Box::new(update(S::WantedList, wanted, "K1ABC"))),
            update_frequency(settings, &row_key, row.clone()),
            update_record(settings, "A", record("A")),
            update_contest_keys(settings, &contest.id, changed_keys(&contest)),
        ]
    };
    let made_from_now = requests(
        Some(v.strategies_revision),
        Some(v.wanted_list_revision),
        Some(v.revision),
    );
    for request in made_from_now.into_iter().chain(requests(None, None, None)) {
        assert_eq!(
            refusal(&bench.ask(C::SettingsUI(A), request.clone())),
            invalid("collection"),
            "{request:?}"
        );
        assert_eq!(bench.values(), v, "{request:?}");
    }
}

/// The wanted list counts by its own revision: that of the settings is another one's.
// Proves: TC-022-011-N
#[test]
fn wanted_entry_over_settings_ui_needs_the_wanted_lists_revision_as_it_stands() {
    let mut bench = Bench::new();
    for hold_tx in [true, false, true] {
        assert_taken(&bench.save(vec![SettingChange::HoldTx(hold_tx)]));
    }
    assert_taken(&bench.create_wanted("K1ABC"));
    let v = bench.values();
    let now = v.wanted_list_revision;
    let conflict = (SettingsRefusal::RevisionConflict, None);
    assert!(v.revision > now + 1, "a revision of its own");
    let rows = [
        (None, invalid("expectedRevision")),
        (Some(now - 1), conflict.clone()),
        (Some(now + 1), conflict.clone()),
        (Some(v.revision), conflict),
    ];
    for (rev, expected) in rows {
        for request in [
            create_wanted(rev, "DL1XYZ"),
            delete(SettingsCollection::WantedList, rev, "K1ABC"),
        ] {
            let answer = bench.ask(C::SettingsUI(A), request.clone());
            assert_eq!(refusal(&answer), expected, "{request:?}");
            assert_eq!(bench.values(), v, "{request:?}");
        }
    }
}

/// Also from an old revision: that the list does not fit the request is judged before it.
// Proves: TC-022-011-N
#[test]
fn wanted_entry_the_list_does_not_fit_is_refused_over_settings_ui() {
    let mut bench = Bench::new();
    assert_taken(&bench.create_wanted("K1ABC"));
    let v = bench.values();
    let now = v.wanted_list_revision;
    for rev in [now, now - 1] {
        let exists = bench.ask(C::SettingsUI(A), create_wanted(Some(rev), "K1ABC"));
        assert_eq!(refusal(&exists), (SettingsRefusal::EntryExists, None));
        let unknown = delete(SettingsCollection::WantedList, Some(rev), "DL1XYZ");
        let unknown = bench.ask(C::SettingsUI(A), unknown);
        assert_eq!(refusal(&unknown), (SettingsRefusal::EntryUnknown, None));
        assert_eq!(bench.values(), v);
    }
}

// Proves: TC-022-011-P
#[test]
fn parts_own_requests_of_their_lists_are_taken_without_revision() {
    let setup = Setup {
        shack: ShackState {
            slices_offered: 4,
            ..ShackState::default()
        },
        ..Setup::default()
    };
    let mut bench = Bench::with(setup);
    // Everything runs that refuses the operator's change of the radio.
    bench.shack(ShackAttribute::AutoOnAtStations, |s| {
        s.auto_on_at_stations = vec![true]
    });
    bench.shack(ShackAttribute::QsoActiveAtStations, |s| {
        s.qso_active_at_stations = vec![true]
    });
    bench.shack(ShackAttribute::OnAirAtStations, |s| {
        s.on_air_at_stations = vec![true]
    });
    bench.shack(ShackAttribute::TuneOnAtStations, |s| {
        s.tune_on_at_stations = vec![true]
    });
    let rev = bench.values().revision;
    let rc = C::RadioControllerSettings;
    let level = BandLevel {
        band: "20m".into(),
        drive_db: -10,
    };
    let power = BandPower {
        band: "20m".into(),
        power_pct: 50,
    };
    let own = [
        (rc, vec![SettingChange::Radio(Some(cat("Icom IC-7300")))]),
        (rc, vec![SettingChange::SliceCount(2)]),
        (
            rc,
            vec![SettingChange::KeptAudioDrives(vec![level.clone()])],
        ),
        (rc, vec![SettingChange::KeptTuneLevels(vec![level])]),
        (rc, vec![SettingChange::KeptTxPowers(vec![power])]),
        (rc, vec![SettingChange::KeptCommonAudioDrive(-6)]),
    ];
    let n = own.len() as i64;
    for (connection, changes) in own {
        let answer = bench.ask(connection, save(None, changes.clone()));
        assert!(
            matches!(answer, SettingsAnswer::Taken(_)),
            "{changes:?}: {answer:?}"
        );
    }
    let v = bench.values();
    assert_eq!(
        v.radio,
        Some(cat("Icom IC-7300")),
        "a part's own request passes the refusal inUse"
    );
    assert_eq!((v.slice_count, v.kept_common_audio_drive), (2, -6));
    assert_eq!(v.revision, rev + n, "each counts as one change");
}

// Proves: TC-022-011-E
#[test]
fn radio_controllers_kept_levels_and_powers_take_their_rule_at_each_edge() {
    type Levels = fn(Vec<BandLevel>) -> SettingChange;
    let mut rows: Vec<(SettingChange, Option<String>)> = Vec::new();
    let level = |band: &str, db: i64| BandLevel {
        band: band.into(),
        drive_db: db,
    };
    let lists: [(&str, Levels); 2] = [
        ("keptAudioDrives", SettingChange::KeptAudioDrives),
        ("keptTuneLevels", SettingChange::KeptTuneLevels),
    ];
    let (min, max) = (audio_drive::LEVEL_MIN_DB, audio_drive::LEVEL_MAX_DB);
    for (name, list) in lists {
        let every = adif_bands().iter().map(|b| level(b, max)).collect();
        let at = |path: &str| Some(format!("{name}{path}"));
        rows.extend([
            (list(vec![]), None),
            (list(every), None),
            (list(vec![level("20m", min)]), None),
            (list(vec![level("20m", max)]), None),
            (list(vec![level("20m", min - 1)]), at("[1].driveDb")),
            (
                list(vec![level("40m", max), level("20m", max + 1)]),
                at("[2].driveDb"),
            ),
            (list(vec![level("20M", max)]), at("[1].band")),
            (list(vec![level("", max)]), at("[1].band")),
            (
                list(vec![level("20m", max), level("20m", min)]),
                at("[2].band"),
            ),
        ]);
    }
    let power = |band: &str, pct: i64| BandPower {
        band: band.into(),
        power_pct: pct,
    };
    let powers = SettingChange::KeptTxPowers;
    let at = |path: &str| Some(format!("keptTxPowers{path}"));
    rows.extend([
        (powers(vec![power("20m", 1)]), None),
        (powers(vec![power("20m", 100)]), None),
        (powers(vec![power("20m", 0)]), at("[1].powerPct")),
        (
            powers(vec![power("40m", 50), power("20m", 101)]),
            at("[2].powerPct"),
        ),
        (powers(vec![power("20M", 50)]), at("[1].band")),
        (
            powers(vec![power("20m", 50), power("20m", 60)]),
            at("[2].band"),
        ),
    ]);
    let mut bench = Bench::new();
    for (change, field) in rows {
        let before = bench.values();
        let answer = bench.ask(C::RadioControllerSettings, save(None, vec![change.clone()]));
        assert_row(&answer, field.as_deref(), &format!("{change:?}"));
        if field.is_some() {
            assert_eq!(bench.values(), before, "{change:?} changed nothing");
        }
    }
}

// Proves: TC-022-011-N
#[test]
fn parts_own_request_with_a_revision_is_refused_by_its_form() {
    let mut bench = Bench::new();
    let answer = bench.ask(
        C::RadioControllerSettings,
        save(Some(0), vec![SettingChange::SliceCount(1)]),
    );
    assert_eq!(refusal(&answer), invalid("expectedRevision"));
    let answer = bench.ask(station(A), update_record(Some(0), "A", record("A")));
    assert_eq!(refusal(&answer), invalid("expectedRevision"));
}

// Proves: TC-022-011-N
#[test]
fn request_its_connection_does_not_carry_is_refused_with_its_field() {
    let mut bench = Bench::new();
    let callsign = || save(None, vec![SettingChange::Callsign("HB9BLA".into())]);
    let entry = || create_wanted(None, "K1ABC");
    let fetch = || SettingsRequest::UpdateMostWanted(UpdateMostWanted);
    let rows: Vec<(SettingsConnection, SettingsRequest, Option<&str>)> = vec![
        (C::RadioControllerSettings, callsign(), Some("callsign")),
        (
            C::RadioControllerSettings,
            save(None, vec![]),
            Some("changes"),
        ),
        (C::StationSettings(A), callsign(), Some("callsign")),
        (
            C::StationSettings(A),
            save(None, vec![SettingChange::CatPlace(None)]),
            Some("catPlace"),
        ),
        (C::RankingSettings(A), entry(), Some("collection")),
        (C::QsoSettings(A), callsign(), Some("callsign")),
        (C::AutoSettings(A), entry(), Some("collection")),
        (C::ReceiveSettings(A), fetch(), None),
        (C::BandPictureSettings(A), callsign(), Some("callsign")),
        (C::ShackLogSettings, fetch(), None),
        (C::ShackSettingsUI, wanted_worked("K1ABC"), None),
        (
            C::RadioControllerSettings,
            SettingsRequest::ListAudioEndpoints(ListAudioEndpoints),
            None,
        ),
    ];
    for (connection, request, field) in rows {
        let before = bench.values();
        let answer = bench.ask(connection, request.clone());
        assert_eq!(
            refusal(&answer),
            (SettingsRefusal::InvalidSettings, field.map(String::from)),
            "{connection:?} {request:?}"
        );
        assert_eq!(bench.values(), before);
    }
    assert!(
        bench.most_wanted_queries().is_empty(),
        "a refused fetch sends nothing"
    );
}

// Proves: TC-022-011-N
#[test]
fn asked_change_from_another_revision_is_refused_and_the_settings_stand() {
    let mut bench = Bench::new();
    let stale = bench.values().revision;
    assert_taken(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
    let answer = bench.ask(
        op(),
        save(Some(stale), vec![SettingChange::Callsign("DL1ABC".into())]),
    );
    assert_eq!(refusal(&answer), (SettingsRefusal::RevisionConflict, None));
    assert_eq!(bench.values().callsign, "HB9BLA");
    let answer = bench.ask(
        op(),
        save(
            Some(stale + 2),
            vec![SettingChange::Callsign("DL1ABC".into())],
        ),
    );
    assert_eq!(
        refusal(&answer),
        (SettingsRefusal::RevisionConflict, None),
        "a later revision too"
    );
}

// Proves: TC-022-011-P
#[test]
fn answer_goes_only_to_the_connection_of_its_request() {
    let mut bench = Bench::new();
    let request = update_record(None, "B", record("B"));
    let before = bench.answer_count();
    bench.send(station(StationLetter::B), request.clone());
    bench.finish_keepings();
    let log = bench.port.borrow();
    let sent: Vec<&SettingsConnection> = log.answers[before..].iter().map(|(c, _)| c).collect();
    assert_eq!(sent, vec![&station(StationLetter::B)]);
}
