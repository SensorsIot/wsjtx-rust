//! TC-005-006 'Changes while what uses them runs' ('CL-119-09'), on the assembled program.
//!
//! The runs at another station use the stand-in FlexRadio with two slices ('flex-waits').

use wstx_radiocontroller::BandRefusal;
use wstx_settings::StationLetter::{self, A, B};
use wstx_settings::{
    CreateEntry, DeleteEntry, ListAudioEndpoints, OperatingMode, ReplaceContestFile, SettingChange,
    SettingsCollection, SettingsRefusal, UpdateMostWanted, WantedEntry, WhatRuns,
};
use wstx_shack::ShackThread;
use wstx_shacklog::ExportLog;
use wstx_ui::{ActAnswer, AnswerItem, OperatingModeRefused, ShackAct, StationValue};
use wstx_ui::{EmergencyHaltRequest, StationValueName};

use crate::common::program::{settings_refused, taken, RadioSetup, Start, TestProgram, PERIOD_MS};
use crate::common::{TestFolder, T0};

fn active(folder: &TestFolder, radio: RadioSetup) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, radio))
}

/// What runs at the station, brought about.
fn runs(program: &TestProgram, letter: StationLetter, what: WhatRuns) {
    match what {
        WhatRuns::Auto => {
            assert!(taken(&program.set_auto(letter, true)));
            program.run_until("Auto on", |p| p.auto_on(letter));
        }
        WhatRuns::Qso => program.calls_cq(letter),
        WhatRuns::Transmission => {
            // The QSO is halted on the air: its transmission alone runs on to the period's end.
            program.calls_cq_on_air(letter);
            assert!(taken(&program.halt_qso(letter)));
            program.run_until("the QSO ended", |p| p.message_to_send(letter).is_none());
            assert!(program.on_air(letter), "the transmission runs on");
        }
        WhatRuns::Tune => {
            assert!(taken(&program.tune(letter, true)));
            program.run_until("the Tune on", |p| p.tune_on(letter));
        }
        WhatRuns::Selection => unreachable!("a strategy is selected by its own run"),
    }
}

#[track_caller]
fn mode_refused_by(answer: &ActAnswer, what_runs: WhatRuns) {
    let refused = OperatingModeRefused { what_runs };
    let expected = ActAnswer::Item(Box::new(AnswerItem::OperatingModeRefused(refused)));
    assert_eq!(answer, &expected);
}

#[track_caller]
fn settings_refused_by(answer: &ActAnswer, what_runs: Option<WhatRuns>) {
    let refused = settings_refused(answer).unwrap_or_else(|| panic!("refused: {answer:?}"));
    assert_eq!(refused.reason, SettingsRefusal::InUse);
    assert_eq!(refused.what_runs, what_runs);
}

// --- A station's own value, refused by what runs at the station.

fn station_value_refused(what: WhatRuns) {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    runs(&program, A, what);
    let answer = program.set_mode(A, OperatingMode::Ft4);
    mode_refused_by(&answer, what);
    program.run(500);
    assert_eq!(
        program.operating_mode(A),
        Some(OperatingMode::Ft8),
        "unchanged"
    );
    if what == WhatRuns::Transmission {
        assert!(program.on_air(A), "the transmission runs on");
    }
}

// Proves: TC-005-006-N
// Factor: requestKind=changes
// Factor: valueKind=stationValue
// Factor: whatRuns=auto
#[test]
fn auto_on_refuses_another_operating_mode() {
    station_value_refused(WhatRuns::Auto);
}

// Proves: TC-005-006-N
// Factor: whatRuns=qso
#[test]
fn a_qso_refuses_another_operating_mode() {
    station_value_refused(WhatRuns::Qso);
}

// Proves: TC-005-006-N
// Factor: whatRuns=transmission
#[test]
fn a_transmission_refuses_another_operating_mode_and_runs_on() {
    station_value_refused(WhatRuns::Transmission);
}

// Proves: TC-005-006-N
// Factor: whatRuns=tune
#[test]
fn a_tune_refuses_another_operating_mode() {
    station_value_refused(WhatRuns::Tune);
}

// Proves: TC-005-006-N
// Factor: valueKind=stationBand
#[test]
fn auto_on_refuses_another_band() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    runs(&program, A, WhatRuns::Auto);
    let answer = program.choose_band(A, "40m");
    assert_eq!(answer, ActAnswer::Given, "a refusal shown as a value");
    program.run_until("the band refused", |p| {
        p.station_value(A, StationValueName::BandRefusal)
            == Some(StationValue::BandRefusal(Some(BandRefusal::AutoOn)))
    });
    assert_eq!(program.band_of(A).as_deref(), Some("20m"), "unchanged");
}

// Proves: TC-005-006-N
// Factor: valueKind=sharedValue
#[test]
fn auto_on_at_a_station_refuses_another_callsign() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    runs(&program, A, WhatRuns::Auto);
    let answer = program.save(vec![SettingChange::Callsign("K2ABC".into())]);
    settings_refused_by(&answer, Some(WhatRuns::Auto));
}

// Proves: TC-005-006-N
// Factor: valueKind=selectedStrategy
// Factor: whatRuns=selection
#[test]
fn a_selected_strategy_is_not_deleted() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.create_strategy("Mine");
    assert!(taken(&program.select_strategy(A, "Mine")));
    program.run_until("Mine selected", |p| {
        p.selected_strategy(A).as_deref() == Some("Mine")
    });
    let delete = DeleteEntry {
        collection: SettingsCollection::OperatingStrategies,
        expected_revision: program.strategies_revision(),
        key: "Mine".into(),
    };
    let answer = program.shack_act(ShackAct::DeleteEntry(delete));
    settings_refused_by(&answer, Some(WhatRuns::Selection));
    assert!(program.strategies().iter().any(|s| s.name == "Mine"));
}

// Proves: TC-005-006-N
// Factor: valueKind=contestFile
// Factor: whatRuns=contest
#[test]
fn a_selected_contest_keeps_its_contest_file() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let contests = program.contests();
    assert!(taken(
        &program.select_contest(A, Some(contests[0].id.clone()))
    ));
    program.run_until("the contest selected", |p| p.selected_contest().is_some());
    let replace = ReplaceContestFile {
        contests: contests[..1].to_vec(),
    };
    let answer = program.shack_act(ShackAct::ReplaceContestFile(replace));
    let refused = settings_refused(&answer).unwrap_or_else(|| panic!("refused: {answer:?}"));
    assert_eq!(refused.reason, SettingsRefusal::ContestInForce);
    assert_eq!(program.contests(), contests, "the contest file unchanged");
}

// Proves: TC-005-006-N
// Factor: valueKind=selectedContest
// Factor: runsAt=otherStationOnly
#[test]
fn auto_on_at_another_station_refuses_a_contest() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    runs(&program, B, WhatRuns::Auto);
    let contest = program.contests().remove(0);
    let answer = program.select_contest(A, Some(contest.id));
    settings_refused_by(&answer, Some(WhatRuns::Auto));
    assert_eq!(program.selected_contest(), None);
}

/// A radio setting asked for at A while `what` runs at B alone.
fn radio_setting_refused(what: WhatRuns) {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    // A tune is on the air (onAir) from its approval on, and a transmission on the air comes
    // before a tune in WhatRuns ('CL-005-02'): tune alone runs from the SetTune taken until the
    // approval. The radio thread is held, so that the approval waits while the change is asked.
    if what == WhatRuns::Tune {
        program.pace.hold(ShackThread::Radio);
    }
    runs(&program, B, what);
    let change = SettingChange::FlexRadioAddress(Some("192.168.1.20".into()));
    let answer = program.save(vec![change]);
    if what == WhatRuns::Tune {
        assert!(!program.on_air(B), "the tune not approved yet");
        program.pace.release(ShackThread::Radio);
    }
    settings_refused_by(&answer, Some(what));
    if what == WhatRuns::Transmission {
        assert!(program.on_air(B), "the transmission runs on");
    }
    assert!(
        program.slice_live(A) && program.slice_live(B),
        "no new connection"
    );
}

// Proves: TC-005-006-N
// Factor: valueKind=radioSetting
// Factor: runsAt=otherStationOnly
// Factor: whatRuns=auto
#[test]
fn auto_at_another_station_refuses_a_radio_setting() {
    radio_setting_refused(WhatRuns::Auto);
}

// Proves: TC-005-006-N
// Factor: valueKind=radioSetting
// Factor: runsAt=otherStationOnly
// Factor: whatRuns=qso
#[test]
fn a_qso_at_another_station_refuses_a_radio_setting() {
    radio_setting_refused(WhatRuns::Qso);
}

// Proves: TC-005-006-N
// Factor: valueKind=radioSetting
// Factor: runsAt=otherStationOnly
// Factor: whatRuns=transmission
#[test]
fn a_transmission_at_another_station_refuses_a_radio_setting() {
    radio_setting_refused(WhatRuns::Transmission);
}

// Proves: TC-005-006-N
// Factor: valueKind=radioSetting
// Factor: runsAt=otherStationOnly
// Factor: whatRuns=tune
#[test]
fn a_tune_at_another_station_refuses_a_radio_setting() {
    radio_setting_refused(WhatRuns::Tune);
}

// Proves: TC-005-006-P
// Factor: runsAt=otherStationOnly
#[test]
fn auto_at_another_station_leaves_a_stations_own_value_free() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    runs(&program, B, WhatRuns::Auto);
    assert!(taken(&program.set_mode(A, OperatingMode::Ft4)));
    program.run_until("A in FT4", |p| {
        p.operating_mode(A) == Some(OperatingMode::Ft4)
    });
}

// --- What always passes, with Auto on at the station.

fn with_auto_on(radio: RadioSetup) -> (TestFolder, TestProgram) {
    let folder = TestFolder::new();
    let program = active(&folder, radio);
    runs(&program, A, WhatRuns::Auto);
    (folder, program)
}

// Proves: TC-005-006-P
// Factor: requestKind=halts
#[test]
fn halts_pass_while_auto_is_on() {
    let (_folder, program) = with_auto_on(RadioSetup::Cat);
    assert_eq!(program.halt_qso(A), ActAnswer::Given);
    assert_eq!(program.tune(A, false), ActAnswer::Given);
    let halt = wstx_ui::StationAct::EmergencyHaltRequest(EmergencyHaltRequest);
    assert_eq!(program.station_act(A, halt), ActAnswer::Given);
    assert_eq!(program.set_auto(A, false), ActAnswer::Given);
}

// Proves: TC-005-006-P
// Factor: requestKind=reads
#[test]
fn reads_pass_while_auto_is_on() {
    let (_folder, program) = with_auto_on(RadioSetup::Cat);
    let answer = program.shack_act(ShackAct::ListAudioEndpoints(ListAudioEndpoints));
    assert!(settings_refused(&answer).is_none(), "{answer:?}");
    assert!(!program.uis.radio_list().is_empty());
}

// Proves: TC-005-006-P
// Factor: requestKind=exports
#[test]
fn exports_pass_while_auto_is_on() {
    let (_folder, program) = with_auto_on(RadioSetup::Cat);
    let answer = program.shack_act(ShackAct::ExportLog(ExportLog));
    assert!(
        matches!(&answer, ActAnswer::Item(item) if matches!(**item, AnswerItem::AdifFile(_))),
        "{answer:?}"
    );
}

// Proves: TC-005-006-P
// Factor: requestKind=partOwnRequest
#[test]
fn autos_own_starts_pass_while_auto_is_on() {
    let (_folder, program) = with_auto_on(RadioSetup::Cat);
    program.hears_cq(A);
    program.run_until("Auto's start taken", |p| p.message_to_send(A).is_some());
}

// Proves: TC-005-006-P
// Factor: valueKind=settingsDirectory
#[test]
fn the_settings_directory_passes_while_auto_is_on() {
    let (folder, program) = with_auto_on(RadioSetup::Cat);
    let directory = folder.join("settings");
    std::fs::create_dir_all(&directory).expect("a directory");
    let change = SettingChange::SettingsDirectory(Some(directory.display().to_string()));
    let answer = program.save(vec![change]);
    assert!(taken(&answer), "{answer:?}");
}

// Proves: TC-005-006-P
// Factor: valueKind=alwaysPasses
#[test]
fn the_wanted_list_and_the_downloads_pass_while_auto_is_on() {
    let (_folder, program) = with_auto_on(RadioSetup::Cat);
    let create = CreateEntry {
        collection: SettingsCollection::WantedList,
        // The operator's request carries the revision of its collection ('CL-005-07').
        expected_revision: program.wanted_list_revision(),
        operating_strategy: None,
        wanted: Some(WantedEntry {
            pattern: "W9XYZ".into(),
            added_utc_ms: T0,
        }),
        frequency: None,
    };
    let answer = program.shack_act(ShackAct::CreateEntry(Box::new(create)));
    assert!(taken(&answer), "{answer:?}");
    let answer = program.shack_act(ShackAct::UpdateMostWanted(UpdateMostWanted));
    assert!(
        settings_refused(&answer).is_none(),
        "not refused: {answer:?}"
    );
    program.run(PERIOD_MS);
    assert!(program.auto_on(A), "Auto runs on");
}
