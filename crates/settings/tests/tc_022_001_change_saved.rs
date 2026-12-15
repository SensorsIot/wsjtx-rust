//! TC-022-001 'A change of the settings', verifying CL-005-02.
//!
//! Base run: the operator's SaveShack over shackSettingsUI of a value of the shack, made from
//! the revision as it stands; no earlier change; Hamlib registers serial rigs and rigs of
//! another port type, all of different models.

mod common;

use common::*;
use wstx_settings::*;

// Proves: TC-022-001-P
#[test]
fn change_is_taken_answered_with_the_settings_and_kept_to_the_next_run() {
    let mut bench = Bench::new();
    let before = bench.values();
    let request = save(
        Some(before.revision),
        vec![SettingChange::Callsign("HB9BLA".into())],
    );
    bench.send(op(), request.clone());
    assert!(
        bench.settings.saving(),
        "saving while the change is not yet kept"
    );
    assert_eq!(bench.answer_count(), 0, "answered only once kept");
    assert_eq!(bench.pending_keepings(), 1, "kept in one step");
    bench.finish_keepings();
    assert!(!bench.settings.saving());
    assert_taken(&bench.answer_since(0, op(), &request));

    let after = bench.values();
    assert_eq!(after.callsign, "HB9BLA");
    let mut expected = before.clone();
    expected.callsign = "HB9BLA".into();
    expected.revision = before.revision + 1;
    assert_eq!(after, expected, "only the value named changes");
    assert_eq!(
        bench.restart().values().callsign,
        "HB9BLA",
        "kept to the next run"
    );
}

// Factor: shippedRigs=serialAndOther
// Proves: TC-022-001-P
#[test]
fn radio_list_is_the_flex_models_and_the_serial_rigs_sorted_by_model() {
    let setup = Setup {
        shack: ShackState {
            hamlib_rigs: vec![
                rig("Yaesu", "FT-991A", true),
                rig(" Icom ", " IC-7300 ", true),
                rig("Hamlib", "NET rigctl", false),
                rig("FLRig", "FLRig", false),
                rig("Hamlib", "Dummy", false),
                rig("Elecraft", "K3", true),
            ],
            ..ShackState::default()
        },
        ..Setup::default()
    };
    let bench = Bench::with(setup);
    let mut expected: Vec<RadioChoice> = flex_models()
        .into_iter()
        .map(|(model, slices)| RadioChoice {
            model,
            kind: RadioKind::FlexRadio,
            slices_offered: slices,
        })
        .collect();
    expected.extend(["Yaesu FT-991A", "Icom IC-7300", "Elecraft K3"].map(cat));
    expected.sort_by(|a, b| a.model.cmp(&b.model));
    assert_eq!(bench.values().radio_list, expected);
    assert!(
        bench
            .values()
            .radio_list
            .iter()
            .any(|r| r.model == "FLEX-6700" && r.slices_offered == 8),
        "FLEX-6700 with its 8 slices"
    );
}

// Factor: shippedRigs=sameModelTwice
// Proves: TC-022-001-E
#[test]
fn two_serial_rigs_of_one_model_list_it_once() {
    let setup = Setup {
        shack: ShackState {
            hamlib_rigs: vec![rig("Icom", "IC-7300", true), rig("Icom", "IC-7300", true)],
            ..ShackState::default()
        },
        ..Setup::default()
    };
    let list = Bench::with(setup).values().radio_list;
    assert_eq!(list.iter().filter(|r| r.model == "Icom IC-7300").count(), 1);
}

// Factor: shippedRigs=serialAndOtherSameModel
// Proves: TC-022-001-E
#[test]
fn serial_and_network_rig_of_one_model_list_it_once_as_cat() {
    let setup = Setup {
        shack: ShackState {
            hamlib_rigs: vec![rig("Icom", "IC-7300", true), rig("Icom", "IC-7300", false)],
            ..ShackState::default()
        },
        ..Setup::default()
    };
    let list = Bench::with(setup).values().radio_list;
    let found: Vec<&RadioChoice> = list.iter().filter(|r| r.model == "Icom IC-7300").collect();
    assert_eq!(found, vec![&cat("Icom IC-7300")]);
}

// Proves: TC-022-001-E
#[test]
fn radio_list_follows_a_change_of_the_hamlib_rigs() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::HamlibRigs, |s| {
        s.hamlib_rigs.push(rig("Kenwood", "TS-590S", true))
    });
    assert!(bench.values().radio_list.contains(&cat("Kenwood TS-590S")));
}

// Factor: changedValue=directory
// Proves: TC-022-001-P
#[test]
fn directory_change_is_kept_in_the_small_file_with_the_settings_written_there() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
    let answer = bench.save(vec![SettingChange::SettingsDirectory(Some(
        "D:/shack".into(),
    ))]);
    assert_taken(&answer);
    let step = bench.steps().last().cloned().unwrap();
    let KeepStep::SettingsDirectory { directory, parts } = step else {
        panic!("kept in the small file: {step:?}")
    };
    assert_eq!(directory.as_deref(), Some("D:/shack"));
    assert!(
        parts
            .iter()
            .any(|p| kind_of(p) == KeptPartKind::ShackSettings),
        "the settings as they are written there: {parts:?}"
    );
    assert_eq!(
        bench.values().settings_directory.as_deref(),
        Some("D:/shack")
    );

    // Until the next start the settings stay where they are kept.
    assert_taken(&bench.save(vec![SettingChange::GridLocator("JN47".into())]));
    let step = bench.steps().last().cloned().unwrap();
    assert!(
        matches!(
            &step,
            KeepStep::Parts {
                directory: None,
                ..
            }
        ),
        "kept where they were: {step:?}"
    );
    // At the next start they come from the new directory.
    let next = bench.restart();
    assert_eq!(next.values().callsign, "HB9BLA");
    assert_eq!(
        next.values().settings_directory.as_deref(),
        Some("D:/shack")
    );
}

// Proves: TC-022-001-E
#[test]
fn directory_that_holds_settings_is_named_and_its_settings_taken_at_the_next_start() {
    let mut bench = Bench::new();
    let mut theirs = kept_from(&bench.values());
    theirs.callsign = "DL1ABC".into();
    bench
        .storage
        .borrow_mut()
        .put(Some("D:/theirs"), KeptPart::ShackSettings(Box::new(theirs)));
    assert_taken(&bench.save(vec![SettingChange::SettingsDirectory(Some(
        "D:/theirs".into(),
    ))]));
    let step = bench.steps().last().cloned().unwrap();
    assert_eq!(
        step,
        KeepStep::SettingsDirectory {
            directory: Some("D:/theirs".into()),
            parts: vec![]
        },
        "nothing written where settings stand"
    );
    assert_eq!(bench.restart().values().callsign, "DL1ABC");
}

// Factor: changedValue=directory, while the stations run
// Proves: TC-022-001-E
#[test]
fn directory_change_is_taken_while_the_stations_run() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::StationsRunning, |s| {
        s.stations_running = true
    });
    assert_taken(&bench.save(vec![SettingChange::SettingsDirectory(Some(
        "D:/shack".into(),
    ))]));
}

// Factor: earlierChange=otherValue
// Proves: TC-022-001-E
#[test]
fn theme_saved_after_a_gain_change_at_the_waterfall_keeps_the_gain() {
    let mut bench = Bench::new();
    let gain = save(
        None,
        vec![SettingChange::DisplaySetting(DisplaySettingChange::GainDb(
            70,
        ))],
    );
    assert_taken(&bench.ask(SettingsConnection::SettingsUI(StationLetter::A), gain));
    assert_taken(&bench.save(vec![SettingChange::DisplaySetting(
        DisplaySettingChange::Theme(Theme::Night),
    )]));
    let d = bench.values().display_settings;
    assert_eq!((d.theme, d.gain_db), (Theme::Night, 70));
}

// Factor: earlierChange=sameValue
// Proves: TC-022-001-E
#[test]
fn of_two_changes_of_one_value_the_one_taken_last_stands() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
    assert_taken(&bench.save(vec![SettingChange::Callsign("DL1ABC".into())]));
    assert_eq!(bench.values().callsign, "DL1ABC");
    assert_eq!(bench.restart().values().callsign, "DL1ABC");
}

// Proves: TC-022-001-N
#[test]
fn change_that_cannot_be_kept_fails_and_changes_nothing() {
    let mut bench = Bench::new();
    let before = bench.values();
    bench.fail_keepings();
    let answer = bench.save(vec![SettingChange::Callsign("HB9BLA".into())]);
    let f = failed(&answer);
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values(), before);
    assert!(!bench.settings.saving());
    bench.keep_keepings();
    assert_eq!(bench.restart().values().callsign, before.callsign);
}

// Proves: TC-022-001-N
#[test]
fn stale_revision_is_refused_with_revision_conflict() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    assert_taken(&bench.save(vec![SettingChange::HoldTx(true)]));
    let before = bench.values();
    let answer = bench.ask(
        op(),
        save(Some(rev), vec![SettingChange::Callsign("HB9BLA".into())]),
    );
    assert_eq!(refusal(&answer), (SettingsRefusal::RevisionConflict, None));
    assert_eq!(bench.values(), before);
}

// Proves: TC-022-001-N
#[test]
fn value_of_the_stations_whole_run_is_refused_while_they_run() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::StationsRunning, |s| {
        s.stations_running = true
    });
    let rows = [
        SettingChange::Radio(None),
        SettingChange::FlexRadioAddress(Some("192.168.1.20".into())),
        SettingChange::FlexDiscoveryAddress(Some("192.168.1.2".into())),
        SettingChange::FlexRegisterPort(Some(4991)),
        SettingChange::GuiClient(Some("Shack PC".into())),
    ];
    for change in rows {
        let before = bench.values();
        let r = refused(&bench.save(vec![change.clone()]));
        assert_eq!(
            (r.reason, r.what_runs, r.field),
            (SettingsRefusal::InUse, Some(WhatRuns::Stations), None),
            "{change:?}"
        );
        assert_eq!(bench.values(), before);
    }
    assert_taken(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
}

// Proves: TC-022-001-N
#[test]
fn request_without_changes_is_refused_by_its_form() {
    let mut bench = Bench::new();
    assert_eq!(refusal(&bench.save(vec![])), invalid("changes"));
}

// Proves: TC-022-001-N
#[test]
fn value_no_setting_change_names_is_refused_by_its_name() {
    let mut bench = Bench::new();
    for name in [
        "shackId",
        "webBind",
        "webOrigin",
        "displaySettings",
        "mostWantedAttribution",
        "noSuchValue",
    ] {
        let answer = bench.save(vec![SettingChange::OtherName(name.into())]);
        assert_eq!(refusal(&answer), invalid(name));
    }
}

// The order of the refusals: each pair of neighbouring reasons that both hold, the first
// decides ('CL-005-02').

// Proves: TC-022-001-E
#[test]
fn not_carried_comes_before_the_form() {
    let mut bench = Bench::new();
    let rev = bench.values().revision;
    let answer = bench.ask(
        SettingsConnection::RadioControllerSettings,
        save(Some(rev), vec![SettingChange::Callsign("HB9BLA".into())]),
    );
    assert_eq!(refusal(&answer), invalid("callsign"));
}

// Proves: TC-022-001-E
#[test]
fn form_comes_before_in_use() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::StationsRunning, |s| {
        s.stations_running = true
    });
    let answer = bench.ask(op(), save(None, vec![SettingChange::Radio(None)]));
    assert_eq!(refusal(&answer), invalid("expectedRevision"));
}

// Proves: TC-022-001-E
#[test]
fn in_use_comes_before_an_invalid_value() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::StationsRunning, |s| {
        s.stations_running = true
    });
    let answer = bench.save(vec![
        SettingChange::Callsign("x".into()),
        SettingChange::Radio(Some(cat("No Such Rig"))),
    ]);
    let r = refused(&answer);
    assert_eq!(
        (r.reason, r.what_runs),
        (SettingsRefusal::InUse, Some(WhatRuns::Stations))
    );
}

// Proves: TC-022-001-E
#[test]
fn invalid_value_comes_before_revision_conflict() {
    let mut bench = Bench::new();
    let stale = bench.values().revision;
    assert_taken(&bench.save(vec![SettingChange::HoldTx(true)]));
    let answer = bench.ask(
        op(),
        save(Some(stale), vec![SettingChange::Callsign("x".into())]),
    );
    assert_eq!(refusal(&answer), invalid("callsign"));
}

// Proves: TC-022-001-E
#[test]
fn other_name_comes_before_a_name_twice_and_an_invalid_value() {
    let mut bench = Bench::new();
    let answer = bench.save(vec![
        SettingChange::Callsign("x".into()),
        SettingChange::Callsign("y".into()),
        SettingChange::OtherName("shackId".into()),
    ]);
    assert_eq!(refusal(&answer), invalid("shackId"));
}

// Proves: TC-022-001-E
#[test]
fn name_twice_comes_before_an_invalid_value() {
    let mut bench = Bench::new();
    let answer = bench.save(vec![
        SettingChange::GridLocator("bad".into()),
        SettingChange::Callsign("HB9BLA".into()),
        SettingChange::Callsign("DL1ABC".into()),
    ]);
    assert_eq!(refusal(&answer), invalid("callsign"));
}

// Proves: TC-022-001-E
#[test]
fn first_invalid_value_in_the_order_of_shack_settings_decides() {
    let mut bench = Bench::new();
    let answer = bench.save(vec![
        SettingChange::GridLocator("bad".into()),
        SettingChange::Callsign("x".into()),
    ]);
    assert_eq!(refusal(&answer), invalid("callsign"));
    // A view change, so without a revision ('CL-005-07').
    let answer = bench.save_view(vec![
        SettingChange::DisplaySetting(DisplaySettingChange::GainDb(5)),
        SettingChange::DisplaySetting(DisplaySettingChange::ZeroDb(99)),
    ]);
    assert_eq!(refusal(&answer), invalid("displaySettings.zeroDb"));
}

fn auto_and_qso(bench: &mut Bench, auto: Vec<bool>, qso: Vec<bool>) {
    bench.shack(ShackAttribute::AutoOnAtStations, |s| {
        s.auto_on_at_stations = auto
    });
    bench.shack(ShackAttribute::QsoActiveAtStations, |s| {
        s.qso_active_at_stations = qso
    });
}

// Proves: TC-022-001-N
#[test]
fn callsign_is_refused_while_auto_is_on_or_a_qso_is_active_at_any_station() {
    let rows = [
        (vec![false, true], vec![false, false], WhatRuns::Auto),
        (vec![false, false], vec![false, true], WhatRuns::Qso),
    ];
    for (auto, qso, runs) in rows {
        let mut bench = Bench::new();
        auto_and_qso(&mut bench, auto, qso);
        let before = bench.values();
        let r = refused(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
        assert_eq!(
            (r.reason, r.what_runs, r.field),
            (SettingsRefusal::InUse, Some(runs), None),
            "{runs:?}"
        );
        assert_eq!(bench.values(), before, "{runs:?} changed nothing");
    }
}

// Proves: TC-022-001-E
#[test]
fn callsign_is_taken_once_auto_is_off_and_no_qso_is_active() {
    let mut bench = Bench::new();
    auto_and_qso(&mut bench, vec![true, false], vec![false, true]);
    auto_and_qso(&mut bench, vec![false, false], vec![false, false]);
    assert_taken(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
}

// Proves: TC-022-001-E
#[test]
fn of_what_runs_for_the_value_auto_is_named_before_a_qso() {
    let mut bench = Bench::new();
    auto_and_qso(&mut bench, vec![true, false], vec![false, true]);
    let r = refused(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
    assert_eq!(
        (r.reason, r.what_runs),
        (SettingsRefusal::InUse, Some(WhatRuns::Auto))
    );
}

// Proves: TC-022-001-E
#[test]
fn of_values_refused_while_something_runs_the_first_of_shack_settings_names_it() {
    // The radio refused by the running stations, the callsign by a QSO: the callsign stands
    // before the radio in ShackSettings, whatever the order of the changes.
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::StationsRunning, |s| {
        s.stations_running = true
    });
    auto_and_qso(&mut bench, vec![false], vec![true]);
    let r = refused(&bench.save(vec![
        SettingChange::Radio(None),
        SettingChange::Callsign("HB9BLA".into()),
    ]));
    assert_eq!(
        (r.reason, r.what_runs),
        (SettingsRefusal::InUse, Some(WhatRuns::Qso))
    );
}

// Proves: TC-022-001-E
#[test]
fn values_other_than_the_callsign_are_taken_while_auto_is_on_and_a_qso_active() {
    let mut bench = Bench::new();
    auto_and_qso(&mut bench, vec![true], vec![true]);
    assert_taken(&bench.save(vec![
        SettingChange::GridLocator("JN47".into()),
        SettingChange::Radio(None),
    ]));
    assert_taken(&bench.save(vec![SettingChange::SettingsDirectory(Some(
        "D:/shack".into(),
    ))]));
}

// Proves: TC-022-001-E
#[test]
fn value_the_change_does_not_name_is_not_checked() {
    // sliceCount kept above the slices the radio now offers.
    let storage = storage_with_shack(|k| k.slice_count = 4);
    let mut bench = Bench::start(Setup::default(), storage);
    assert_eq!(bench.values().slice_count, 4);
    assert_taken(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
}

// Proves: TC-022-001-E
#[test]
fn radio_controllers_radio_needs_only_the_form_of_a_radio_choice() {
    let mut bench = Bench::new();
    let found = cat("Found Rig 1");
    let answer = bench.ask(
        SettingsConnection::RadioControllerSettings,
        save(None, vec![SettingChange::Radio(Some(found.clone()))]),
    );
    assert_taken(&answer);
    assert_eq!(bench.values().radio, Some(found));
    // The operator's must be one of radioList.
    let answer = bench.save(vec![SettingChange::Radio(Some(cat("Found Rig 2")))]);
    assert_eq!(refusal(&answer), invalid("radio"));
    assert_taken(&bench.save(vec![SettingChange::Radio(Some(cat("Icom IC-7300")))]));
    assert_taken(&bench.save(vec![SettingChange::Radio(None)]));
}

/// A row: the change, and None where it is taken, else the field of its refusal.
type Row = (SettingChange, Option<&'static str>);

/// A view value ('CL-005-07'): its change carries no revision.
fn is_view(change: &SettingChange) -> bool {
    matches!(
        change,
        SettingChange::StationUIShown(_)
            | SettingChange::StationUIPlaces(_)
            | SettingChange::DisplaySetting(
                DisplaySettingChange::ZeroDb(_)
                    | DisplaySettingChange::GainDb(_)
                    | DisplaySettingChange::Speed(_)
                    | DisplaySettingChange::SignalHeightPx(_)
            )
    )
}

fn check_rows(bench: &mut Bench, rows: Vec<Row>) {
    for (change, field) in rows {
        let before = bench.values();
        let answer = if is_view(&change) {
            bench.save_view(vec![change.clone()])
        } else {
            bench.save(vec![change.clone()])
        };
        match field {
            None => assert!(
                matches!(answer, SettingsAnswer::Taken(_)),
                "{change:?}: {answer:?}"
            ),
            Some(field) => {
                assert_eq!(refusal(&answer), invalid(field), "{change:?}");
                assert_eq!(bench.values(), before, "{change:?} changed nothing");
            }
        }
    }
}

fn s(text: &str) -> String {
    text.to_string()
}

// Proves: TC-022-001-E
#[test]
fn callsign_grid_operator_and_comment_take_their_rule_at_each_edge() {
    let mut bench = Bench::new();
    let max = log_limits::FIELD_CHARACTERS_MAX;
    let rows: Vec<Row> = vec![
        (SettingChange::Callsign(s("")), None),
        (SettingChange::Callsign(s("K1A")), None),
        (SettingChange::Callsign(s("K1")), Some("callsign")),
        (SettingChange::Callsign(s("HB9BLA/P1234")), None),
        (
            SettingChange::Callsign(s("HB9BLA/P12345")),
            Some("callsign"),
        ),
        (SettingChange::Callsign(s("hb9bla")), Some("callsign")),
        (SettingChange::Callsign(s("HBXBLA")), Some("callsign")),
        (SettingChange::Callsign(s("123")), Some("callsign")),
        (SettingChange::GridLocator(s("")), None),
        (SettingChange::GridLocator(s("JN47")), None),
        (SettingChange::GridLocator(s("JN47PK")), None),
        (SettingChange::GridLocator(s("JN47PK12")), None),
        (SettingChange::GridLocator(s("RR99XX99")), None),
        (SettingChange::GridLocator(s("SN47")), Some("gridLocator")),
        (SettingChange::GridLocator(s("JN47YA")), Some("gridLocator")),
        (SettingChange::GridLocator(s("jn47")), Some("gridLocator")),
        (SettingChange::GridLocator(s("JN4")), Some("gridLocator")),
        (SettingChange::GridLocator(s("JN47P")), Some("gridLocator")),
        (SettingChange::OperatorCallsign(None), None),
        (SettingChange::OperatorCallsign(Some(s("K1A"))), None),
        (
            SettingChange::OperatorCallsign(Some(s("HB9BLA/P12345"))),
            None,
        ),
        (
            SettingChange::OperatorCallsign(Some(s("HB9BLA/P123456"))),
            Some("operatorCallsign"),
        ),
        (SettingChange::OperatorCallsign(Some(s("123"))), None),
        (
            SettingChange::OperatorCallsign(Some(s("ABC"))),
            Some("operatorCallsign"),
        ),
        (
            SettingChange::OperatorCallsign(Some(s(""))),
            Some("operatorCallsign"),
        ),
        (SettingChange::QsoComment(None), None),
        (SettingChange::QsoComment(Some("x".repeat(max))), None),
        (
            SettingChange::QsoComment(Some("x".repeat(max + 1))),
            Some("qsoComment"),
        ),
        (SettingChange::QsoComment(Some(s(""))), Some("qsoComment")),
        (
            SettingChange::QsoComment(Some(s("a <b>"))),
            Some("qsoComment"),
        ),
        (
            SettingChange::QsoComment(Some(s("two\nlines"))),
            Some("qsoComment"),
        ),
    ];
    check_rows(&mut bench, rows);
}

// Proves: TC-022-001-E
#[test]
fn radio_and_station_values_take_their_rule_at_each_edge() {
    let setup = Setup {
        shack: ShackState {
            slices_offered: 4,
            ..ShackState::default()
        },
        ..Setup::default()
    };
    let mut bench = Bench::with(setup);
    let rows: Vec<Row> = vec![
        (SettingChange::SliceCount(4), None),
        (SettingChange::SliceCount(1), None),
        (SettingChange::SliceCount(5), Some("sliceCount")),
        (SettingChange::SliceCount(0), Some("sliceCount")),
        (SettingChange::StationUIShown(None), None),
        (SettingChange::StationUIShown(Some(s("F"))), None),
        (
            SettingChange::StationUIShown(Some(s("G"))),
            Some("stationUIShown"),
        ),
        (
            SettingChange::StationUIShown(Some(s("a"))),
            Some("stationUIShown"),
        ),
        (
            SettingChange::StationUIPlaces(["A", "B", "C", "D", "E", "F"].map(place).to_vec()),
            None,
        ),
        (
            SettingChange::StationUIPlaces(vec![place("G")]),
            Some("stationUIPlaces[1].stationLetter"),
        ),
        (
            SettingChange::StationUIPlaces(vec![place("A"), place("B"), place("A")]),
            Some("stationUIPlaces[3].stationLetter"),
        ),
        (
            SettingChange::StationUIPlaces(vec![place("A"), place("a")]),
            Some("stationUIPlaces[2].stationLetter"),
        ),
        (
            SettingChange::StationUIPlaces(vec![
                StationUIPlace {
                    station_letter: s("A"),
                    detached: false,
                    window_place: Some(s("any text")),
                },
                StationUIPlace {
                    station_letter: s("B"),
                    detached: true,
                    window_place: None,
                },
            ]),
            None,
        ),
    ];
    check_rows(&mut bench, rows);
}

// Proves: TC-022-001-E
#[test]
fn radio_controllers_radio_choice_takes_its_rule_at_each_edge() {
    let mut bench = Bench::new();
    let flex = |model: &str, slices: i64| RadioChoice {
        model: model.into(),
        kind: RadioKind::FlexRadio,
        slices_offered: slices,
    };
    let mut two_slices = cat("Found Rig");
    two_slices.slices_offered = 2;
    let rows = [
        (flex("FLEX-9999", 9), None),
        (flex("FLEX-6700", 1), None),
        (cat(""), Some("radio.model")),
        (flex("", 2), Some("radio.model")),
        (two_slices, Some("radio.slicesOffered")),
        (flex("FLEX-6700", 0), Some("radio.slicesOffered")),
    ];
    for (choice, field) in rows {
        let answer = bench.ask(
            SettingsConnection::RadioControllerSettings,
            save(None, vec![SettingChange::Radio(Some(choice.clone()))]),
        );
        match field {
            None => assert_taken(&answer),
            Some(field) => assert_eq!(refusal(&answer), invalid(field), "{choice:?}"),
        }
    }
}

// Proves: TC-022-001-E
#[test]
fn settings_directory_and_cq_words_take_their_rule_at_each_edge() {
    let mut bench = Bench::new();
    let max = strategy_limits::CQ_DIRECTIVES_MAX;
    let words = |n: usize| (0..n).map(|i| format!("W{i}")).collect::<Vec<_>>();
    let rows: Vec<Row> = vec![
        (SettingChange::SettingsDirectory(None), None),
        (SettingChange::SettingsDirectory(Some(s("D:/shack"))), None),
        (
            SettingChange::SettingsDirectory(Some(s(""))),
            Some("settingsDirectory"),
        ),
        (
            SettingChange::SettingsDirectory(Some(s("shack"))),
            Some("settingsDirectory"),
        ),
        (
            SettingChange::SettingsDirectory(Some(s("./shack"))),
            Some("settingsDirectory"),
        ),
        (SettingChange::CqWords(vec![]), None),
        (SettingChange::CqWords(vec![s("DX"), s("ABCDEFG8")]), None),
        (SettingChange::CqWords(words(max)), None),
        (SettingChange::CqWords(words(max + 1)), Some("cqWords")),
        (SettingChange::CqWords(vec![s("dx")]), Some("cqWords[1]")),
        (
            SettingChange::CqWords(vec![s("DX"), s("ABCDEFGH9")]),
            Some("cqWords[2]"),
        ),
        (SettingChange::CqWords(vec![s("")]), Some("cqWords[1]")),
        (SettingChange::CqWords(vec![s("D-X")]), Some("cqWords[1]")),
        (
            SettingChange::CqWords(vec![s("DX"), s("NA"), s("DX")]),
            Some("cqWords[3]"),
        ),
    ];
    check_rows(&mut bench, rows);
}

// Proves: TC-022-001-N
#[test]
fn directory_that_cannot_be_created_or_written_fails_and_changes_nothing() {
    let mut bench = Bench::new();
    let before = bench.values();
    bench.fail_keepings();
    let answer = bench.save(vec![SettingChange::SettingsDirectory(Some(
        "D:/shack".into(),
    ))]);
    assert_eq!(failed(&answer).reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values(), before);
    bench.keep_keepings();
    assert_eq!(bench.restart().values().settings_directory, None);
}

// Proves: TC-022-001-E
#[test]
fn slice_count_names_at_most_six_of_a_radio_of_more() {
    let setup = Setup {
        shack: ShackState {
            slices_offered: 6,
            ..ShackState::default()
        },
        ..Setup::default()
    };
    let mut bench = Bench::with(setup);
    check_rows(
        &mut bench,
        vec![
            (SettingChange::SliceCount(6), None),
            (SettingChange::SliceCount(7), Some("sliceCount")),
        ],
    );
}

// Proves: TC-022-001-E
#[test]
fn display_values_take_their_ranges_at_each_edge() {
    let mut bench = Bench::new();
    let d = |c| SettingChange::DisplaySetting(c);
    let step = display_levels::SPEED_STEP;
    let rows: Vec<Row> = vec![
        (d(DisplaySettingChange::ZeroDb(-30)), None),
        (d(DisplaySettingChange::ZeroDb(30)), None),
        (
            d(DisplaySettingChange::ZeroDb(-31)),
            Some("displaySettings.zeroDb"),
        ),
        (
            d(DisplaySettingChange::ZeroDb(31)),
            Some("displaySettings.zeroDb"),
        ),
        (d(DisplaySettingChange::GainDb(10)), None),
        (d(DisplaySettingChange::GainDb(80)), None),
        (
            d(DisplaySettingChange::GainDb(9)),
            Some("displaySettings.gainDb"),
        ),
        (
            d(DisplaySettingChange::GainDb(81)),
            Some("displaySettings.gainDb"),
        ),
        (d(DisplaySettingChange::Speed(0.5)), None),
        (d(DisplaySettingChange::Speed(8.0)), None),
        (d(DisplaySettingChange::Speed(0.5 + step)), None),
        (
            d(DisplaySettingChange::Speed(0.5 - step / 2.0)),
            Some("displaySettings.speed"),
        ),
        (
            d(DisplaySettingChange::Speed(8.0 + step)),
            Some("displaySettings.speed"),
        ),
        (
            d(DisplaySettingChange::Speed(1.0 + step / 2.0)),
            Some("displaySettings.speed"),
        ),
        (d(DisplaySettingChange::SignalHeightPx(None)), None),
        (d(DisplaySettingChange::SignalHeightPx(Some(1))), None),
        (
            d(DisplaySettingChange::SignalHeightPx(Some(0))),
            Some("displaySettings.signalHeightPx"),
        ),
    ];
    check_rows(&mut bench, rows);
}

// Proves: TC-022-001-E
#[test]
fn numeric_and_address_values_take_their_rule_at_each_edge() {
    let mut bench = Bench::new();
    let max_targets = protocol_values::UDP_TARGETS_MAX;
    let targets = |n: usize| {
        (0..n)
            .map(|i| udp("127.0.0.1", 2237 + i as i64))
            .collect::<Vec<_>>()
    };
    let rows: Vec<Row> = vec![
        (SettingChange::RepetitionLimit(1), None),
        (SettingChange::RepetitionLimit(99), None),
        (SettingChange::RepetitionLimit(0), Some("repetitionLimit")),
        (SettingChange::RepetitionLimit(100), Some("repetitionLimit")),
        (SettingChange::SuperFoxTolerance(1), None),
        (SettingChange::SuperFoxTolerance(100), None),
        (
            SettingChange::SuperFoxTolerance(0),
            Some("superFoxTolerance"),
        ),
        (
            SettingChange::SuperFoxTolerance(101),
            Some("superFoxTolerance"),
        ),
        (
            SettingChange::KeptCommonTxLevel(tx_level::LEVEL_MIN_DB),
            None,
        ),
        (
            SettingChange::KeptCommonTxLevel(tx_level::LEVEL_MAX_DB),
            None,
        ),
        (
            SettingChange::KeptCommonTxLevel(tx_level::LEVEL_MIN_DB - 1),
            Some("keptCommonTxLevel"),
        ),
        (
            SettingChange::KeptCommonTxLevel(tx_level::LEVEL_MAX_DB + 1),
            Some("keptCommonTxLevel"),
        ),
        (SettingChange::PskSpotsBroker(None), None),
        (
            SettingChange::PskSpotsBroker(Some(s("broker.local:1883"))),
            None,
        ),
        (SettingChange::PskSpotsBroker(Some(s("10.0.0.5"))), None),
        (SettingChange::PskSpotsBroker(Some(s("[::1]:65535"))), None),
        (
            SettingChange::PskSpotsBroker(Some(s("broker.local:0"))),
            Some("pskSpotsBroker"),
        ),
        (
            SettingChange::PskSpotsBroker(Some(s("broker.local:65536"))),
            Some("pskSpotsBroker"),
        ),
        (
            SettingChange::PskSpotsBroker(Some(s("bad host"))),
            Some("pskSpotsBroker"),
        ),
        (
            SettingChange::PskSpotsBroker(Some(s(""))),
            Some("pskSpotsBroker"),
        ),
        (SettingChange::UdpTargets(targets(max_targets)), None),
        (SettingChange::UdpTargets(vec![udp("127.0.0.1", 0)]), None),
        (
            SettingChange::UdpTargets(vec![udp("127.0.0.1", 65534)]),
            None,
        ),
        (
            SettingChange::UdpTargets(targets(max_targets + 1)),
            Some("udpTargets"),
        ),
        (
            SettingChange::UdpTargets(vec![udp("127.0.0.1", 2237), udp("127.0.0.1", 65535)]),
            Some("udpTargets[2].port"),
        ),
        (
            SettingChange::UdpTargets(vec![udp("127.0.0.1", 2237), udp("bad host", 2238)]),
            Some("udpTargets[2].address"),
        ),
        (
            SettingChange::UdpTargets(vec![UDPTarget {
                messages: vec![UDPMessage::Heartbeat, UDPMessage::Status],
                ..udp("127.0.0.1", 2237)
            }]),
            None,
        ),
        (
            SettingChange::UdpTargets(vec![UDPTarget {
                messages: vec![
                    UDPMessage::Heartbeat,
                    UDPMessage::Status,
                    UDPMessage::Heartbeat,
                ],
                ..udp("127.0.0.1", 2237)
            }]),
            Some("udpTargets[1].messages[3]"),
        ),
        (SettingChange::FlexRegisterPort(Some(1)), None),
        (SettingChange::FlexRegisterPort(Some(65535)), None),
        (
            SettingChange::FlexRegisterPort(Some(0)),
            Some("flexRegisterPort"),
        ),
        (
            SettingChange::FlexRegisterPort(Some(65536)),
            Some("flexRegisterPort"),
        ),
        (
            SettingChange::FlexRadioAddress(Some(s("192.168.1.20"))),
            None,
        ),
        (
            SettingChange::FlexRadioAddress(Some(s("192.168.1.256"))),
            Some("flexRadioAddress"),
        ),
        (SettingChange::TqslPath(Some(s("C:/TQSL/tqsl.exe"))), None),
        (SettingChange::TqslPath(Some(s(""))), Some("tqslPath")),
        (
            SettingChange::LotwStationLocation(Some(s(""))),
            Some("lotwStationLocation"),
        ),
        (
            SettingChange::FoxVerificationUrl(s("http://fox.example")),
            None,
        ),
        (
            SettingChange::FoxVerificationUrl(s("ftp://fox.example")),
            Some("foxVerificationURL"),
        ),
    ];
    check_rows(&mut bench, rows);
}
