//! TC-005-006 'Changes while what uses them runs' ('CL-119-09'), on the assembled program.
//!
//! The runs at another station use the stand-in FlexRadio with two slices ('flex-waits').

use std::sync::mpsc;
use std::thread;

use wsjt_rust_radiocontroller::BandRefusal;
use wsjt_rust_settings::StationLetter::{self, A, B};
use wsjt_rust_settings::{
    CreateEntry, DeleteEntry, ListAudioEndpoints, OperatingMode, ReplaceContestFile, SettingChange,
    SettingsCollection, SettingsRefusal, UpdateMostWanted, WantedEntry, WhatRuns,
};
use wsjt_rust_shack::{ShackThread, UiAct};
use wsjt_rust_shacklog::{ExportLog, LogImport};
use wsjt_rust_transmit::SetTune;
use wsjt_rust_ui::{
    ActAnswer, AnswerItem, OperatingModeRefused, ShackAct, StationAct, StationValue,
};
use wsjt_rust_ui::{EmergencyHaltRequest, StationValueName};

use crate::common::json::Json;
use crate::common::mcp::{as_agent_answer, tool_result, Rpc, Version};
use crate::common::program::{
    settings_refused, taken, wait_answer, Happened, RadioSetup, Start, TestProgram, PERIOD_MS,
};
use crate::common::{web, TestFolder, T0};

use super::tc_005_015_taking_over::calls;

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

/// An agent gives the act to A through its tool, over the program's listener, the clock going on
/// meanwhile. Its answer is v alone.
#[track_caller]
fn agent_is_answered_by_v_alone(program: &TestProgram, act: &str, body: &str) {
    let origin = program.program().origin().expect("the origin");
    let address = origin.trim_start_matches("http://").to_owned();
    let request = Rpc::act(Some(A), act, body, Version::Modern).request(None);
    let (give, take) = mpsc::channel();
    thread::spawn(move || {
        let _ = give.send(web::ask(&address, &request));
    });
    let answer = wait_answer(program, &take);
    let (mut result, is_error) = tool_result(&as_agent_answer(&answer));
    assert!(!is_error, "{act}: {result:?}");
    let of_the_act = result.at(&["result"]).clone();
    assert_eq!(of_the_act, Json::read(r#"{"v":1}"#), "{act}: {result:?}");
}

/// The Rx offset and the Tx offset among the values of A.
#[track_caller]
fn offsets(program: &TestProgram) -> (i64, f64) {
    let rx = program.station_value(A, StationValueName::RxOffset);
    let tx = program.station_value(A, StationValueName::TxOffset);
    match (rx, tx) {
        (Some(StationValue::RxOffset(rx)), Some(StationValue::TxOffset(tx))) => (rx, tx),
        other => panic!("both offsets given: {other:?}"),
    }
}

fn free_slots_there(program: &TestProgram) -> bool {
    matches!(
        program.station_value(A, StationValueName::FreeSlotStatus),
        Some(StationValue::FreeSlotStatus(Some(status))) if !status.slots.is_empty()
    )
}

/// The refusal of the waterfall's requests is told by no item. The same requests with Auto off, at
/// the end, change the offsets: with Auto on it was Auto alone that kept them.
// Proves: TC-005-006-N
// Factor: requestKind=changes, valueKind=stationValue, whatRuns=auto; an agent's request for an Rx
// offset, a Tx offset and a free slot, from the requirement
#[test]
fn auto_on_ignores_an_agents_offsets_and_its_free_slot_and_answers_by_v_alone() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    // Two periods after the first free slots a period of each parity has counted ('CL-065-01').
    program.run_until("the first free slots", free_slots_there);
    program.to_next_period();
    program.to_next_period();
    runs(&program, A, WhatRuns::Auto);
    let before = offsets(&program);
    let (rx, tx) = (before.0 + 300, before.1 + 500.0);
    let set_rx = format!(r#"{{"v":1,"frequency":{rx}}}"#);
    let set_tx = format!(r#"{{"v":1,"frequency":{tx}}}"#);

    let requests = [
        ("set_rx_offset", set_rx.as_str()),
        ("set_tx_offset", set_tx.as_str()),
        ("move_to_free_slot", r#"{"v":1}"#),
    ];
    for (act, body) in requests {
        program.run_until("free slots", free_slots_there);
        agent_is_answered_by_v_alone(&program, act, body);
        program.run(1000);
        assert_eq!(offsets(&program), before, "{act} changes nothing");
        assert!(program.auto_on(A), "{act}: Auto runs on");
    }

    assert!(taken(&program.set_auto(A, false)));
    program.run_until("Auto off", |p| !p.auto_on(A));
    agent_is_answered_by_v_alone(&program, "set_rx_offset", &set_rx);
    program.run_until("the Rx offset asked for", |p| offsets(p) == (rx, before.1));
    agent_is_answered_by_v_alone(&program, "set_tx_offset", &set_tx);
    program.run_until("the Tx offset asked for", |p| offsets(p) == (rx, tx));
    program.run_until("free slots", free_slots_there);
    agent_is_answered_by_v_alone(&program, "move_to_free_slot", r#"{"v":1}"#);
    program.run_until("the Tx offset moved", |p| offsets(p).1 != tx);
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

/// A Tune at the station that transmit has taken (tuneOn) and that waits for transmitAllowed: the
/// station's thread is held after the round in which it hands the SetTune on, so its life cannot
/// go to transmit, and transmit asks the transmitter twin for nothing yet ('CL-119-09'). The
/// stand-in FlexRadio cannot be keyed ('CL-009-12'), so a Tune that went on to its check would end
/// at once (cannotKey); this one keys nothing and refuses no band, as a Tune waiting so does.
/// Returns with the thread held; the test releases it.
fn tune_waiting_for_transmit_allowed(program: &TestProgram, letter: StationLetter) {
    let station = ShackThread::Station(letter);
    program.pace.hold(station);
    program.pace.wait_held(station);
    let set_tune = StationAct::SetTune(SetTune {
        enabled: true,
        tx_offset_hz: None,
    });
    let answered = program.act_later(UiAct::Station(letter, set_tune));
    program.pace.let_one_round(station);
    // The radio thread, which runs transmit, begins a round after the SetTune was handed on, and
    // a second one once that round has taken it.
    let radio = program.pace.rounds(ShackThread::Radio);
    program.run_until("transmit's round after the SetTune", |p| {
        p.pace.rounds(ShackThread::Radio) >= radio + 2
    });
    drop(answered);
}

/// A radio setting asked for at A while `what` runs at B alone.
fn radio_setting_refused(what: WhatRuns) {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    match what {
        WhatRuns::Tune => tune_waiting_for_transmit_allowed(&program, B),
        _ => runs(&program, B, what),
    }
    let from = program.record.len();
    let change = SettingChange::FlexRadioAddress(Some("192.168.1.20".into()));
    let answer = program.save(vec![change]);
    if what == WhatRuns::Tune {
        assert!(!program.keyed(), "the Tune keys nothing yet");
        program.pace.release(ShackThread::Station(B));
    }
    settings_refused_by(&answer, Some(what));
    program.run(500);
    let closed = program
        .record
        .first_from(from, |h| *h == Happened::FlexClose);
    assert_eq!(closed, None, "the link not made anew");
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
// Factor: runsAt=thisStation
// Factor: whatRuns=transmission
#[test]
fn a_transmission_at_the_only_station_over_cat_refuses_a_radio_setting() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    runs(&program, A, WhatRuns::Transmission);
    let answer = program.save(vec![SettingChange::Radio(None)]);
    settings_refused_by(&answer, Some(WhatRuns::Transmission));
    program.run(500);
    assert!(program.on_air(A), "the transmission runs on");
    assert!(program.keyed(), "the radio stays keyed");
    assert!(program.slice_live(A), "the radio stays named");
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
    let halt = wsjt_rust_ui::StationAct::EmergencyHaltRequest(EmergencyHaltRequest);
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

// Proves: TC-005-006-P
// Factor: valueKind=alwaysPasses, whatRuns=auto
#[test]
fn a_log_import_passes_while_auto_is_on_and_auto_stays_on() {
    let (_folder, program) = with_auto_on(RadioSetup::Cat);
    assert!(calls(&program).is_empty(), "no QSO before the import");
    let file = b"<eoh>\n\
        <call:6>DL1XYZ <qso_date:8>20261214 <time_on:6>121000 <mode:3>FT8 <band:3>20m <eor>\n\
        <call:6>JA3DEF <qso_date:8>20261214 <time_on:6>122000 <mode:3>FT8 <band:3>20m <eor>\n";
    let import = LogImport {
        file: file.to_vec(),
    };
    let answer = program.shack_act(ShackAct::LogImport(import.clone()));
    let result = match &answer {
        ActAnswer::Item(item) => match &**item {
            AnswerItem::ImportResult(result) => result,
            other => panic!("an ImportResult: {other:?}"),
        },
        other => panic!("an ImportResult: {other:?}"),
    };
    assert_eq!(result.log_import, import, "the request answered");
    assert_eq!((result.added, result.present), (2, 0));
    assert_eq!(calls(&program), ["DL1XYZ", "JA3DEF"]);
    program.run(PERIOD_MS);
    assert!(program.auto_on(A), "Auto stays on");
}
