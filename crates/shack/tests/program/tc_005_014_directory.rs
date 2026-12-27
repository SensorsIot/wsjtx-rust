//! TC-005-014 'The files of a run in the dataDirectory' ('CL-005-19'), on the assembled program in
//! a process of its own.
//!
//! The test runs this test program again as a child, in an empty working directory, and the child
//! starts the shack. The dataDirectory and the program's directory are the seam's, folders of the
//! test: `data_directory()` and `program_directory()` give the product's own, and the tests here
//! only read what they answer. In the dataDirectory stand the TLS files, named by relative paths.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use wsjt_rust_radiocontroller::{radio_link_log, RadioNotReady};
use wsjt_rust_settings::SettingChange;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::{data_directory, link_traffic_log, program_directory, socket_protocol};

use super::tls;
use crate::common::program::{kept_settings, taken, RadioSetup, Start, TestProgram};
use crate::common::web::{self, Request, Socket};
use crate::common::TestFolder;

const CHILD: &str = "tc_005_014_directory::the_shack_in_another_working_directory";
const FOLDER: &str = "WSJT_RUST_TEST_PROGRAM_FOLDER";

/// A page opens its socket, so that the link byte log has lines; ends once a message has come.
#[track_caller]
fn page_opened(program: &TestProgram) {
    let origin = program.program().origin().expect("the origin");
    let address = origin.trim_start_matches("http://").to_owned();
    let opening = web::opening(&origin, socket_protocol::PATH, socket_protocol::SUBPROTOCOL);
    let socket = Socket::open(&address, &opening).expect("a socket");
    socket.message();
}

fn names(directory: &Path) -> Vec<String> {
    let entries = fs::read_dir(directory).expect("the directory");
    let mut names: Vec<String> = entries
        .map(|entry| entry.expect("an entry").file_name())
        .map(|name| name.into_string().expect("a name"))
        .collect();
    names.sort();
    names
}

/// Not a test of its own: the child of `the_files_of_a_run_stand_in_the_data_directory`. It runs in
/// the empty working directory and fails where the program does not use its dataDirectory.
#[test]
fn the_shack_in_another_working_directory() {
    let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) else {
        return;
    };
    let working = std::env::current_dir().expect("the working directory");
    let data = folder.join("data");
    assert!(working != data && working != folder.join("program"));
    // The product's own functions name the same directories, whatever the working one.
    let exe = std::env::current_exe().expect("this program");
    assert_eq!(program_directory(), exe.parent().expect("its directory"));
    assert_eq!(data_directory(), named_by_the_environment());

    let pem = fs::read(data.join("cert.pem")).expect("the certificate");
    // The TLS files by paths relative to the dataDirectory.
    let start = Start {
        tls: Some(("cert.pem".into(), "key.pem".into())),
        ..Start::in_folder_at(&folder, RadioSetup::Cat)
    };
    let mut program = TestProgram::start_new(&start);
    let origin = program.program().origin().expect("the origin");
    assert!(
        origin.starts_with("https://"),
        "TLS from the relative files: {origin}"
    );
    let answer = tls::over_tls(&tls::port_of(&origin), &pem).ask(&Request::get("/"));
    assert_eq!(answer.status, 200, "an answer over TLS");
    let answer = program.save(vec![SettingChange::HoldTx(true)]);
    assert!(taken(&answer), "{answer:?}");
    assert!(program.settings_kept().hold_tx);
    program.close();

    // The byte log, over a socket of a start without TLS.
    let start = Start::in_folder_at(&folder, RadioSetup::Cat);
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    page_opened(&program);
    let log = data.join("Logs").join(link_traffic_log::FILE_NAME);
    program.run_until("the byte log in the dataDirectory's Logs", |_| log.exists());
    // The radio link log, by readings the radio does not answer.
    program.name_radio();
    program.wait_stations_active();
    program.cat.set(|c| c.silent = true);
    let log = data.join("Logs").join(radio_link_log::FILE_NAME);
    program.run_until("the radio link log beside it", |_| log.exists());
    program.close();
}

<<<<<<< HEAD
// Factor: base
// Proves: TC-005-014-P
=======
// Proves: TC-005-014
>>>>>>> 15941d53b
#[test]
fn the_files_of_a_run_stand_in_the_data_directory() {
    let folder = TestFolder::new();
    let (data, program) = (folder.join("data"), folder.join("program"));
    let working = folder.join("working");
    for directory in [&data, &program, &working] {
        fs::create_dir(directory).expect("a directory of the test");
    }
    tls::certificate(&data.join("cert.pem"), &data.join("key.pem"));
    let me = std::env::current_exe().expect("this test program");
    // The child's output is read here, never written into this program's own.
    let run = Command::new(me)
        .args(["--exact", CHILD, "--test-threads=1", "--nocapture"])
        .env(FOLDER, folder.path())
        .current_dir(&working)
        .output()
        .expect("the child");
    assert!(
        run.status.success(),
        "the child's run: {}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let none: [String; 0] = [];
    assert_eq!(names(&working), none, "the working directory stays empty");
    assert_eq!(names(&program), none, "the program's directory too");
    assert!(kept_settings(&data).is_some());
    let logs = [link_traffic_log::FILE_NAME, radio_link_log::FILE_NAME];
    assert_eq!(names(&data.join("Logs")), logs);
    let beside = |name: &&str| data.join(name).exists();
    assert!(!logs.iter().any(beside), "no log beside the folder Logs");
}

/// The folder Windows names, asked another way: Windows gives each process the folder of the local
/// application data in its environment.
fn named_by_the_environment() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").expect("inconclusive: no LOCALAPPDATA");
    PathBuf::from(local).join("wsjt-rust")
}

/// Only the name is read: nothing is written there, and nothing there is looked at.
// Proves: TC-005-014-E
#[test]
fn the_data_directory_is_the_folder_windows_names() {
    assert_eq!(data_directory(), named_by_the_environment());
}

<<<<<<< HEAD
/// Without its folder Logs only the lines of the link byte log and of the radio link log are lost:
/// the settings are kept, and the radio's link goes missing and comes back.
// Factor: base; from the requirement
// Proves: TC-005-014-E
=======
/// Without its folder Logs only the lines of the link byte log are lost.
// Proves: TC-005-014
>>>>>>> 15941d53b
#[test]
fn a_shack_whose_folder_logs_cannot_be_created_starts() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    fs::create_dir(&start.data_directory).expect("the dataDirectory");
    let logs = start.data_directory.join("Logs");
    fs::write(&logs, "a file, no folder").expect("a file in its place");
    let program = TestProgram::start_new(&start);
    page_opened(&program);
    let answer = program.save(vec![SettingChange::HoldTx(true)]);
    assert!(taken(&answer), "{answer:?}");
    program.name_radio();
    program.wait_stations_active_after_asking();
    program.cat.set(|c| c.silent = true);
    program.run_until("the link missing", |p| {
        p.radio_not_ready() == [RadioNotReady::LinkMissing]
    });
    program.cat.set(|c| c.silent = false);
    program.run_until("the link back, A active", |p| {
        p.radio_not_ready().is_empty() && p.slice_live(A)
    });
    assert_eq!(
        fs::read_to_string(&logs).expect("the file"),
        "a file, no folder"
    );
}

/// The program's file stands in the dataDirectory itself: nothing is taken over, also not the link
/// byte log, and the program works on there.
// Proves: TC-005-014
#[test]
fn a_program_that_stands_in_the_data_directory_takes_nothing_over() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.program_directory = start.data_directory.clone();
    fs::create_dir(&start.data_directory).expect("the dataDirectory");
    let log = start.data_directory.join(link_traffic_log::FILE_NAME);
    fs::write(&log, "1 1 1\n").expect("a file of the test");
    let mut program = TestProgram::start_new(&start);
    let answer = program.save(vec![SettingChange::HoldTx(true)]);
    assert!(taken(&answer), "{answer:?}");
    program.close();
    assert_eq!(fs::read_to_string(&log).expect("the file"), "1 1 1\n");
    let logs = start.data_directory.join("Logs");
    assert!(names(&logs).is_empty(), "{:?}", names(&logs));
    let kept = kept_settings(&start.data_directory).expect("the settings kept");
    assert!(kept.hold_tx);
}
