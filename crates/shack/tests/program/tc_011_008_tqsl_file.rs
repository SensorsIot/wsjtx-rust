//! TC-011-008 'The records uploaded to LoTW or kept not yet sent' ('CL-010-33'), its rule of the
//! place of the files for TQSL and of the signed file, on the assembled program: which folder it is
//! only the program says. What the upload does stands with the shack log's tests. TQSL is the
//! TestFake 'TestTqsl'.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use wsjt_rust_settings::StationLetter::A;

use super::tc_000_001_ft4_simulator::{adif_records, field};
use crate::common::program::{
    log_file_of, station_locations, taken, Happened, RadioSetup, Start, TestProgram, CALLSIGN,
};
use crate::common::TestFolder;

/// The temporary folder of the user as Windows names it, asked by the environment, which Windows
/// reads in this order.
fn temporary_folder() -> PathBuf {
    let named = std::env::var_os("TMP").or_else(|| std::env::var_os("TEMP"));
    let folder = named.expect("inconclusive: no TMP and no TEMP");
    whole(Path::new(&folder))
}

/// The path with each name in full, as two short forms of one folder may differ.
fn whole(folder: &Path) -> PathBuf {
    folder.canonicalize().expect("a folder that is there")
}

// Proves: TC-011-008-E
#[test]
fn the_files_of_an_upload_stand_in_the_users_temporary_folder_and_go_at_the_end() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut program = TestProgram::start_active(&start);
    let answer = program.save(vec![station_locations(&[(CALLSIGN, "Home")])]);
    assert!(taken(&answer), "{answer:?}");
    program.qso_completed(A);
    let _closing = program.confirm_closing();
    program.run_until("the upload begun", |p| {
        p.record.first(|h| *h == Happened::TqslStarted).is_some()
    });
    let given = program.tqsl.given.lock().expect("the files given").clone();
    let [file] = &given[..] else {
        panic!("one run so far: {given:?}");
    };
    assert!(file.is_file(), "written: {}", file.display());
    program.tqsl.ends.store(true, Ordering::SeqCst);
    program.run_to_end();

    let log = log_file_of(&program.data_directory, CALLSIGN);
    let kept = adif_records(&fs::read_to_string(&log).expect("the log"));
    let sent = kept.iter().map(|r| field(r, "lotw_qsl_sent"));
    assert_eq!(sent.collect::<Vec<_>>(), [Some("Y")], "uploaded: {kept:?}");
    let given = program.tqsl.given.lock().expect("the files given").clone();
    let signed = program.tqsl.signed.lock().expect("the signed files");
    assert_eq!((given.len(), signed.len()), (2, 1), "signed, then uploaded");
    for file in given.iter().chain(signed.iter()) {
        let folder = whole(file.parent().expect("its folder"));
        assert_eq!(folder, temporary_folder(), "{}", file.display());
        assert!(!file.exists(), "removed at the end: {}", file.display());
    }
}
