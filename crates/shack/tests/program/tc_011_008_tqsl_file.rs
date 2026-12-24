//! TC-011-008 'The records uploaded to LoTW or kept not yet sent' ('CL-010-33'), its rule of the
//! place of the file for TQSL, on the assembled program: which folder it is only the program says.
//! What the upload does stands with the shack log's tests. TQSL is the TestFake 'TestTqsl'.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use wsjt_rust_settings::SettingChange;
use wsjt_rust_settings::StationLetter::A;

use crate::common::program::{taken, Happened, RadioSetup, Start, TestProgram};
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

// Factor: uploadEnd=exitCode0
// Proves: TC-011-008-E
#[test]
fn the_file_for_tqsl_stands_in_the_users_temporary_folder_and_goes_at_the_end() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut program = TestProgram::start_active(&start);
    let home = SettingChange::LotwStationLocation(Some("Home".into()));
    let answer = program.save(vec![home]);
    assert!(taken(&answer), "{answer:?}");
    program.qso_completed(A);
    let _closing = program.confirm_closing();
    program.run_until("the upload begun", |p| {
        p.record.first(|h| *h == Happened::TqslStarted).is_some()
    });
    let given = program.tqsl.given.lock().expect("the files given").clone();
    let [file] = &given[..] else {
        panic!("one upload: {given:?}");
    };
    assert!(file.is_file(), "written: {}", file.display());
    assert_eq!(
        whole(file.parent().expect("its folder")),
        temporary_folder()
    );
    program.tqsl.ends.store(true, Ordering::SeqCst);
    program.run_to_end();
    assert!(!file.exists(), "removed at the end of the upload");
}
