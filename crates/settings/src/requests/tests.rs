use super::*;
use crate::audio::RadioPlace;
use crate::neighbours::HamlibRig;
use crate::port::{ReplaceContestFile, ResetFrequencies};
use crate::strategy::{builtin_operating_strategies, OperatingStrategy};
use crate::values::{OperatingMode, StationLetter, WorkingFrequency};

#[derive(Default)]
struct Shack {
    auto_on: bool,
    qso_active: bool,
    on_air: bool,
    tune_on: bool,
    selected: Vec<OperatingStrategy>,
}

impl ShackSeam for Shack {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        vec![false, self.auto_on]
    }
    fn qso_active_at_stations(&self) -> Vec<bool> {
        vec![self.qso_active]
    }
    fn slices_offered(&self) -> i64 {
        8
    }
    fn hamlib_rigs(&self) -> Vec<HamlibRig> {
        Vec::new()
    }
    fn radio_place(&self) -> Option<RadioPlace> {
        None
    }
    fn on_air_at_stations(&self) -> Vec<bool> {
        vec![false, self.on_air]
    }
    fn tune_on_at_stations(&self) -> Vec<bool> {
        vec![self.tune_on]
    }
    fn selected_strategies(&self) -> Vec<OperatingStrategy> {
        self.selected.clone()
    }
}

const UI: SettingsConnection = SettingsConnection::ShackSettingsUI;

fn judge(
    store: &Store,
    shack: &Shack,
    connection: SettingsConnection,
    request: SettingsRequest,
) -> Result<Store, Refusal> {
    let ctx = Context {
        store,
        shack,
        now_ms: 1_000,
    };
    match decide(&ctx, connection, &request)? {
        Action::Keep { after, .. } => Ok(*after),
        other => panic!("{other:?}"),
    }
}

fn refusal(reason: SettingsRefusal, field: Option<&str>) -> Refusal {
    Refusal {
        reason,
        field: field.map(Into::into),
        what_runs: None,
    }
}

fn save(expected: Option<i64>, changes: Vec<SettingChange>) -> SettingsRequest {
    SettingsRequest::SaveShack(SaveShack {
        expected_revision: expected,
        changes,
    })
}

fn store() -> Store {
    Store::first_start("1234567".into(), &[])
}

#[test]
fn a_save_is_refused_by_the_first_reason_in_order() {
    let s = store();
    let shack = Shack {
        auto_on: true,
        ..Shack::default()
    };
    let gain = SettingChange::DisplaySetting(DisplaySettingChange::GainDb(5));
    let over_ui = SettingsConnection::SettingsUI(StationLetter::A);
    let r = judge(
        &s,
        &shack,
        over_ui,
        save(
            None,
            vec![gain.clone(), SettingChange::Callsign("X".into())],
        ),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("callsign"))
    );
    let r = judge(
        &s,
        &shack,
        UI,
        save(None, vec![SettingChange::Callsign("HB9BLA".into())]),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("expectedRevision"))
    );
    let r = judge(&s, &shack, UI, save(Some(0), Vec::new()));
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("changes"))
    );
    let r = judge(
        &s,
        &shack,
        UI,
        save(Some(9), vec![SettingChange::Callsign("bad".into())]),
    );
    assert_eq!(
        r.unwrap_err(),
        Refusal {
            reason: SettingsRefusal::InUse,
            field: None,
            what_runs: Some(WhatRuns::Auto)
        }
    );
    let quiet = Shack::default();
    let r = judge(
        &s,
        &quiet,
        UI,
        save(
            Some(9),
            vec![
                SettingChange::SuperFoxTolerance(0),
                SettingChange::OtherName("shackId".into()),
            ],
        ),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("shackId"))
    );
    let twice = vec![
        SettingChange::SuperFoxTolerance(0),
        SettingChange::HoldTx(true),
        SettingChange::SuperFoxTolerance(40),
    ];
    let r = judge(&s, &quiet, UI, save(Some(9), twice));
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("superFoxTolerance"))
    );
    let order = vec![SettingChange::SuperFoxTolerance(0), gain.clone()];
    let r = judge(&s, &quiet, UI, save(Some(9), order));
    assert_eq!(
        r.unwrap_err(),
        refusal(
            SettingsRefusal::InvalidSettings,
            Some("displaySettings.gainDb")
        )
    );
    let r = judge(
        &s,
        &quiet,
        UI,
        save(Some(9), vec![SettingChange::SuperFoxTolerance(40)]),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::RevisionConflict, None)
    );
    let after = judge(
        &s,
        &quiet,
        UI,
        save(Some(0), vec![SettingChange::SuperFoxTolerance(40)]),
    )
    .unwrap();
    assert_eq!(
        (after.values.super_fox_tolerance, after.values.revision),
        (40, 1)
    );
}

#[test]
fn what_runs_is_named_for_the_first_value_in_the_order_of_shack_settings() {
    let s = store();
    let in_use = |what| Refusal {
        reason: SettingsRefusal::InUse,
        field: None,
        what_runs: Some(what),
    };
    let both = Shack {
        auto_on: true,
        qso_active: true,
        on_air: true,
        ..Shack::default()
    };
    let radio_first = vec![
        SettingChange::Radio(None),
        SettingChange::Callsign("HB9BLA".into()),
    ];
    let r = judge(&s, &both, UI, save(Some(0), radio_first));
    assert_eq!(r.unwrap_err(), in_use(WhatRuns::Auto));
    let qso_only = Shack {
        qso_active: true,
        on_air: true,
        ..Shack::default()
    };
    let gui_first = vec![
        SettingChange::GuiClient(None),
        SettingChange::Callsign("HB9BLA".into()),
    ];
    let r = judge(&s, &qso_only, UI, save(Some(0), gui_first));
    assert_eq!(r.unwrap_err(), in_use(WhatRuns::Qso));
    let flex_first = || {
        vec![
            SettingChange::FlexRegisterPort(None),
            SettingChange::Callsign("HB9BLA".into()),
            SettingChange::Radio(None),
        ]
    };
    for (on_air, tune_on, what) in [
        (true, true, WhatRuns::Transmission),
        (false, true, WhatRuns::Tune),
    ] {
        let sending = Shack {
            on_air,
            tune_on,
            ..Shack::default()
        };
        let r = judge(&s, &sending, UI, save(Some(0), flex_first()));
        assert_eq!(r.unwrap_err(), in_use(what));
        let callsign = vec![SettingChange::Callsign("HB9BLA".into())];
        assert!(judge(&s, &sending, UI, save(Some(0), callsign)).is_ok());
    }
    assert!(judge(&s, &Shack::default(), UI, save(Some(0), flex_first())).is_ok());
}

#[test]
fn a_settings_directory_is_absent_or_absolute_and_kept_with_the_other_values() {
    let s = store();
    let quiet = Shack::default();
    for bad in ["", "shack"] {
        let r = judge(
            &s,
            &quiet,
            UI,
            save(
                Some(0),
                vec![SettingChange::SettingsDirectory(Some(bad.into()))],
            ),
        );
        assert_eq!(
            r.unwrap_err(),
            refusal(SettingsRefusal::InvalidSettings, Some("settingsDirectory")),
            "{bad:?}"
        );
    }
    let ctx = Context {
        store: &s,
        shack: &quiet,
        now_ms: 1_000,
    };
    let request = save(
        Some(0),
        vec![
            SettingChange::Callsign("HB9BLA".into()),
            SettingChange::SettingsDirectory(Some("D:/shack".into())),
        ],
    );
    let Ok(Action::Keep {
        after,
        parts,
        directory,
    }) = decide(&ctx, UI, &request)
    else {
        panic!("taken");
    };
    assert_eq!(after.values.callsign, "HB9BLA");
    assert_eq!(parts, vec![KeptPartKind::ShackSettings]);
    assert_eq!(directory, Some(Some("D:/shack".into())));
    let r = judge(
        &s,
        &quiet,
        UI,
        save(Some(0), vec![SettingChange::SettingsDirectory(None)]),
    );
    assert!(r.is_ok());
}

#[test]
fn a_view_change_carries_no_revision_and_counts_none() {
    let s = store();
    let shack = Shack::default();
    let view = vec![SettingChange::StationUIShown(Some("B".into()))];
    let r = judge(&s, &shack, UI, save(Some(0), view.clone()));
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("expectedRevision"))
    );
    let after = judge(&s, &shack, UI, save(None, view)).unwrap();
    assert_eq!(
        (
            after.values.station_ui_shown.as_deref(),
            after.values.revision
        ),
        (Some("B"), 0)
    );
    let over_ui = SettingsConnection::SettingsUI(StationLetter::C);
    let gain = vec![SettingChange::DisplaySetting(DisplaySettingChange::GainDb(
        70,
    ))];
    let after = judge(&s, &shack, over_ui, save(None, gain)).unwrap();
    assert_eq!(after.values.display_settings.gain_db, 70);
}

#[test]
fn a_parts_own_save_passes_what_runs_and_names_its_list_only() {
    let s = store();
    let shack = Shack {
        on_air: true,
        ..Shack::default()
    };
    let rc = SettingsConnection::RadioControllerSettings;
    let radio = crate::values::RadioChoice {
        model: "Icom IC-7300".into(),
        kind: crate::values::RadioKind::Cat,
        slices_offered: 1,
    };
    let after = judge(
        &s,
        &shack,
        rc,
        save(None, vec![SettingChange::Radio(Some(radio.clone()))]),
    )
    .unwrap();
    assert_eq!(
        (after.values.radio, after.values.revision),
        (Some(radio.clone()), 1)
    );
    let r = judge(
        &s,
        &shack,
        UI,
        save(Some(0), vec![SettingChange::Radio(None)]),
    );
    assert_eq!(r.unwrap_err().what_runs, Some(WhatRuns::Transmission));
    let r = judge(
        &s,
        &Shack::default(),
        UI,
        save(Some(0), vec![SettingChange::Radio(Some(radio))]),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("radio"))
    );
    let r = judge(
        &s,
        &shack,
        rc,
        save(None, vec![SettingChange::HoldTx(true)]),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("holdTx"))
    );
    let r = judge(
        &s,
        &shack,
        SettingsConnection::QsoSettings(StationLetter::A),
        save(None, Vec::new()),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("changes"))
    );
}

fn cat_place(serial_port: &str, serial_rate: i64) -> crate::values::CatPlace {
    crate::values::CatPlace {
        container: Some("{6a1f}".into()),
        usb_parent: None,
        serial_port: serial_port.into(),
        serial_rate,
    }
}

#[test]
fn the_radio_controllers_cat_place_is_kept_without_a_revision() {
    let s = store();
    let rc = SettingsConnection::RadioControllerSettings;
    let place = cat_place("COM3", 9600);
    let keep = vec![SettingChange::CatPlace(Some(place.clone()))];
    let after = judge(&s, &Shack::default(), rc, save(None, keep)).unwrap();
    assert_eq!(after.values.cat_place, Some(place));
    assert_eq!(after.values.revision, s.values.revision);
}

#[test]
fn a_cat_place_outside_its_rule_is_refused() {
    let s = store();
    let rc = SettingsConnection::RadioControllerSettings;
    for (port, rate, field) in [
        ("COM3", 9601, "catPlace.serialRate"),
        ("COM0", 9600, "catPlace.serialPort"),
        ("COM257", 9600, "catPlace.serialPort"),
        ("COM03", 9600, "catPlace.serialPort"),
        // The port is the first value outside its rule.
        ("COM0", 9601, "catPlace.serialPort"),
    ] {
        let keep = vec![SettingChange::CatPlace(Some(cat_place(port, rate)))];
        let r = judge(&s, &Shack::default(), rc, save(None, keep));
        assert_eq!(
            r.unwrap_err(),
            refusal(SettingsRefusal::InvalidSettings, Some(field)),
            "{port} {rate}"
        );
    }
}

#[test]
fn the_operator_may_not_name_the_cat_place() {
    let s = store();
    let keep = vec![SettingChange::CatPlace(Some(cat_place("COM3", 9600)))];
    let r = judge(&s, &Shack::default(), UI, save(Some(0), keep));
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("catPlace"))
    );
}

#[test]
fn another_radio_named_forgets_the_cat_place_and_the_same_radio_keeps_it() {
    let mut s = store();
    let list = s.values.radio_list.clone();
    s.values.radio = Some(list[0].clone());
    s.values.cat_place = Some(cat_place("COM3", 9600));
    let quiet = Shack::default();
    let same = vec![SettingChange::Radio(Some(list[0].clone()))];
    let after = judge(&s, &quiet, UI, save(Some(0), same)).unwrap();
    assert_eq!(after.values.cat_place, s.values.cat_place);
    let other = vec![SettingChange::Radio(Some(list[1].clone()))];
    let after = judge(&s, &quiet, UI, save(Some(0), other)).unwrap();
    assert_eq!(after.values.cat_place, None);
}

fn create(collection: SettingsCollection, expected: Option<i64>) -> CreateEntry {
    CreateEntry {
        collection,
        expected_revision: expected,
        operating_strategy: None,
        wanted: None,
        frequency: None,
    }
}

fn strategy(name: &str) -> OperatingStrategy {
    let mut s = builtin_operating_strategies().remove(1);
    s.name = name.into();
    s
}

#[test]
fn a_created_strategy_is_refused_in_order_and_added_at_the_end() {
    let s = store();
    let shack = Shack::default();
    let mut c = create(SettingsCollection::StationRecords, Some(0));
    let r = judge(
        &s,
        &shack,
        UI,
        SettingsRequest::CreateEntry(Box::new(c.clone())),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("collection"))
    );
    c.collection = SettingsCollection::OperatingStrategies;
    let r = judge(
        &s,
        &shack,
        UI,
        SettingsRequest::CreateEntry(Box::new(c.clone())),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("operatingStrategy"))
    );
    c.operating_strategy = Some(strategy("dxcc ALL"));
    let r = judge(
        &s,
        &shack,
        UI,
        SettingsRequest::CreateEntry(Box::new(c.clone())),
    );
    assert_eq!(r.unwrap_err(), refusal(SettingsRefusal::EntryExists, None));
    c.operating_strategy = Some(strategy("Mine"));
    c.expected_revision = Some(1);
    let r = judge(
        &s,
        &shack,
        UI,
        SettingsRequest::CreateEntry(Box::new(c.clone())),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::RevisionConflict, None)
    );
    c.expected_revision = Some(0);
    let after = judge(&s, &shack, UI, SettingsRequest::CreateEntry(Box::new(c))).unwrap();
    assert_eq!(
        after.values.operating_strategies.last().unwrap().name,
        "Mine"
    );
    assert_eq!(
        (after.values.strategies_revision, after.values.revision),
        (1, 0)
    );
}

#[test]
fn a_builtin_is_changed_in_place_and_set_back() {
    let s = store();
    let shack = Shack::default();
    let mut changed = builtin_operating_strategies().remove(4);
    changed.auto_keys.cq_calls = 9;
    let update = |name: &str, member: OperatingStrategy| UpdateEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: Some(0),
        key: name.into(),
        operating_strategy: Some(member),
        frequency: None,
        station_record: None,
        contest_keys: None,
    };
    let mut renamed = changed.clone();
    renamed.name = "casual".into();
    let r = judge(
        &s,
        &shack,
        UI,
        SettingsRequest::UpdateEntry(Box::new(update("CASUAL", renamed))),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("name"))
    );
    let after = judge(
        &s,
        &shack,
        UI,
        SettingsRequest::UpdateEntry(Box::new(update("Casual", changed.clone()))),
    )
    .unwrap();
    assert_eq!(after.values.operating_strategies[4], changed);
    assert_eq!(after.values.operating_strategies.len(), 6);
    let delete = DeleteEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: Some(1),
        key: "Casual".into(),
    };
    let back = judge(&after, &shack, UI, SettingsRequest::DeleteEntry(delete)).unwrap();
    assert_eq!(
        back.values.operating_strategies,
        builtin_operating_strategies()
    );
    assert_eq!(back.values.strategies_revision, 2);
}

#[test]
fn a_selected_own_strategy_is_neither_deleted_nor_renamed() {
    let mut s = store();
    s.own_strategies.push(strategy("Mine"));
    s.derive();
    let shack = Shack {
        selected: vec![strategy("Mine")],
        ..Shack::default()
    };
    let delete = DeleteEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: Some(0),
        key: "mine".into(),
    };
    let r = judge(&s, &shack, UI, SettingsRequest::DeleteEntry(delete));
    assert_eq!(r.unwrap_err().what_runs, Some(WhatRuns::Selection));
    let unknown = DeleteEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: Some(0),
        key: "Other".into(),
    };
    let r = judge(&s, &shack, UI, SettingsRequest::DeleteEntry(unknown));
    assert_eq!(r.unwrap_err(), refusal(SettingsRefusal::EntryUnknown, None));
}

#[test]
fn a_station_updates_its_own_record_only_without_a_revision() {
    let s = store();
    let shack = Shack::default();
    let record = crate::values::StationRecord {
        station_letter: "B".into(),
        band: Some("20m".into()),
        operating_mode: OperatingMode::Ft8,
        selected_strategy_name: "Mine".into(),
        special_activity: crate::neighbours::Activity::None,
        qso_exchange: None,
        rx_offset_hz: None,
        tx_offset_hz: None,
        tx_power: None,
        propagation_mode: None,
    };
    let update = |key: &str| UpdateEntry {
        collection: SettingsCollection::StationRecords,
        expected_revision: None,
        key: key.into(),
        operating_strategy: None,
        frequency: None,
        station_record: Some(record.clone()),
        contest_keys: None,
    };
    let station = SettingsConnection::StationSettings(StationLetter::B);
    let r = judge(
        &s,
        &shack,
        station,
        SettingsRequest::UpdateEntry(Box::new(update("A"))),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("key"))
    );
    let r = judge(
        &s,
        &shack,
        UI,
        SettingsRequest::UpdateEntry(Box::new(update("B"))),
    );
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("collection"))
    );
    let after = judge(
        &s,
        &shack,
        station,
        SettingsRequest::UpdateEntry(Box::new(update("B"))),
    )
    .unwrap();
    assert_eq!(
        (after.values.station_records.len(), after.values.revision),
        (1, 0)
    );
}

#[test]
fn working_frequencies_are_keyed_and_reset() {
    let s = store();
    let shack = Shack::default();
    let delete = DeleteEntry {
        collection: SettingsCollection::WorkingFrequencies,
        expected_revision: Some(0),
        key: "FT8 20m 14074000".into(),
    };
    let after = judge(&s, &shack, UI, SettingsRequest::DeleteEntry(delete)).unwrap();
    assert_eq!(after.values.working_frequencies.len(), 36);
    assert_eq!(after.values.revision, 1);
    let mut c = create(SettingsCollection::WorkingFrequencies, Some(1));
    c.frequency = Some(WorkingFrequency {
        operating_mode: OperatingMode::Ft4,
        band: "40m".into(),
        dial_frequency_hz: 7_047_500,
    });
    let r = judge(
        &after,
        &shack,
        UI,
        SettingsRequest::CreateEntry(Box::new(c)),
    );
    assert_eq!(r.unwrap_err(), refusal(SettingsRefusal::EntryExists, None));
    let reset = SettingsRequest::ResetFrequencies(ResetFrequencies {
        expected_revision: Some(1),
    });
    let back = judge(&after, &shack, UI, reset).unwrap();
    assert_eq!(back.values.working_frequencies.len(), 37);
}

#[test]
fn the_wanted_list_takes_the_shack_time_and_ranking_takes_entries_off() {
    let s = store();
    let shack = Shack::default();
    let mut c = create(SettingsCollection::WantedList, Some(0));
    c.wanted = Some(WantedEntry {
        pattern: "3Y0J".into(),
        added_utc_ms: 5,
    });
    let after = judge(&s, &shack, UI, SettingsRequest::CreateEntry(Box::new(c))).unwrap();
    assert_eq!(
        after.values.wanted_list,
        [WantedEntry {
            pattern: "3Y0J".into(),
            added_utc_ms: 1_000
        }]
    );
    let ranking = SettingsConnection::RankingSettings(StationLetter::A);
    let worked = |p: &str| SettingsRequest::WantedWorked(WantedWorked { pattern: p.into() });
    let r = judge(&after, &shack, UI, worked("3Y0J"));
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, None)
    );
    let r = judge(&after, &shack, ranking, worked("3Y0*"));
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("pattern"))
    );
    let r = judge(&after, &shack, ranking, worked("3Y0K"));
    assert_eq!(r.unwrap_err(), refusal(SettingsRefusal::EntryUnknown, None));
    let gone = judge(&after, &shack, ranking, worked("3Y0J")).unwrap();
    assert!(gone.values.wanted_list.is_empty());
    assert_eq!(gone.values.wanted_list_revision, 2);
}

const STATION_UI: SettingsConnection = SettingsConnection::SettingsUI(StationLetter::A);

fn select(id: Option<&str>) -> SettingsRequest {
    SettingsRequest::SelectContest(SelectContest {
        contest_id: id.map(Into::into),
    })
}

#[test]
fn a_contest_is_selected_changed_and_ended_for_the_shack() {
    let s = store();
    let shack = Shack::default();
    let selected = judge(&s, &shack, STATION_UI, select(Some("ww_digi"))).unwrap();
    let v = &selected.values;
    assert_eq!(v.selected_contest.as_ref(), Some(&v.contests[0]));
    assert_eq!(
        v.contest_selected_at.as_deref(),
        Some("1970-01-01T00:00:01Z")
    );
    assert_eq!(v.revision, 0);

    let later = Context {
        store: &selected,
        shack: &shack,
        now_ms: 9_000,
    };
    let Ok(Action::Keep { after, parts, .. }) =
        decide(&later, STATION_UI, &select(Some("ww_digi")))
    else {
        panic!("taken");
    };
    assert_eq!(after.values, selected.values, "the moment stays");
    assert!(parts.is_empty());

    let other = selected.values.contests[1].id.clone();
    let Ok(Action::Keep { after, parts, .. }) = decide(&later, STATION_UI, &select(Some(&other)))
    else {
        panic!("taken");
    };
    assert_eq!(parts, [KeptPartKind::ShackSettings]);
    assert_eq!(after.values.selected_contest.as_ref().unwrap().id, other);
    assert_eq!(
        after.values.contest_selected_at.as_deref(),
        Some("1970-01-01T00:00:09Z")
    );

    let ended = judge(&selected, &shack, STATION_UI, select(None)).unwrap();
    assert_eq!(ended.values, s.values);
}

#[test]
fn a_selection_is_refused_by_the_first_reason_in_order() {
    let s = store();
    let auto = Shack {
        auto_on: true,
        ..Shack::default()
    };
    for connection in [UI, SettingsConnection::RadioControllerSettings] {
        let r = judge(&s, &auto, connection, select(Some("none")));
        assert_eq!(
            r.unwrap_err(),
            refusal(SettingsRefusal::InvalidSettings, None)
        );
    }
    for id in [Some("none"), Some("ww_digi"), None] {
        let r = judge(&s, &auto, STATION_UI, select(id)).unwrap_err();
        assert_eq!(
            (r.reason, r.field, r.what_runs),
            (SettingsRefusal::InUse, None, Some(WhatRuns::Auto))
        );
    }
    let busy = Shack {
        qso_active: true,
        on_air: true,
        ..Shack::default()
    };
    let r = judge(&s, &busy, STATION_UI, select(Some("none")));
    assert_eq!(r.unwrap_err(), refusal(SettingsRefusal::EntryUnknown, None));
    assert!(judge(&s, &busy, STATION_UI, select(Some("ww_digi"))).is_ok());
}

#[test]
fn contest_keys_are_kept_by_id_and_the_file_refused_while_a_contest_runs() {
    let s = store();
    let shack = Shack::default();
    let mut keys = crate::contest::ContestKeys {
        ranking_keys: crate::contest::contest_table()[0].ranking_keys.clone(),
        auto_keys: crate::contest::contest_table()[0].auto_keys,
        operator_alert_sound: Some(crate::strategy::OperatorAlertSound::Bell),
        highlights: crate::contest::contest_highlights(),
    };
    let leaves_for_callers = !keys.auto_keys.leave_for_calling_stations;
    keys.auto_keys.leave_for_calling_stations = leaves_for_callers;
    let update = UpdateEntry {
        collection: SettingsCollection::ContestKeys,
        expected_revision: Some(0),
        key: "ww_digi".into(),
        operating_strategy: None,
        frequency: None,
        station_record: None,
        contest_keys: Some(keys),
    };
    let after = judge(
        &s,
        &shack,
        UI,
        SettingsRequest::UpdateEntry(Box::new(update)),
    )
    .unwrap();
    let kept_keys = &after.values.contests[0].auto_keys;
    assert_eq!(kept_keys.leave_for_calling_stations, leaves_for_callers);
    assert_eq!(after.values.revision, 1);
    let replace = SettingsRequest::ReplaceContestFile(ReplaceContestFile {
        contests: Vec::new(),
    });
    let running = judge(&after, &shack, STATION_UI, select(Some("ww_digi"))).unwrap();
    let use_shipped = SettingsRequest::UseShippedContests(crate::port::UseShippedContests);
    for request in [replace.clone(), use_shipped.clone()] {
        let r = judge(&running, &shack, UI, request);
        assert_eq!(
            r.unwrap_err(),
            refusal(SettingsRefusal::ContestInForce, None)
        );
    }
    let r = judge(&running, &shack, STATION_UI, use_shipped);
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, None)
    );
    let r = judge(&after, &Shack::default(), UI, replace);
    assert_eq!(
        r.unwrap_err(),
        refusal(SettingsRefusal::InvalidSettings, Some("contests"))
    );
    let mine = vec![crate::contest::contest_table().remove(1)];
    let replace = SettingsRequest::ReplaceContestFile(ReplaceContestFile { contests: mine });
    let only = judge(&after, &Shack::default(), UI, replace).unwrap();
    assert_eq!(only.values.contests.len(), 1);
    assert_eq!(only.contest_keys.len(), 1);
}
