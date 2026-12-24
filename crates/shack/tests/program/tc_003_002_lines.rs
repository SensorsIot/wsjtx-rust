//! TC-003-002 'The listener and its refusals' ('CL-003-07'): what the program writes to the
//! standard output and the standard error. The listener itself is tested in tests/operator_link.

use std::net::TcpListener;

use wsjt_rust_shack::{ShackLife, ShackStartRefusal, ShackThread};

use super::tls;
use crate::common::program::{RadioSetup, Start, TestProgram};
use crate::common::TestFolder;

/// The lines of the text, without their line ends.
fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

// Proves: TC-003-002-P
// Factor: setup=plain
#[test]
fn a_plain_listener_writes_its_address_and_its_origin() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let program = TestProgram::start(&start);
    program.wait_in_service();
    let origin = program.program().origin().expect("the origin");
    let address = origin.trim_start_matches("http://");
    assert!(address.starts_with("127.0.0.1:"), "{origin}");
    let written = lines(&program.standard_output.text());
    let at_address = written
        .iter()
        .position(|l| *l == format!("wsjt-rust address http://{address}"));
    let at_listening = written
        .iter()
        .position(|l| *l == format!("wsjt-rust listening {origin}"));
    assert!(at_address.is_some(), "{written:?}");
    assert!(at_listening > at_address, "the address first: {written:?}");
    assert_eq!(program.standard_error.text(), "");
}

// Proves: TC-003-002-P
// Factor: setup=tls
#[test]
fn a_listener_over_tls_writes_its_https_address() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let cert = start.program_directory.join("cert.pem");
    let key = start.program_directory.join("key.pem");
    tls::certificate(&cert, &key);
    start.tls = Some((cert.into_os_string(), key.into_os_string()));
    let program = TestProgram::start(&start);
    program.wait_in_service();
    let origin = program.program().origin().expect("the origin");
    assert!(origin.starts_with("https://127.0.0.1:"), "{origin}");
    let written = lines(&program.standard_output.text());
    assert!(
        written.contains(&format!("wsjt-rust address {origin}")),
        "{written:?}"
    );
    assert!(
        written.contains(&format!("wsjt-rust listening {origin}")),
        "{written:?}"
    );
}

// Proves: TC-003-002-N
// Factor: refusal=portInUse
#[test]
fn a_refused_listener_writes_its_code_to_the_standard_error() {
    let folder = TestFolder::new();
    let in_use = TcpListener::bind("127.0.0.1:0").expect("a port");
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.web_bind = Some(in_use.local_addr().expect("its address").to_string());
    start.hold_at_start = vec![ShackThread::Log];
    let program = TestProgram::start(&start);
    program.run_until("the start ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(
        program.start_refusal(),
        Some(ShackStartRefusal::ListenerRefused)
    );
    let written = lines(&program.standard_error.text());
    assert_eq!(
        written,
        vec!["endpointInUse".to_owned()],
        "the code on a line of its own"
    );
    assert!(
        !program
            .standard_output
            .text()
            .contains("wsjt-rust listening"),
        "no listening line"
    );
}
