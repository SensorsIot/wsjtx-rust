//! TC-000-015 'A station worked under one callsign of the shack' (FR-039), on the assembled program
//! with the IC-7300 simulator over CAT and the FT-8 Band Simulator (the frame in `simulators`).
//!
//! The band simulator's stations work each other and answer K1ABC alone, the shack's callsign of
//! the QSO; under the other callsign the shack only listens. The station worked is judged in the
//! first message it sends after the restart; where it sends none in time the run is inconclusive.

use wsjt_rust_ranking::WorkedBeforeResult;
use wsjt_rust_settings::OperatingMode::Ft8;

use super::tc_000_001_ft4_simulator::{adif_records, field};
use crate::common::program::{log_file, log_file_of, CALLSIGN, NEW_CALLSIGN};
use crate::simulators::OnSimulators;

/// The calls of the records in a log file, which is there.
#[track_caller]
fn calls_in(log: &std::path::Path) -> Vec<String> {
    let text = std::fs::read_to_string(log);
    let text = text.unwrap_or_else(|e| panic!("{}: {e}", log.display()));
    let records = adif_records(&text);
    let calls = records.iter().filter_map(|r| field(r, "call"));
    calls.map(str::to_ascii_uppercase).collect()
}

/// The base run: callsignNow changed.
// Proves: TC-000-015-P
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator; runs in the suite shack-simulator"]
fn a_station_worked_under_the_callsign_before_is_not_worked_under_the_new_one() {
    let mut run = OnSimulators::start(Ft8);
    let call = run.qso();
    let new_log = log_file_of(&run.data_directory, NEW_CALLSIGN);
    assert!(!new_log.exists(), "a callsign without a log file");
    let from = run.callsign_changed(NEW_CALLSIGN);
    assert!(calls_in(&new_log).is_empty(), "its log, without a record");
    assert_eq!(run.standing_of(&call), WorkedBeforeResult::NotWorked);
    run.nothing_transmitted_since(from);
    let run = run.close_after(call);
    let kept = calls_in(&log_file(&run.data_directory));
    assert_eq!(kept, [&*run.call], "the QSO of the callsign before");
    assert!(calls_in(&new_log).is_empty());
}

// Proves: TC-000-015-P
// Factor: callsignNow=changedBack
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator; runs in the suite shack-simulator"]
fn a_station_worked_under_the_first_callsign_is_worked_again_under_it_after_the_change_back() {
    let mut run = OnSimulators::start(Ft8);
    let call = run.qso();
    let from = run.callsign_changed(NEW_CALLSIGN);
    let _ = run.callsign_changed(CALLSIGN);
    let worked = WorkedBeforeResult::WorkedThisBandAndOperatingMode;
    assert_eq!(run.standing_of(&call), worked);
    run.nothing_transmitted_since(from);
    let run = run.close_after(call);
    let kept = calls_in(&log_file(&run.data_directory));
    assert_eq!(kept, [&*run.call], "no QSO lost");
}
