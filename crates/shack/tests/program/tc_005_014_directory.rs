//! TC-005-014 'The program started from another working directory' ('CL-005-19'), on the
//! assembled program in a process of its own.
//!
//! The test runs this test program again as a child, in an empty working directory, and the child
//! starts the shack. The program's directory is the seam's: `program_directory()` gives it to the
//! product, and the test checks that function in the child too. In the program's directory stand
//! the TLS files, named by relative paths.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use wstx_settings::SettingChange;
use wstx_shack::{link_traffic_log, program_directory, socket_protocol};

use super::tls;
use crate::common::program::{kept_settings, taken, RadioSetup, Start, TestProgram};
use crate::common::web::{self, Request, Socket};
use crate::common::TestFolder;

const CHILD: &str = "tc_005_014_directory::the_shack_in_another_working_directory";
const FOLDER: &str = "WSTX_TEST_PROGRAM_FOLDER";

/// Not a test of its own: the child of `the_program_uses_its_own_directory_whatever_the_working_
/// directory`. It runs in the empty working directory and fails where the program does not use
/// its own directory.
#[test]
fn the_shack_in_another_working_directory() {
    let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) else {
        return;
    };
    let working = std::env::current_dir().expect("the working directory");
    assert_ne!(working, folder.join("program"));
    // The product's own function names the directory of the running program, not the working one.
    let exe = std::env::current_exe().expect("this program");
    assert_eq!(program_directory(), exe.parent().expect("its directory"));

    let program_folder = folder.join("program");
    let pem = fs::read(program_folder.join("cert.pem")).expect("the certificate");
    // The TLS files by paths relative to the program's directory.
    let start = Start {
        tls: Some(("cert.pem".into(), "key.pem".into())),
        ..Start::in_folder_at(&folder, RadioSetup::Cat)
    };
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    let origin = program.program().origin().expect("the origin");
    assert!(
        origin.starts_with("https://"),
        "TLS from the relative files: {origin}"
    );
    let answer = tls::over_tls(&tls::port_of(&origin), &pem).ask(&Request::get("/"));
    assert_eq!(answer.status, 200, "an answer over TLS");
    program.wait_tx_levels_kept();
    let answer = program.save(vec![SettingChange::CallFirst(false)]);
    assert!(taken(&answer), "{answer:?}");
    let kept = kept_settings(&program_folder).expect("the settings in the program's directory");
    assert!(!kept.call_first);
    program.close();

    // The byte log, over a socket of a start without TLS.
    let mut start = Start::in_folder_at(&folder, RadioSetup::Cat);
    start.tls = None;
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    let origin = program.program().origin().expect("the origin");
    let address = origin.trim_start_matches("http://").to_owned();
    let opening = web::opening(&origin, socket_protocol::PATH, socket_protocol::SUBPROTOCOL);
    let socket = Socket::open(&address, &opening).expect("a socket");
    socket.message();
    let log = program_folder.join(link_traffic_log::FILE_NAME);
    program.run_until("the byte log in the program's directory", |_| log.exists());
    drop(socket);
    program.close();

    let left: Vec<_> = fs::read_dir(&working)
        .expect("the working directory")
        .collect();
    assert!(
        left.is_empty(),
        "nothing written to the working directory: {left:?}"
    );
}

// Proves: TC-005-014-P
#[test]
fn the_program_uses_its_own_directory_whatever_the_working_directory() {
    let folder = TestFolder::new();
    let program_folder = folder.join("program");
    fs::create_dir_all(&program_folder).expect("the program's directory");
    tls::certificate(
        &program_folder.join("cert.pem"),
        &program_folder.join("key.pem"),
    );
    let working = folder.join("working");
    fs::create_dir_all(&working).expect("the working directory");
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
    let left: Vec<_> = fs::read_dir(&working)
        .expect("the working directory")
        .collect();
    assert!(
        left.is_empty(),
        "the working directory stays empty: {left:?}"
    );
    assert!(kept_settings(&program_folder).is_some());
}
