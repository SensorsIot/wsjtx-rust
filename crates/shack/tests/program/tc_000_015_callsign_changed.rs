//! TC-000-015 'A station worked under one callsign of the shack' (FR-039), on the assembled program
//! with the TestFakes of the radio, the band and the clock (`common::program`).
//!
//! The QSO with OTHER stands in the log file of CALLSIGN before the start, and OTHER's CQ comes from
//! the TestFake of the band. The program is one over all its runs of the shack, so the record of the
//! radio is read across them; what is shown starts anew with each run and is read at its end.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use wsjt_rust_ranking::WorkedBeforeResult::{self, NotWorked, WorkedThisBandAndOperatingMode};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::UiChange;
use wsjt_rust_ui::{StationItem, StationValue, StationValueName};

use super::tc_000_001_ft4_simulator::{adif_mode, adif_records, field};
use super::tc_005_015_taking_over::callsign_log;
use crate::common::program::{
    is_key, log_file, log_file_of, RadioSetup, Start, TestProgram, CALLSIGN, NEW_CALLSIGN, OTHER,
    PERIOD_MS,
};
use crate::common::TestFolder;

/// The log file of CALLSIGN with one QSO, with OTHER on 20 m in FT8.
fn log_with_the_qso() -> String {
    let text = String::from_utf8(callsign_log()).expect("a text");
    let text = text.replace("Q0SHK", CALLSIGN).replace("Q7ABC", OTHER);
    let records = adif_records(&text);
    assert_eq!(records.len(), 1, "one QSO: {text}");
    let of = |name| field(&records[0], name);
    assert_eq!(of("station_callsign"), Some(CALLSIGN));
    assert_eq!((of("call"), of("band")), (Some(OTHER), Some("20m")));
    assert_eq!(adif_mode(&records[0]).as_deref(), Some("FT8"));
    text
}

/// The calls of the records in a log file, which is there.
#[track_caller]
fn calls_in(log: &Path) -> Vec<String> {
    let text = fs::read_to_string(log);
    let text = text.unwrap_or_else(|e| panic!("{}: {e}", log.display()));
    let records = adif_records(&text);
    let calls = records.iter().map(|r| field(r, "call").expect("a call"));
    calls.map(str::to_owned).collect()
}

/// The program active under CALLSIGN, whose log holds the QSO with OTHER.
fn active_with_the_qso(folder: &TestFolder) -> TestProgram {
    let start = Start::in_folder(folder, RadioSetup::Cat).with_settings();
    fs::write(log_file(&start.data_directory), log_with_the_qso()).expect("the log of the test");
    TestProgram::start_active(&start)
}

/// OTHER calls CQ, and the callsignStanding of that message as this run of the shack ranks it.
#[track_caller]
fn standing_of_other(program: &TestProgram) -> WorkedBeforeResult {
    let cq = program.hears_cq(A);
    let shown = program.shown();
    let standing = shown.iter().find_map(|change| match &**change {
        UiChange::StationItem(A, sourced) => match &sourced.item {
            StationItem::RankedMessage(ranked)
                if sourced.source.unwrap_or(0) == cq.source
                    && ranked.decoded_message.message_number == cq.message_number =>
            {
                Some(ranked.callsign_standing)
            }
            _ => None,
        },
        _ => None,
    });
    let standing = standing.expect("the ranked CQ");
    standing.expect("a standing of the ranked CQ")
}

/// Auto, Tune and onAir were shown in this run of the shack, and never on.
#[track_caller]
fn never_on(program: &TestProgram) {
    for (name, off) in [
        (StationValueName::AutoOn, StationValue::AutoOn(false)),
        (StationValueName::TuneOn, StationValue::TuneOn(false)),
        (StationValueName::OnAir, StationValue::OnAir(false)),
    ] {
        let values = program.station_values(A, name);
        assert!(!values.is_empty(), "{name:?} shown");
        assert!(values.iter().all(|v| *v == off), "{name:?}: {values:?}");
    }
}

/// The operator gives the shack this callsign, and it starts again, its station active. The run
/// before is judged once it has ended, with all it has shown.
#[track_caller]
fn starts_again_as(program: &mut TestProgram, callsign: &str) {
    program.stops_between_two_runs(callsign);
    never_on(program);
    program.restart_gate.release();
    program.runs_again();
    program.wait_in_service();
    program.wait_stations_active();
    assert_eq!(program.callsign().as_deref(), Some(callsign));
}

/// The close, after two more periods, in which a station's own transmission would begin: nothing was
/// keyed since `from`, and the log of CALLSIGN holds its one QSO.
#[track_caller]
fn closes_without_a_transmission(program: &mut TestProgram, from: usize) {
    program.run(2 * PERIOD_MS);
    assert_eq!(program.close(), ExitCode::SUCCESS);
    never_on(program);
    let keyed = program.record.first_from(from, is_key);
    assert_eq!(keyed, None, "nothing keyed: {:?}", program.record.all());
    let kept = calls_in(&log_file(&program.data_directory));
    assert_eq!(kept, [OTHER], "the QSO of the first callsign");
}

// Factor: base
// Proves: TC-000-015-P
#[test]
fn a_station_worked_under_the_callsign_before_is_not_worked_under_the_new_one() {
    let folder = TestFolder::new();
    let mut program = active_with_the_qso(&folder);
    assert_eq!(standing_of_other(&program), WorkedThisBandAndOperatingMode);
    let new_log = log_file_of(&program.data_directory, NEW_CALLSIGN);
    assert!(!new_log.exists(), "a callsign without a log file");

    let from = program.record.len();
    starts_again_as(&mut program, NEW_CALLSIGN);
    assert!(calls_in(&new_log).is_empty(), "its log, without a record");
    assert_eq!(standing_of_other(&program), NotWorked);

    closes_without_a_transmission(&mut program, from);
    assert!(calls_in(&new_log).is_empty(), "still without a record");
}

// Factor: callsignNow=changedBack
// Proves: TC-000-015-P
#[test]
fn a_station_worked_under_the_first_callsign_is_worked_again_under_it_after_the_change_back() {
    let folder = TestFolder::new();
    let mut program = active_with_the_qso(&folder);
    assert_eq!(standing_of_other(&program), WorkedThisBandAndOperatingMode);

    let from = program.record.len();
    starts_again_as(&mut program, NEW_CALLSIGN);
    program.run(2 * PERIOD_MS);
    starts_again_as(&mut program, CALLSIGN);
    assert_eq!(standing_of_other(&program), WorkedThisBandAndOperatingMode);

    closes_without_a_transmission(&mut program, from);
}
