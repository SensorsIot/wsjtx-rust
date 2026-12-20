//! TC-003-002: the listener and its refusals ('CL-003-07'). Its lines on the standard output and
//! the standard error are the program's: tests/program.

use std::ffi::OsString;
use std::fs;
use std::net::TcpListener;
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::thread;

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::version::{TLS12, TLS13};
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, StreamOwned, SupportedProtocolVersion,
};
use wstx_settings::StationLetter::A;
use wstx_shack::{ListenRefusalCode, UiAct};
use wstx_ui::{ShackValue, StationAct};

use crate::common::json::Json;
use crate::common::link::{assert_answer_headers, assert_refused, Setup, TestLink};
use crate::common::web::{self, Arrived, Connection, Request};
use crate::common::{TestClock, TestFolder, HANGS, T0};

const CERT: &str = "cert.pem";
const KEY: &str = "key.pem";
/// The origin a listener beyond loopback is reached under, through the operator's own name.
const ORIGIN: &str = "https://shack.example:8443";

/// A certificate for `localhost` and its key, in the files CERT and KEY of the folder.
fn certificate(folder: &TestFolder) -> Vec<u8> {
    certificate_as(folder, CERT, KEY)
}

fn certificate_as(folder: &TestFolder, cert: &str, key: &str) -> Vec<u8> {
    let names = vec!["localhost".to_string()];
    let made = rcgen::generate_simple_self_signed(names).expect("a certificate");
    let text = pem("CERTIFICATE", made.cert.der());
    fs::write(folder.join(cert), &text).expect("the certificate's file");
    let key_text = pem("PRIVATE KEY", &made.signing_key.serialize_der());
    fs::write(folder.join(key), key_text).expect("the key's file");
    text.into_bytes()
}

/// The PEM text of these DER bytes (RFC 7468): base64 in lines of 64.
fn pem(label: &str, der: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for three in der.chunks(3) {
        let bytes = [
            three[0],
            *three.get(1).unwrap_or(&0),
            *three.get(2).unwrap_or(&0),
        ];
        let word = u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]);
        for place in 0..4 {
            if place <= three.len() {
                let digit = (word >> (18 - 6 * place)) & 63;
                text.push(char::from(DIGITS[digit as usize]));
            } else {
                text.push('=');
            }
        }
    }
    let lines: Vec<&str> = text
        .as_bytes()
        .chunks(64)
        .map(|line| std::str::from_utf8(line).expect("base64"))
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

/// A connection over TLS of this one version to the port on this PC.
#[track_caller]
fn over_tls(port: &str, pem: &[u8], version: &'static SupportedProtocolVersion) -> Connection {
    let mut roots = RootCertStore::empty();
    let root = CertificateDer::from_pem_slice(pem).expect("a certificate");
    roots.add(root).expect("a root");
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[version])
        .expect("the version")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from("localhost").expect("a name");
    let tls = ClientConnection::new(Arc::new(config), name).expect("a TLS client");
    let wire = web::connect(&format!("127.0.0.1:{port}"));
    let wire = StreamOwned::new(tls, wire);
    Connection::over(Box::new(wire), &format!("localhost:{port}"))
}

#[track_caller]
fn listens(setup: Setup) -> TestLink {
    match setup.listen(&TestClock::at(T0)) {
        Ok(link) => link,
        Err(refusal) => panic!("the link listens: {refusal:?}"),
    }
}

#[track_caller]
fn refused(setup: Setup) -> ListenRefusalCode {
    match setup.listen(&TestClock::at(T0)) {
        Ok(link) => panic!("no refusal, but {}", link.link().address()),
        Err(refusal) => refusal.code,
    }
}

fn port(link: &TestLink) -> String {
    let address = link.address();
    let (_, port) = address.rsplit_once(':').expect("a port");
    port.into()
}

/// A setup that binds `web_bind` under `web_origin`, without TLS.
fn bound(folder: &TestFolder, web_bind: &str, web_origin: Option<&str>) -> Setup {
    let mut setup = Setup::plain(folder);
    setup.listening.web_bind = web_bind.into();
    setup.listening.web_origin = web_origin.map(str::to_owned);
    setup
}

// Proves: TC-003-002-P
#[test]
fn a_listener_beyond_loopback_answers_over_tls_under_the_origin_named() {
    let folder = TestFolder::new();
    let pem = certificate(&folder);
    let link = listens(bound(&folder, "0.0.0.0:0", Some(ORIGIN)).tls(CERT, KEY));

    assert_ne!(port(&link), "0", "the port it listens on");
    assert_eq!(
        link.link().address(),
        format!("https://0.0.0.0:{}", port(&link))
    );
    assert_eq!(link.origin(), ORIGIN);
    let mut connection = over_tls(&port(&link), &pem, &TLS13);
    let page = connection.ask(&Request::get("/"));
    assert_eq!(page.status, 200);
    assert_answer_headers(&page);
    // No credential is asked, and the shack's origin is the one named.
    let auto = Request::post(ORIGIN, "/stations/A/halt_qso", r#"{"v":1}"#);
    assert_eq!(connection.ask(&auto).status, 200);
    let own_address = format!("https://127.0.0.1:{}", port(&link));
    let other = auto.instead("Origin", &own_address);
    assert_refused(&connection.ask(&other), 403, "forbiddenOrigin", None);
    assert_eq!(link.uis.requests().len(), 1);
}

// Proves: TC-003-002-P
// Factor: setup=tls
#[test]
fn tls_on_loopback_is_1_3_or_1_2_and_its_origin_is_its_address() {
    let folder = TestFolder::new();
    let pem = certificate(&folder);
    let link = listens(Setup::plain(&folder).tls(CERT, KEY));
    assert_eq!(link.link().address(), link.origin());
    assert!(link.origin().starts_with("https://127.0.0.1:"));
    for version in [&TLS13, &TLS12] {
        let page = over_tls(&port(&link), &pem, version).ask(&Request::get("/"));
        assert_eq!(page.status, 200, "{version:?}");
    }
}

// Proves: TC-003-002-P
// Factor: setup=tls
#[test]
fn an_absolute_path_of_a_tls_file_is_taken_as_it_is() {
    let (folder, elsewhere) = (TestFolder::new(), TestFolder::new());
    certificate(&elsewhere);
    let mut setup = Setup::plain(&folder);
    setup.listening.tls_cert = Some(elsewhere.join(CERT).into());
    setup.listening.tls_key = Some(elsewhere.join(KEY).into());
    listens(setup);
}

// Proves: TC-003-002-P
// Factor: setup=plain
#[test]
fn a_plain_listener_on_each_loopback_address_has_its_address_as_origin() {
    let folder = TestFolder::new();
    for host in ["127.0.0.1", "127.255.255.254", "[::1]"] {
        let link = listens(bound(&folder, &format!("{host}:0"), None));
        let address = format!("http://{host}:{}", port(&link));
        assert_eq!(link.link().address(), address);
        assert_eq!(link.origin(), address);
        assert_eq!(link.get("/").status, 200, "{host}");
        assert_eq!(link.post("/shack/export_log", r#"{"v":1}"#).status, 200);
    }
}

// Proves: TC-003-002-P
// Factor: setup=named
#[test]
fn a_loopback_listener_takes_the_origin_named() {
    let folder = TestFolder::new();
    let origin = "http://shack.example:8080";
    let link = listens(bound(&folder, "127.0.0.1:0", Some(origin)));
    assert_eq!(link.origin(), origin);
    let address = link.link().address().to_string();
    assert!(address.starts_with("http://127.0.0.1:"), "{address}");
    assert_eq!(link.post("/shack/export_log", r#"{"v":1}"#).status, 200);
    let other = Request::post(&address, "/shack/export_log", r#"{"v":1}"#);
    assert_refused(&link.ask(&other), 403, "forbiddenOrigin", None);
}

// Proves: TC-003-002-N
// Factor: refusal=oneTlsFile
#[test]
fn one_tls_file_without_the_other_is_refused() {
    let folder = TestFolder::new();
    certificate(&folder);
    for (cert, key) in [(Some(CERT), None), (None, Some(KEY)), (Some(""), None)] {
        let mut setup = bound(&folder, "0.0.0.0:0", Some(ORIGIN));
        setup.listening.tls_cert = cert.map(OsString::from);
        setup.listening.tls_key = key.map(OsString::from);
        let code = refused(setup);
        assert_eq!(
            code,
            ListenRefusalCode::InvalidRuntimeConfiguration,
            "{cert:?} {key:?}"
        );
    }
}

// Proves: TC-003-002-N
// Factor: refusal=remoteWithoutTls
#[test]
fn a_listener_beyond_loopback_without_tls_or_without_an_origin_is_refused() {
    let folder = TestFolder::new();
    certificate(&folder);
    let invalid = ListenRefusalCode::InvalidRuntimeConfiguration;
    for host in ["0.0.0.0:0", "[::]:0"] {
        let origin = Some("http://shack.example");
        assert_eq!(refused(bound(&folder, host, origin)), invalid, "{host}");
        let without_origin = bound(&folder, host, None).tls(CERT, KEY);
        assert_eq!(refused(without_origin), invalid, "{host}");
    }
}

// Proves: TC-003-002-N
// Factor: refusal=otherScheme
#[test]
fn an_origin_of_the_other_scheme_is_refused() {
    let folder = TestFolder::new();
    certificate(&folder);
    let invalid = ListenRefusalCode::InvalidRuntimeConfiguration;
    let plain = bound(&folder, "127.0.0.1:0", Some("https://shack.example"));
    assert_eq!(refused(plain), invalid);
    let http = Some("http://shack.example");
    let tls = bound(&folder, "0.0.0.0:0", http).tls(CERT, KEY);
    assert_eq!(refused(tls), invalid);
}

// Proves: TC-003-002-N
// Factor: refusal=unreadableTls
#[test]
fn tls_files_that_are_no_chain_and_its_key_are_refused() {
    let folder = TestFolder::new();
    certificate(&folder);
    certificate_as(&folder, "other.pem", "other_key.pem");
    fs::write(folder.join("text.pem"), "no PEM").expect("a file");
    let rows = [
        ("missing.pem", KEY),
        (CERT, "missing.pem"),
        // An empty variable names a file that cannot be read.
        ("", KEY),
        (CERT, ""),
        ("text.pem", KEY),
        (CERT, "text.pem"),
        // Each in the place of the other.
        (KEY, CERT),
        // A key that belongs to another certificate.
        (CERT, "other_key.pem"),
    ];
    for (cert, key) in rows {
        let setup = bound(&folder, "0.0.0.0:0", Some(ORIGIN)).tls(cert, key);
        let code = refused(setup);
        assert_eq!(code, ListenRefusalCode::ResourceUnavailable, "{cert} {key}");
    }
}

// Proves: TC-003-002-N
// Factor: refusal=portInUse
#[test]
fn a_port_another_program_listens_on_is_refused_as_in_use() {
    let folder = TestFolder::new();
    certificate(&folder);
    let other = TcpListener::bind("0.0.0.0:0").expect("another listener");
    let bind = other.local_addr().expect("its address").to_string();
    let setup = bound(&folder, &bind, Some(ORIGIN)).tls(CERT, KEY);
    assert_eq!(refused(setup), ListenRefusalCode::EndpointInUse);
}

// Proves: TC-003-002-N
#[test]
fn an_address_this_pc_does_not_have_is_refused_as_unavailable() {
    let folder = TestFolder::new();
    certificate(&folder);
    // An address for documentation (RFC 5737), which no PC has.
    let setup = bound(&folder, "192.0.2.1:0", Some(ORIGIN)).tls(CERT, KEY);
    assert_eq!(refused(setup), ListenRefusalCode::ResourceUnavailable);
}

/// Checks 1 to 3 have the one code, so that only the pairs 3/4 and 4/5 show which check decided.
// Proves: TC-003-002-N
#[test]
fn of_two_neighbouring_checks_the_first_decides() {
    let folder = TestFolder::new();
    certificate(&folder);
    let scheme_and_files =
        bound(&folder, "127.0.0.1:0", Some("http://shack.example")).tls("missing.pem", KEY);
    assert_eq!(
        refused(scheme_and_files),
        ListenRefusalCode::InvalidRuntimeConfiguration
    );
    let other = TcpListener::bind("127.0.0.1:0").expect("another listener");
    let bind = other.local_addr().expect("its address").to_string();
    let files_and_port = bound(&folder, &bind, None).tls("missing.pem", KEY);
    assert_eq!(
        refused(files_and_port),
        ListenRefusalCode::ResourceUnavailable
    );
}

// Proves: TC-003-002-P
// Factor: atClosing=requestWhileClosing
#[test]
fn a_request_while_the_shack_closes_is_answered() {
    let link = TestLink::start();
    link.uis.shack_value(ShackValue::ShackClosing(true));
    let answer = link.post("/stations/A/halt_qso", r#"{"v":1}"#);
    assert_eq!(answer.status, 200);
    assert!(matches!(
        link.uis.request(),
        UiAct::Station(A, StationAct::HaltQso(_))
    ));
    let (_socket, messages) = link.opened();
    assert!(!messages.is_empty());
}

// Proves: TC-003-002-P
// Factor: atClosing=ended
#[test]
fn every_connection_ends_without_an_answer_once_the_shack_has_ended() {
    let mut link = TestLink::start();
    let address = link.address();
    let (socket, _) = link.opened();
    let mut idle = Connection::open(&address);
    assert_eq!(idle.ask(&Request::get("/")).status, 200);
    // A request its owner has and has not answered.
    link.uis.hold();
    let mut open = Connection::open(&address);
    let request = link.post_of("/stations/A/halt_qso", r#"{"v":1}"#);
    open.send(&request).expect("the request goes out");
    link.uis.request();

    let (ended, end) = channel();
    thread::spawn(move || {
        link.end();
        // The owner may answer now; the link is gone.
        link.uis.release();
        ended.send(()).expect("the test waits");
    });
    end.recv_timeout(HANGS).expect("the link has ended");
    // The end may come as a reset, which is no answer either.
    assert!(!matches!(open.answer("POST"), Ok(Some(_))));
    assert!(!matches!(idle.answer("GET"), Ok(Some(_))));
    loop {
        match socket.next() {
            Arrived::Ended => break,
            Arrived::Close(code) => panic!("a close message: {code:?}"),
            _ => {}
        }
    }
    assert!(std::net::TcpStream::connect(&address).is_err());
}

// Proves: TC-003-002-P
// Factor: setup=plain
#[test]
fn one_connection_carries_several_requests() {
    let link = TestLink::start();
    let mut connection = Connection::open(&link.address());
    for _ in 0..3 {
        let answer = connection.ask(&Request::get("/shack/radio_list"));
        assert_eq!(answer.json().at(&["v"]).clone(), Json::Number("1".into()));
    }
}
