//! TC-000-013 'The logged QSOs uploaded to LoTW at the shack's end' (FR-037), its run twoLogs, on
//! the assembled program: a QSO under each of two callsigns, the shack started again between them,
//! and the TQSL simulator of the shack log run by the PC in place of TQSL. The radio and the clock
//! are TestFakes ('common::program').
//!
//! Safety: tqslPath names a copy of the simulator in the test's own folder, and no other program is
//! run; each station location is named WSJT-RUST-TEST.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::atomic::Ordering;

use wsjt_rust_settings::SettingChange;
use wsjt_rust_settings::StationLetter::A;

use super::tc_000_001_ft4_simulator::{adif_records, field};
use crate::common::program::{
    log_file_of, station_locations, taken, Happened, RadioSetup, Start, TestProgram, CALLSIGN,
    NEW_CALLSIGN, OTHER,
};
use crate::common::TestFolder;

/// The TQSL simulator, built, as tqsl.exe in a folder of the test; it signs every QSO and takes
/// each upload.
fn tqsl_simulator(folder: &TestFolder) -> PathBuf {
    let mut build = Command::new(env!("CARGO"));
    build.args(["build", "--locked", "-p", "wsjt-rust-shacklog"]);
    build.args(["--bin", "tqsl-simulator"]);
    let built = build.current_dir(env!("CARGO_MANIFEST_DIR")).status();
    assert!(
        built.as_ref().is_ok_and(|status| status.success()),
        "inconclusive: the TQSL simulator cannot be built: {built:?}"
    );
    // Beside the folder `deps` this test program stands in.
    let own = std::env::current_exe().expect("this test program");
    let target = own.parent().and_then(|deps| deps.parent());
    let simulator = target.expect("cargo's folder").join("tqsl-simulator.exe");
    let own_folder = folder.join("tqsl");
    fs::create_dir(&own_folder).expect("the simulator's folder");
    let program = own_folder.join("tqsl.exe");
    fs::copy(&simulator, &program).unwrap_or_else(|e| {
        panic!("inconclusive: the TQSL simulator cannot be copied from {simulator:?}: {e}")
    });
    fs::write(own_folder.join("tqsl-simulator-control.txt"), "").expect("the control file");
    program
}

/// The argument after `name`.
fn argument<'a>(arguments: &'a [String], name: &str) -> Option<&'a str> {
    let at = arguments.iter().position(|a| a == name)?;
    arguments.get(at + 1).map(String::as_str)
}

// Proves: TC-000-013-P
// Factor: uploadEnd=twoLogs
#[test]
#[ignore = "builds and runs the TQSL simulator; runs in the suite shack-simulator"]
fn the_qsos_of_two_callsigns_go_in_two_uploads_each_signed_for_its_callsign() {
    const FIRST: &str = "WSJT-RUST-TEST first";
    const SECOND: &str = "WSJT-RUST-TEST second";
    let folder = TestFolder::new();
    let simulator = tqsl_simulator(&folder);
    let mut program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    program.tqsl.simulator.store(true, Ordering::SeqCst);
    program.qso_completed(A);
    program.callsign_changed(NEW_CALLSIGN);
    program.wait_in_service();
    program.wait_stations_active();
    program.qso_completed(A);
    let started = program.record.count(|h| *h == Happened::TqslStarted);
    assert_eq!(started, 0, "no upload without a station location");
    let answer = program.save(vec![
        SettingChange::TqslPath(Some(simulator.to_string_lossy().into_owned())),
        station_locations(&[(CALLSIGN, FIRST), (NEW_CALLSIGN, SECOND)]),
    ]);
    assert!(taken(&answer), "{answer:?}");
    assert_eq!(program.close(), ExitCode::SUCCESS);

    let runs = program.tqsl.runs.lock().expect("the runs").clone();
    assert_eq!(runs.len(), 4, "two uploads of two runs each: {runs:?}");
    // One upload after the other, in the order of the callsigns.
    let uploads = [(CALLSIGN, FIRST), (NEW_CALLSIGN, SECOND)];
    for (runs, (callsign, location)) in runs.chunks(2).zip(uploads) {
        let uploading = runs
            .iter()
            .map(|run| run.arguments.iter().any(|a| a == "-u"));
        assert_eq!(
            uploading.collect::<Vec<_>>(),
            [false, true],
            "signed, then uploaded: {runs:?}"
        );
        for run in runs {
            assert_eq!(argument(&run.arguments, "-c"), Some(callsign));
            assert_eq!(argument(&run.arguments, "-l"), Some(location));
            let given = adif_records(&run.file);
            assert_eq!(given.len(), 1, "its QSO alone: {}", run.file);
            assert_eq!(field(&given[0], "call"), Some(OTHER));
            assert_eq!(field(&given[0], "station_callsign"), Some(callsign));
        }

        let log = log_file_of(&program.data_directory, callsign);
        let kept = adif_records(&fs::read_to_string(&log).expect("its log"));
        assert_eq!(kept.len(), 1, "{callsign}: {kept:?}");
        assert_eq!(field(&kept[0], "lotw_qsl_sent"), Some("Y"), "{callsign}");
    }
}
