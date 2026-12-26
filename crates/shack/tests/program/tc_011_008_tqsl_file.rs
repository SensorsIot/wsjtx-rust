//! TC-011-008 'The records uploaded to LoTW or kept not yet sent' ('CL-010-33') on the assembled
//! program, what only the program shows: the folder of the files for TQSL and of the signed file,
//! and that the QSOs TQSL cannot sign reach the ShackUI. What the upload does stands with the shack
//! log's tests. TQSL is the TestFake 'TestTqsl'.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shacklog::{LoTWNotSigned, LoTWNotSignedQSO};
use wsjt_rust_ui::{ShackValue, ShackValueName};

use super::tc_000_001_ft4_simulator::{adif_records, field};
use crate::common::program::{
    log_file_of, station_locations, taken, Happened, RadioSetup, Start, TestProgram, CALLSIGN,
    OTHER,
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

/// The ShackUI is given it with the start, once the log is read.
// Factor: signed=none
// Proves: TC-011-008-E
#[test]
fn a_qso_tqsl_cannot_sign_is_given_to_the_shack_ui_from_the_next_start_on() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    let answer = first.save(vec![station_locations(&[(CALLSIGN, "Home")])]);
    assert!(taken(&answer), "{answer:?}");
    first.qso_completed(A);
    first.tqsl.signs_none.store(true, Ordering::SeqCst);
    first.tqsl.ends.store(true, Ordering::SeqCst);
    let second = first.restart(&start);

    let log = log_file_of(&second.data_directory, CALLSIGN);
    let kept = adif_records(&fs::read_to_string(&log).expect("the log"));
    let [record] = &kept[..] else {
        panic!("one QSO: {kept:?}");
    };
    let of_record = |name: &str| field(record, name).expect(name).to_owned();
    let count = LoTWNotSigned {
        callsign: CALLSIGN.into(),
        count: 1,
    };
    assert_eq!(
        second.shack_value(ShackValueName::LotwNotSigned),
        Some(ShackValue::LotwNotSigned(vec![count]))
    );
    let qso = LoTWNotSignedQSO {
        callsign: CALLSIGN.into(),
        call: OTHER.into(),
        qso_date: of_record("qso_date"),
        time_on: of_record("time_on"),
        band: Some("20m".into()),
        mode: "FT8".into(),
    };
    assert_eq!(
        second.shack_value(ShackValueName::LotwNotSignedQsos),
        Some(ShackValue::LotwNotSignedQsos(vec![qso]))
    );
}
