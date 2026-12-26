//! TC-022-001 'A change of the settings', verifying CL-005-02.
//!
//! Base run: the operator's SaveShack over shackSettingsUI of a value of the shack, made from
//! the revision as it stands; no earlier change; Hamlib registers serial rigs and rigs of
//! another port type, all of different models.

mod common;

use common::*;
use wsjt_rust_settings::*;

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

/// The part shackSettings among these parts.
fn shack_part(parts: &[KeptPart]) -> Option<&KeptShackSettings> {
    parts.iter().find_map(|p| match p {
        KeptPart::ShackSettings(k) => Some(k.as_ref()),
        _ => None,
    })
}

/// The part shackSettings the files hold in this directory.
fn kept_shack(bench: &Bench, directory: Option<&str>) -> KeptShackSettings {
    match bench
        .storage
        .borrow()
        .get(directory, KeptPartKind::ShackSettings)
    {
        KeptRead::Read(KeptPart::ShackSettings(k)) => *k,
        other => panic!("shackSettings in {directory:?}: {other:?}"),
    }
}

// Factor: changedValue=directory
// Proves: TC-022-001-P
#[test]
fn directory_change_is_kept_in_the_small_file_with_the_settings_written_there() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
    let steps = bench.steps().len();
    let answer = bench.save(vec![SettingChange::SettingsDirectory(Some(
        "D:/shack".into(),
    ))]);
    assert_taken(&answer);
    assert_eq!(bench.steps().len(), steps + 1, "kept in one step");
    let step = bench.steps().last().cloned().unwrap();
    let KeepStep::SettingsDirectory {
        directory, parts, ..
    } = step
    else {
        panic!("kept in the small file: {step:?}")
    };
    assert_eq!(directory.as_deref(), Some("D:/shack"));
    assert_eq!(
        shack_part(&parts).map(|k| k.callsign.as_str()),
        Some("HB9BLA"),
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

// Factor: changedValue=directory
// Proves: TC-022-001-E
#[test]
fn new_directory_gets_a_contest_file_only_where_the_operators_is_in_use() {
    let there = Some("D:/shack");
    let contest_file = |bench: &Bench, directory: Option<&str>| {
        bench
            .storage
            .borrow()
            .get(directory, KeptPartKind::ContestFile)
    };
    let to_there = || vec![SettingChange::SettingsDirectory(there.map(String::from))];

    let mut shipped = Bench::new();
    assert_taken(&shipped.save(to_there()));
    assert_eq!(contest_file(&shipped, there), KeptRead::Absent, "shipped");
    assert_eq!(shipped.restart().values().contests, contest_table());

    let his = vec![own_contest("alpha_test", "Alpha Test")];
    let mut operators = Bench::new();
    assert_taken(&operators.replace_contests(his.clone()));
    assert_taken(&operators.save(to_there()));
    assert_eq!(
        contest_file(&operators, there),
        KeptRead::Read(KeptPart::ContestFile(his.clone()))
    );
    assert_eq!(operators.restart().values().contests, his);

    // His file cannot be used, so the shipped one is in use.
    let first = Bench::new();
    first
        .storage
        .borrow_mut()
        .put_read(None, KeptPartKind::ContestFile, KeptRead::Unreadable);
    let mut unusable = first.restart();
    assert_taken(&unusable.save(to_there()));
    assert_eq!(contest_file(&unusable, there), KeptRead::Absent, "unusable");
    assert_eq!(
        contest_file(&unusable, None),
        KeptRead::Unreadable,
        "left as it is until its next change"
    );
}

// Factor: changedValue=directoryAndShackValue
// Proves: TC-022-001-P
#[test]
fn directory_and_another_value_are_kept_whole_in_one_step() {
    let mut bench = Bench::new();
    let before = bench.values();
    let steps = bench.steps().len();
    let request = save(
        Some(before.revision),
        vec![
            SettingChange::SettingsDirectory(Some("D:/shack".into())),
            SettingChange::Callsign("HB9BLA".into()),
        ],
    );
    bench.send(op(), request.clone());
    assert_eq!(bench.pending_keepings(), 1, "kept in one step");
    assert_eq!(bench.steps().len(), steps + 1, "and in no other");
    assert_eq!(bench.answer_count(), 0, "answered only once kept");
    let step = bench.steps().last().cloned().unwrap();
    let KeepStep::SettingsDirectory {
        directory,
        parts,
        current_directory,
        current_parts,
        ..
    } = step
    else {
        panic!("one step with the small file: {step:?}")
    };
    assert_eq!(directory.as_deref(), Some("D:/shack"));
    assert_eq!(current_directory, None, "kept now in the dataDirectory");
    assert_eq!(
        shack_part(&current_parts).map(|k| k.callsign.as_str()),
        Some("HB9BLA"),
        "the other value where the settings are kept now"
    );
    assert_eq!(
        shack_part(&parts).map(|k| k.callsign.as_str()),
        Some("HB9BLA"),
        "the settings after this change written in the new directory"
    );
    bench.finish_keepings();
    assert_taken(&bench.answer_since(0, op(), &request));

    let mut expected = before.clone();
    expected.callsign = "HB9BLA".into();
    expected.settings_directory = Some("D:/shack".into());
    expected.revision = before.revision + 1;
    assert_eq!(bench.values(), expected, "only the values named change");
    assert_eq!(kept_shack(&bench, None).callsign, "HB9BLA");
    let next = bench.restart();
    assert_eq!(next.values().callsign, "HB9BLA");
    assert_eq!(
        next.values().settings_directory.as_deref(),
        Some("D:/shack")
    );
}

// Factor: changedValue=directoryAndShackValue
// Proves: TC-022-001-N
#[test]
fn directory_and_another_value_that_cannot_be_kept_fail_and_change_nothing() {
    let mut bench = Bench::new();
    let before = bench.values();
    bench.fail_keepings();
    let answer = bench.save(vec![
        SettingChange::SettingsDirectory(Some("D:/shack".into())),
        SettingChange::Callsign("HB9BLA".into()),
    ]);
    assert_eq!(failed(&answer).reason, SettingsFailure::StorageUnavailable);
    assert_eq!(
        bench.values(),
        before,
        "no value of the change, not settingsDirectory, no revision"
    );
    assert!(!bench.settings.saving());
    bench.keep_keepings();
    assert_eq!(
        bench.storage.borrow().named_directory,
        None,
        "no small file"
    );
    let next = bench.restart();
    assert_eq!(next.values().callsign, before.callsign);
    assert_eq!(next.values().settings_directory, before.settings_directory);
}

// Factor: changedValue=directoryAndShackValue, newDirectory=holdingSettings
// Proves: TC-022-001-E
#[test]
fn directory_that_holds_settings_gets_nothing_and_the_other_value_stays_in_the_old_one() {
    let mut bench = Bench::new();
    let mut theirs = kept_from(&bench.values());
    theirs.callsign = "DL1ABC".into();
    theirs.grid_locator = "JN36".into();
    bench.storage.borrow_mut().put(
        Some("D:/theirs"),
        KeptPart::ShackSettings(Box::new(theirs.clone())),
    );
    assert_taken(&bench.save(vec![
        SettingChange::SettingsDirectory(Some("D:/theirs".into())),
        SettingChange::GridLocator("JN47".into()),
    ]));
    let step = bench.steps().last().cloned().unwrap();
    let KeepStep::SettingsDirectory {
        directory,
        parts,
        current_directory,
        current_parts,
        ..
    } = step
    else {
        panic!("one step with the small file: {step:?}")
    };
    assert_eq!(directory.as_deref(), Some("D:/theirs"));
    assert!(parts.is_empty(), "nothing written where settings stand");
    assert_eq!(current_directory, None);
    assert_eq!(
        shack_part(&current_parts).map(|k| k.grid_locator.as_str()),
        Some("JN47")
    );
    assert_eq!(
        kept_shack(&bench, Some("D:/theirs")),
        theirs,
        "left as it was"
    );
    assert_eq!(
        kept_shack(&bench, None).grid_locator,
        "JN47",
        "in the old one"
    );
    assert_eq!(
        bench.values().grid_locator,
        "JN47",
        "until the next start the settings stay where they are kept"
    );
    let next = bench.restart().values();
    assert_eq!(
        (next.callsign.as_str(), next.grid_locator.as_str()),
        ("DL1ABC", "JN36"),
        "the next start takes the new directory's settings"
    );
}

// Factor: changedValue=directory
// Proves: TC-022-001-E
#[test]
fn directory_change_is_taken_whatever_runs() {
    let mut bench = Bench::new();
    for what in WHAT_RUNS {
        runs_at(&mut bench, what, vec![true]);
    }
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

/// What runs at a station and refuses a radio setting, in the order of WhatRuns.
const WHAT_RUNS: [WhatRuns; 4] = [
    WhatRuns::Auto,
    WhatRuns::Qso,
    WhatRuns::Transmission,
    WhatRuns::Tune,
];

/// This runs at these stations.
fn runs_at(bench: &mut Bench, what: WhatRuns, stations: Vec<bool>) {
    match what {
        WhatRuns::Auto => bench.shack(ShackAttribute::AutoOnAtStations, |s| {
            s.auto_on_at_stations = stations
        }),
        WhatRuns::Qso => bench.shack(ShackAttribute::QsoActiveAtStations, |s| {
            s.qso_active_at_stations = stations
        }),
        WhatRuns::Transmission => bench.shack(ShackAttribute::OnAirAtStations, |s| {
            s.on_air_at_stations = stations
        }),
        WhatRuns::Tune => bench.shack(ShackAttribute::TuneOnAtStations, |s| {
            s.tune_on_at_stations = stations
        }),
        WhatRuns::Selection => unreachable!("a selection refuses no SaveShack"),
    }
}

/// A change of each radio setting to a value it does not have at the first start, and to the one
/// it has.
fn radio_settings() -> Vec<SettingChange> {
    vec![
        SettingChange::Radio(Some(cat("Icom IC-7300"))),
        SettingChange::Radio(None),
        SettingChange::FlexRadioAddress(Some("192.168.1.20".into())),
        SettingChange::FlexRadioAddress(None),
        SettingChange::FlexDiscoveryAddress(Some("192.168.1.2".into())),
        SettingChange::FlexDiscoveryAddress(None),
        SettingChange::FlexRegisterPort(Some(4991)),
        SettingChange::FlexRegisterPort(None),
        SettingChange::GuiClient(Some("Shack PC".into())),
        SettingChange::GuiClient(None),
    ]
}

// Proves: TC-022-001-N
#[test]
fn radio_setting_is_refused_also_with_its_value_while_anything_runs_at_any_station() {
    for what in WHAT_RUNS {
        let mut bench = Bench::new();
        let before = bench.values();
        for stations in [vec![true, false], vec![false, true]] {
            runs_at(&mut bench, what, stations);
            for change in radio_settings() {
                let r = refused(&bench.save(vec![change.clone()]));
                assert_eq!(
                    (r.reason, r.what_runs, r.field),
                    (SettingsRefusal::InUse, Some(what), None),
                    "{change:?}"
                );
                assert_eq!(bench.values(), before, "{change:?}");
            }
        }
        // Nothing runs at any station.
        runs_at(&mut bench, what, vec![false, false]);
        for change in radio_settings() {
            assert_row(
                &bench.save(vec![change.clone()]),
                None,
                &format!("{change:?}"),
            );
        }
    }
}

// Proves: TC-022-001-E
#[test]
fn of_what_runs_for_a_radio_setting_the_first_in_the_order_of_what_runs_is_named() {
    for pair in WHAT_RUNS.windows(2) {
        let mut bench = Bench::new();
        // The later one at the first station.
        runs_at(&mut bench, pair[1], vec![true, false]);
        runs_at(&mut bench, pair[0], vec![false, true]);
        let r = refused(&bench.save(vec![SettingChange::Radio(None)]));
        assert_eq!(
            (r.reason, r.what_runs),
            (SettingsRefusal::InUse, Some(pair[0])),
            "{pair:?}"
        );
    }
}

// Proves: TC-022-001-E
#[test]
fn callsign_is_taken_while_a_transmission_is_on_the_air_and_a_tune_on() {
    let mut bench = Bench::new();
    runs_at(&mut bench, WhatRuns::Transmission, vec![true]);
    runs_at(&mut bench, WhatRuns::Tune, vec![true]);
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
    bench.shack(ShackAttribute::OnAirAtStations, |s| {
        s.on_air_at_stations = vec![true]
    });
    let answer = bench.ask(op(), save(None, vec![SettingChange::Radio(None)]));
    assert_eq!(refusal(&answer), invalid("expectedRevision"));
}

// Proves: TC-022-001-E
#[test]
fn in_use_comes_before_an_invalid_value() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::OnAirAtStations, |s| {
        s.on_air_at_stations = vec![true]
    });
    let answer = bench.save(vec![
        SettingChange::Callsign("x".into()),
        SettingChange::Radio(Some(cat("No Such Rig"))),
    ]);
    let r = refused(&answer);
    assert_eq!(
        (r.reason, r.what_runs),
        (SettingsRefusal::InUse, Some(WhatRuns::Transmission))
    );
}

// Proves: TC-022-001-E
#[test]
fn in_use_names_the_first_of_what_runs_for_the_value() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::AutoOnAtStations, |s| {
        s.auto_on_at_stations = vec![true, false]
    });
    bench.shack(ShackAttribute::QsoActiveAtStations, |s| {
        s.qso_active_at_stations = vec![false, true]
    });
    let before = bench.values();
    let r = refused(&bench.save(vec![SettingChange::Callsign("HB9BLA".into())]));
    assert_eq!(
        (r.reason, r.what_runs, r.field),
        (SettingsRefusal::InUse, Some(WhatRuns::Auto), None)
    );
    assert_eq!(bench.values(), before);
}

// Proves: TC-022-001-E
#[test]
fn in_use_is_named_by_the_first_refused_value_in_the_order_of_shack_settings() {
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::OnAirAtStations, |s| {
        s.on_air_at_stations = vec![true]
    });
    bench.shack(ShackAttribute::QsoActiveAtStations, |s| {
        s.qso_active_at_stations = vec![true]
    });
    // radio stands after callsign in ShackSettings; the request names it first.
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
fn values_but_the_callsign_and_the_radio_settings_are_taken_whatever_runs() {
    let mut bench = Bench::new();
    for what in WHAT_RUNS {
        runs_at(&mut bench, what, vec![true]);
    }
    assert_taken(&bench.save(vec![
        SettingChange::GridLocator("JN47".into()),
        SettingChange::SliceCount(1),
        SettingChange::HoldTx(true),
        SettingChange::InputAudioEndpoint(Some("in-1".into())),
        SettingChange::Split(SplitOperation::FakeIt),
    ]));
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

fn check_rows(bench: &mut Bench, rows: Vec<Row>) {
    check_rows_as(bench, rows, false)
}

/// The rows of view values, each a view change: no revision ('CL-005-07').
fn check_view_rows(bench: &mut Bench, rows: Vec<Row>) {
    check_rows_as(bench, rows, true)
}

fn check_rows_as(bench: &mut Bench, rows: Vec<Row>, view: bool) {
    for (change, field) in rows {
        let before = bench.values();
        let answer = if view {
            bench.save_view(vec![change.clone()])
        } else {
            bench.save(vec![change.clone()])
        };
        assert_row(&answer, field, &format!("{change:?}"));
        if field.is_some() {
            assert_eq!(bench.values(), before, "{change:?} changed nothing");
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
            SettingChange::OperatorCallsign(Some(s("K1"))),
            Some("operatorCallsign"),
        ),
        (
            SettingChange::OperatorCallsign(Some(s("k1abc"))),
            Some("operatorCallsign"),
        ),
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
        // The first and the last printable ASCII character, and the ones beyond.
        (SettingChange::QsoComment(Some(s("a ~"))), None),
        (
            SettingChange::QsoComment(Some(s("a\u{1f}"))),
            Some("qsoComment"),
        ),
        (
            SettingChange::QsoComment(Some(s("a\u{7f}"))),
            Some("qsoComment"),
        ),
        (SettingChange::QsoComment(Some(s("é"))), Some("qsoComment")),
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
    ];
    check_rows(&mut bench, rows);
    let view_rows: Vec<Row> = vec![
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
            SettingChange::StationUIPlaces(vec![place("B"), place("a"), place("B")]),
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
    check_view_rows(&mut bench, view_rows);
}

// Proves: TC-022-001-E
#[test]
fn settings_directory_is_absent_or_an_absolute_path() {
    let mut bench = Bench::new();
    let rows: Vec<Row> = vec![
        (SettingChange::SettingsDirectory(Some(s("D:/shack"))), None),
        (SettingChange::SettingsDirectory(None), None),
        (
            SettingChange::SettingsDirectory(Some(s(""))),
            Some("settingsDirectory"),
        ),
        (
            SettingChange::SettingsDirectory(Some(s("shack/settings"))),
            Some("settingsDirectory"),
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
fn cq_words_take_their_rule_at_each_edge() {
    let mut bench = Bench::new();
    let max = strategy_limits::CQ_DIRECTIVES_MAX;
    let rows: Vec<Row> = vec![
        (SettingChange::CqWords(vec![]), None),
        (SettingChange::CqWords(vec![s("DX"), s("ABCDEFG8")]), None),
        (SettingChange::CqWords(cq_words(max)), None),
        (SettingChange::CqWords(cq_words(max + 1)), Some("cqWords")),
        (
            SettingChange::CqWords(vec![s("DX"), s("ABCDEFGH9")]),
            Some("cqWords[2]"),
        ),
        (SettingChange::CqWords(vec![s("")]), Some("cqWords[1]")),
        (SettingChange::CqWords(vec![s("dx")]), Some("cqWords[1]")),
        (SettingChange::CqWords(vec![s("D-X")]), Some("cqWords[1]")),
        (
            SettingChange::CqWords(vec![s("DX"), s("EU"), s("DX")]),
            Some("cqWords[3]"),
        ),
        // A list comes before its members.
        (
            SettingChange::CqWords(vec![s("dx"); max + 1]),
            Some("cqWords"),
        ),
    ];
    check_rows(&mut bench, rows);
    assert_eq!(bench.values().cq_words, cq_words(max));
}

// Proves: TC-022-001-E
#[test]
fn udp_target_names_each_message_once() {
    let mut bench = Bench::new();
    let mut twice = udp("127.0.0.1", 2237);
    twice.messages = vec![
        UDPMessage::Heartbeat,
        UDPMessage::LoggedAdif,
        UDPMessage::Heartbeat,
    ];
    let mut both = udp("127.0.0.1", 2237);
    both.messages = vec![UDPMessage::Heartbeat, UDPMessage::LoggedAdif];
    assert_taken(&bench.save(vec![SettingChange::UdpTargets(vec![both.clone()])]));
    let answer = bench.save(vec![SettingChange::UdpTargets(vec![
        udp("127.0.0.1", 2238),
        twice,
    ])]);
    assert_eq!(refusal(&answer), invalid("udpTargets[2].messages[3]"));
    assert_eq!(bench.values().udp_targets, vec![both]);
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
        // A multiple of the step, so refused by the lower limit alone.
        (
            d(DisplaySettingChange::Speed(0.5 - step)),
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
    check_view_rows(&mut bench, rows);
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
    let drive = |band: &str| BandLevel {
        band: band.into(),
        drive_db: audio_drive::LEVEL_MIN_DB,
    };
    let rows: Vec<Row> = vec![
        (
            SettingChange::KeptAudioDrives(vec![drive("40m"), drive("20m")]),
            None,
        ),
        (
            SettingChange::KeptAudioDrives(vec![drive("20m"), drive("20m")]),
            Some("keptAudioDrives[2].band"),
        ),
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
            SettingChange::KeptCommonAudioDrive(audio_drive::LEVEL_MIN_DB),
            None,
        ),
        (
            SettingChange::KeptCommonAudioDrive(audio_drive::LEVEL_MAX_DB),
            None,
        ),
        (
            SettingChange::KeptCommonAudioDrive(audio_drive::LEVEL_MIN_DB - 1),
            Some("keptCommonAudioDrive"),
        ),
        (
            SettingChange::KeptCommonAudioDrive(audio_drive::LEVEL_MAX_DB + 1),
            Some("keptCommonAudioDrive"),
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
            SettingChange::FoxVerificationUrl(s("http://fox.example")),
            None,
        ),
        (
            SettingChange::FoxVerificationUrl(s("ftp://fox.example")),
            Some("foxVerificationURL"),
        ),
        (
            SettingChange::FoxVerificationUrl(s("https://fox.example")),
            None,
        ),
        (
            SettingChange::FoxVerificationUrl(s("https://")),
            Some("foxVerificationURL"),
        ),
        (
            SettingChange::FoxVerificationUrl(s("")),
            Some("foxVerificationURL"),
        ),
        (SettingChange::GuiClient(Some(s("S"))), None),
        (SettingChange::GuiClient(Some(s(""))), Some("guiClient")),
    ];
    check_rows(&mut bench, rows);
}

/// The change of lotwStationLocations to these, each a callsign and a name.
fn station_locations(of: &[(&str, &str)]) -> SettingChange {
    let location = |(callsign, name): &(&str, &str)| LoTWStationLocation {
        callsign: s(callsign),
        name: s(name),
    };
    SettingChange::LotwStationLocations(of.iter().map(location).collect())
}

// Proves: TC-022-001-E
#[test]
fn station_locations_take_their_rules_at_each_edge() {
    let mut bench = Bench::new();
    let (longest, too_long) = ("A1/".repeat(10) + "Z9", "A1/".repeat(11));
    assert_eq!((longest.len(), too_long.len()), (32, 33));
    let first = ("Q1ABC", "Home");
    let callsign = Some("lotwStationLocations[2].callsign");
    let name = Some("lotwStationLocations[2].name");
    let rows: Vec<Row> = vec![
        (station_locations(&[("A", "H")]), None),
        (station_locations(&[first, (&longest, "Home")]), None),
        (station_locations(&[first, ("Q1ABC/P", " ")]), None),
        (station_locations(&[]), None),
        (station_locations(&[first, ("", "Hut")]), callsign),
        (station_locations(&[first, (&too_long, "Hut")]), callsign),
        (station_locations(&[first, ("Q2abc", "Hut")]), callsign),
        (station_locations(&[first, ("Q2ABC-1", "Hut")]), callsign),
        (station_locations(&[first, ("Q2ÄBC", "Hut")]), callsign),
        (station_locations(&[first, ("Q1ABC", "Hut")]), callsign),
        (station_locations(&[first, ("Q2ABC", "")]), name),
        (
            station_locations(&[("Q1ABC", ""), ("Q2ABC", "Hut")]),
            Some("lotwStationLocations[1].name"),
        ),
    ];
    check_rows(&mut bench, rows);
}

// Proves: TC-022-001-E
#[test]
fn station_locations_are_kept_in_their_order_and_a_new_list_takes_the_place_of_the_whole() {
    let mut bench = Bench::new();
    for list in [
        &[("Q2ABC", "Hut"), ("Q1ABC", "Home")][..],
        &[("Q1ABC", "Attic")],
    ] {
        assert_taken(&bench.save(vec![station_locations(list)]));
        bench = bench.restart();
        let v = bench.values();
        let kept: Vec<_> = v
            .lotw_station_locations
            .iter()
            .map(|l| (l.callsign.as_str(), l.name.as_str()))
            .collect();
        assert_eq!(kept, list);
    }
}

/// A host name of this many characters, from 193 on, its labels of at most 63.
fn host_name(characters: usize) -> String {
    let label = "a".repeat(63);
    let name = [
        label.as_str(),
        &label,
        &label,
        &"a".repeat(characters - 192),
    ]
    .join(".");
    assert_eq!(name.len(), characters);
    name
}

// Proves: TC-022-001-E
#[test]
fn hosts_and_ipv4_addresses_take_their_rule_at_each_edge() {
    let mut bench = Bench::new();
    let mut rows: Vec<Row> = Vec::new();
    for (broker, taken) in [
        (host_name(253), true),
        (host_name(254), false),
        (s("a"), true),
        (s("bad_host"), false),
        (s("broker.local:1"), true),
        (s("broker.local:65535"), true),
        (s("broker.local:"), false),
        (s(":1883"), false),
        (s("[::1]"), true),
        (s("::1"), false),
        (s("[broker.local]"), false),
        (s("[::1"), false),
    ] {
        rows.push((
            SettingChange::PskSpotsBroker(Some(broker)),
            (!taken).then_some("pskSpotsBroker"),
        ));
    }
    for (address, taken) in [
        (host_name(253), true),
        (host_name(254), false),
        (s("::1"), true),
        (s("[::1]"), false),
        (s("239.255.0.1"), true),
        (s("127.0.0.1:2237"), false),
        (s("bad_host"), false),
        (s(""), false),
    ] {
        rows.push((
            SettingChange::UdpTargets(vec![udp(&address, 2237)]),
            (!taken).then_some("udpTargets[1].address"),
        ));
    }
    rows.push((
        SettingChange::UdpTargets(vec![udp("127.0.0.1", -1)]),
        Some("udpTargets[1].port"),
    ));
    type Address = fn(Option<String>) -> SettingChange;
    let addresses: [(Address, &str); 2] = [
        (SettingChange::FlexRadioAddress, "flexRadioAddress"),
        (SettingChange::FlexDiscoveryAddress, "flexDiscoveryAddress"),
    ];
    for (change, field) in addresses {
        rows.push((change(None), None));
        for taken in ["0.0.0.0", "255.255.255.255"] {
            rows.push((change(Some(s(taken))), None));
        }
        for outside in [
            "",
            "256.1.1.1",
            "192.168.1",
            "192.168.1.2.3",
            "::1",
            "radio",
        ] {
            rows.push((change(Some(s(outside))), Some(field)));
        }
    }
    check_rows(&mut bench, rows);
}

// Proves: TC-022-001-E
#[test]
fn udp_targets_multicast_values_take_their_rule_at_each_edge() {
    let mut bench = Bench::new();
    let ttl = |n: i64| {
        let mut target = udp("239.255.0.1", 2237);
        target.multicast_ttl = n;
        SettingChange::UdpTargets(vec![target])
    };
    let interface = |text: Option<&str>| {
        let mut target = udp("239.255.0.1", 2237);
        target.multicast_interface = text.map(String::from);
        SettingChange::UdpTargets(vec![udp("127.0.0.1", 2238), target])
    };
    let mut rows: Vec<Row> = vec![
        (ttl(0), None),
        (ttl(255), None),
        (ttl(-1), Some("udpTargets[1].multicastTtl")),
        (ttl(256), Some("udpTargets[1].multicastTtl")),
    ];
    // Absent, an IPv4 address in dotted decimal form, an IPv6 interface index from 1.
    for taken in [
        None,
        Some("192.168.1.2"),
        Some("255.255.255.255"),
        Some("1"),
        Some("12"),
    ] {
        rows.push((interface(taken), None));
    }
    for outside in [
        "",
        "0",
        "-1",
        "1.5",
        "192.168.1.256",
        "192.168.1",
        "::1",
        "eth0",
    ] {
        rows.push((
            interface(Some(outside)),
            Some("udpTargets[2].multicastInterface"),
        ));
    }
    check_rows(&mut bench, rows);
}

// Proves: TC-022-001-E
#[test]
fn audio_endpoint_ids_take_their_rule_at_each_edge() {
    let mut bench = Bench::new();
    let max = audio_endpoint_naming::MAX_TEXT_BYTES;
    type Endpoint = fn(Option<String>) -> SettingChange;
    let endpoints: [(Endpoint, &str); 2] = [
        (SettingChange::InputAudioEndpoint, "inputAudioEndpoint"),
        (SettingChange::OutputAudioEndpoint, "outputAudioEndpoint"),
    ];
    let mut rows: Vec<Row> = Vec::new();
    for (change, field) in endpoints {
        rows.extend([
            (change(Some(s("i"))), None),
            (change(Some("i".repeat(max))), None),
            (change(Some("é".repeat(max / 2))), None),
            (change(None), None),
            (change(Some(s(""))), Some(field)),
            (change(Some("i".repeat(max + 1))), Some(field)),
            // No more characters than the limit, but more bytes.
            (change(Some("é".repeat(max / 2 + 1))), Some(field)),
        ]);
    }
    check_rows(&mut bench, rows);
}

type HeaderValue = fn(&mut CabrilloHeader) -> &mut Option<String>;

/// Every value of CabrilloHeader by its name.
const HEADER_VALUES: [(&str, HeaderValue); 14] = [
    ("location", |h| &mut h.location),
    ("contestName", |h| &mut h.contest_name),
    ("headerCallsign", |h| &mut h.header_callsign),
    ("categoryOperator", |h| &mut h.category_operator),
    ("categoryTransmitter", |h| &mut h.category_transmitter),
    ("categoryPower", |h| &mut h.category_power),
    ("categoryAssisted", |h| &mut h.category_assisted),
    ("categoryBand", |h| &mut h.category_band),
    ("claimedScore", |h| &mut h.claimed_score),
    ("operators", |h| &mut h.operators),
    ("club", |h| &mut h.club),
    ("operatorName", |h| &mut h.operator_name),
    ("address1", |h| &mut h.address1),
    ("address2", |h| &mut h.address2),
];

// Proves: TC-022-001-E
#[test]
fn cabrillo_header_values_are_absent_or_one_line_that_is_not_empty() {
    let mut bench = Bench::new();
    let absent = bench.values().cabrillo_header;
    let mut full = absent.clone();
    for (_, value) in HEADER_VALUES {
        assert_eq!(*value(&mut full), None, "each absent until he sets it");
        *value(&mut full) = Some(s("x"));
    }
    let save = |bench: &mut Bench, header: &CabrilloHeader| {
        bench.save(vec![SettingChange::CabrilloHeader(Box::new(
            header.clone(),
        ))])
    };
    assert_row(
        &save(&mut bench, &full),
        None,
        "every value of one character",
    );
    assert_eq!(bench.values().cabrillo_header, full);
    for (name, value) in HEADER_VALUES {
        for outside in ["", "\n", "\r", "one\ntwo", "one\rtwo", "one\r\n"] {
            let mut header = full.clone();
            *value(&mut header) = Some(s(outside));
            let field = format!("cabrilloHeader.{name}");
            let row = format!("{field} = {outside:?}");
            assert_row(&save(&mut bench, &header), Some(&field), &row);
        }
    }
    assert_eq!(bench.values().cabrillo_header, full, "nothing changed");
    assert_row(&save(&mut bench, &absent), None, "every value absent");
}

// ---------------------------------------------------------------------------------------------
// catPlace: where the radio through CAT last answered, kept and forgotten.

/// The settings with the IC-7300 named and catPlace kept for it, over files of their own, with
/// Hamlib registering the IC-7300 and the IC-705.
fn with_cat_place(place: &CatPlace) -> Bench {
    let place = place.clone();
    let storage = storage_with_shack(|k| {
        k.radio = Some(cat("Icom IC-7300"));
        k.cat_place = Some(place);
    });
    let setup = Setup {
        shack: ShackState {
            hamlib_rigs: vec![rig("Icom", "IC-7300", true), rig("Icom", "IC-705", true)],
            ..ShackState::default()
        },
        ..Setup::default()
    };
    Bench::start(setup, storage)
}

// Factor: keptCatPlace=otherRadioNamed
// Proves: TC-022-001-P
#[test]
fn another_radio_named_forgets_the_cat_place_also_for_the_next_start() {
    let place = cat_place("COM4", 9600);
    for other in [Some(cat("Icom IC-705")), None] {
        let mut bench = with_cat_place(&place);
        assert_eq!(
            bench.values().cat_place,
            Some(place.clone()),
            "kept at first"
        );
        let before = bench.values();
        let request = save(
            Some(before.revision),
            vec![SettingChange::Radio(other.clone())],
        );
        bench.send(op(), request.clone());
        assert_eq!(bench.pending_keepings(), 1, "{other:?}: kept in one step");
        bench.finish_keepings();
        assert_taken(&bench.answer_since(0, op(), &request));
        let after = bench.values();
        assert_eq!(after.radio, other);
        assert_eq!(
            after.cat_place, None,
            "{other:?}: forgotten with the change"
        );
        let next = bench.restart().values();
        assert_eq!(
            (next.radio, next.cat_place),
            (other.clone(), None),
            "{other:?}: also after the next start"
        );
    }
}

// Factor: keptCatPlace=sameRadioNamed
// Proves: TC-022-001-E
#[test]
fn the_same_radio_named_again_keeps_the_cat_place() {
    let place = cat_place("COM4", 9600);
    let mut bench = with_cat_place(&place);
    let answer = bench.save(vec![SettingChange::Radio(Some(cat("Icom IC-7300")))]);
    assert_taken(&answer);
    assert_eq!(bench.values().cat_place, Some(place.clone()));
    assert_eq!(bench.restart().values().cat_place, Some(place));
}

// Factor: keptCatPlace=namedByOperator
// Proves: TC-022-001-N
#[test]
fn cat_place_named_by_the_operator_is_refused_by_its_name() {
    let place = cat_place("COM4", 9600);
    let mut bench = with_cat_place(&place);
    let before = bench.values();
    let other = cat_place("COM5", 115_200);
    let rows = [
        vec![SettingChange::CatPlace(Some(other.clone()))],
        vec![SettingChange::CatPlace(None)],
        // Another name the SaveShack may not name comes before an invalid value, wherever it
        // stands in the change.
        vec![
            SettingChange::Callsign(s("x")),
            SettingChange::CatPlace(Some(other.clone())),
        ],
        // ... and before a name twice.
        vec![
            SettingChange::Callsign(s("HB9BLA")),
            SettingChange::Callsign(s("DL1ABC")),
            SettingChange::CatPlace(Some(other)),
        ],
    ];
    for changes in rows {
        let answer = bench.save(changes.clone());
        assert_eq!(refusal(&answer), invalid("catPlace"), "{changes:?}");
        assert_eq!(bench.values(), before, "{changes:?} changed nothing");
    }
}

// Proves: TC-022-001-E
#[test]
fn radio_controllers_cat_place_takes_its_rule_at_each_edge() {
    let mut bench = Bench::new();
    let mut rows: Vec<(Option<CatPlace>, Option<&str>)> = vec![
        (None, None),
        (Some(cat_place("COM1", 9600)), None),
        (Some(cat_place("COM256", 9600)), None),
        (Some(cat_place("COM0", 9600)), Some("catPlace.serialPort")),
        (Some(cat_place("COM257", 9600)), Some("catPlace.serialPort")),
        (Some(cat_place("COM", 9600)), Some("catPlace.serialPort")),
        (Some(cat_place("LPT1", 9600)), Some("catPlace.serialPort")),
        (Some(cat_place("", 9600)), Some("catPlace.serialPort")),
    ];
    for rate in SERIAL_RATES {
        rows.push((Some(cat_place("COM4", rate)), None));
    }
    let highest = SERIAL_RATES.iter().max().copied().expect("a rate");
    let lowest = SERIAL_RATES.iter().min().copied().expect("a rate");
    for rate in [0, lowest - 1, highest + 1, highest * 2, 14_400] {
        assert!(!SERIAL_RATES.contains(&rate), "{rate} is no serial rate");
        rows.push((Some(cat_place("COM4", rate)), Some("catPlace.serialRate")));
    }
    // A place known by its name alone.
    let mut by_name = cat_place("COM4", 9600);
    by_name.container = None;
    by_name.usb_parent = None;
    rows.push((Some(by_name), None));
    for (place, field) in rows {
        let before = bench.values();
        let answer = bench.ask(
            SettingsConnection::RadioControllerSettings,
            save(None, vec![SettingChange::CatPlace(place.clone())]),
        );
        assert_row(&answer, field, &format!("{place:?}"));
        if field.is_some() {
            assert_eq!(bench.values(), before, "{place:?} changed nothing");
        } else {
            assert_eq!(bench.values().cat_place, place);
        }
    }
}
