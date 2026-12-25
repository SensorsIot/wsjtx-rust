//! TC-003-002 'The listener and its refusals' ('CL-003-07'): what the program writes to the
//! standard output and the standard error, and tells the operator on the PC. The listener itself is tested in tests/operator_link.

use std::net::TcpListener;

use wsjt_rust_shack::{ShackLife, ShackStartRefusal, ShackThread};

use super::tls;
use crate::common::program::{free_port, Happened, RadioSetup, Start, TestProgram};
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

/// A start whose listener is refused at this webBind: its code stands on a line of its own on the
/// standard error, the operator is told the cause and the webBind once, both before the end, and
/// nothing says that it listens.
#[track_caller]
fn refused(mut start: Start, web_bind: &str, code: &str, cause: &str) {
    start.web_bind = Some(web_bind.to_owned());
    start.hold_at_start = vec![ShackThread::Log];
    let program = TestProgram::start(&start);
    program.run_until("the start ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(
        program.start_refusal(),
        Some(ShackStartRefusal::ListenerRefused)
    );
    assert_eq!(lines(&program.standard_error.text()), [code]);
    let text = format!("Page not served \u{b7} {cause} \u{b7} {web_bind}");
    let told = [Happened::Told(text), Happened::PcReleased];
    assert_eq!(program.record.all(), told, "told once, before the end");
    assert_eq!(program.standard_output.text(), "", "no listening line");
}

// Proves: TC-003-002-N
// Factor: refusal=portInUse
#[test]
fn a_refused_listener_writes_its_code_to_the_standard_error_and_tells_its_cause_on_the_pc() {
    let folder = TestFolder::new();
    let in_use = TcpListener::bind("127.0.0.1:0").expect("a port");
    let web_bind = in_use.local_addr().expect("its address").to_string();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let cause = "another program uses the address";
    refused(start, &web_bind, "endpointInUse", cause);
}

// Proves: TC-003-002-N
// Factor: refusal=unreadableTls
#[test]
fn a_tls_file_that_cannot_be_read_is_told_on_the_pc() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.tls = Some(("missing-cert.pem".into(), "missing-key.pem".into()));
    let web_bind = format!("127.0.0.1:{}", free_port());
    let cause = "the address or a TLS file cannot be used";
    refused(start, &web_bind, "resourceUnavailable", cause);
}

// Proves: TC-003-002-N
// Factor: refusal=remoteWithoutTls
#[test]
fn an_address_beyond_loopback_without_tls_is_told_on_the_pc() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let web_bind = format!("0.0.0.0:{}", free_port());
    let cause = "address, origin and TLS files do not fit together";
    refused(start, &web_bind, "invalidRuntimeConfiguration", cause);
}
