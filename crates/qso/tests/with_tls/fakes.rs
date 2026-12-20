//! The tests' own Fox verifier holds: a TLS client gets its answers, and none with a certificate
//! that is not accepted.

mod fox_verifier;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

use fox_verifier::{accepted_roots, ok, until, FoxVerifier, Reply, Shown};
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

/// What a client that accepts the root of the tests gets at this path; None: the TLS fails.
fn get(server: &FoxVerifier, path: &str) -> Option<String> {
    let mut roots = RootCertStore::empty();
    for root in accepted_roots() {
        roots.add(CertificateDer::from(root.0)).expect("a root");
    }
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("the TLS versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let url = server.url();
    let address = url.strip_prefix("https://").expect("https");
    let stream = TcpStream::connect(address).expect("a connection");
    let name = ServerName::try_from("127.0.0.1").expect("an address");
    let connection = ClientConnection::new(Arc::new(config), name).expect("a client");
    let mut tls = StreamOwned::new(connection, stream);
    let request = format!("GET {path} HTTP/1.1\r\nAccept: */*\r\n\r\n");
    tls.write_all(request.as_bytes()).ok()?;
    let mut answer = String::new();
    tls.read_to_string(&mut answer).ok()?;
    Some(answer)
}

#[test]
fn the_fox_verifier_answers_what_the_test_gives_and_records_the_request() {
    let server = FoxVerifier::start();
    server.answer("920749", ok("K8R VERIFIED"));
    server.answer(
        "111111",
        Reply::Redirect("https://elsewhere.example/".into()),
    );
    let answer = get(&server, "/check/K8R/now/920749.text").expect("an answer");
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert!(answer.ends_with("\r\n\r\nK8R VERIFIED"), "{answer}");
    let answer = get(&server, "/check/K8R/now/111111.text").expect("an answer");
    assert!(answer.starts_with("HTTP/1.1 302 "), "{answer}");
    assert!(answer.contains("Location: https://elsewhere.example/\r\n"));
    server.answer("222222", Reply::Close);
    assert!(!get(&server, "/check/K8R/now/222222.text").is_some_and(|a| !a.is_empty()));
    let requests = server.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].line, "GET /check/K8R/now/920749.text HTTP/1.1");
    assert_eq!(requests[0].header("accept"), Some("*/*"));
    assert_eq!(server.answered(), 3);
    assert_eq!(server.handshakes_failed(), 0);
}

#[test]
fn a_client_refuses_every_certificate_but_the_good_one() {
    for shown in [Shown::OtherName, Shown::Expired, Shown::OtherRoot] {
        let server = FoxVerifier::start();
        server.answer("920749", ok("K8R VERIFIED"));
        server.show(shown);
        assert_eq!(get(&server, "/920749.text"), None, "{shown:?}");
        until("the failed handshake", || server.handshakes_failed() == 1);
        server.show(Shown::Good);
        assert!(get(&server, "/920749.text").is_some(), "{shown:?}");
    }
}
