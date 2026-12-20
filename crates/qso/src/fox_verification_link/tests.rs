use std::net::TcpListener;

use rcgen::{generate_simple_self_signed, CertifiedKey};
use rustls::pki_types::PrivateKeyDer;
use rustls::{ServerConfig, ServerConnection};

use super::*;

fn query() -> FoxVerificationQuery {
    FoxVerificationQuery {
        fox_callsign: "KH1/KH7Z".to_string(),
        period_start_utc: "2024-03-01T23:59:30Z".to_string(),
        code: "012345".to_string(),
    }
}

/// The lines of the request a stream brings, up to the empty one.
fn request_of(stream: &mut impl Read) -> Vec<String> {
    let mut reader = BufReader::new(stream);
    let mut lines = Vec::new();
    loop {
        let line = line(&mut reader).expect("the request ends with an empty line");
        if line.is_empty() {
            return lines;
        }
        lines.push(line);
    }
}

/// The answer to a query that a service on this PC answers with these responses, and the requests
/// it got.
fn answered(responses: &[&str]) -> (Option<(u16, String)>, Vec<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let mut link = FoxVerificationLink::new("1.2.3", Vec::new());
    link.query(&url, query());
    let requests = responses
        .iter()
        .map(|response| {
            let (mut stream, _) = listener.accept().unwrap();
            let request = request_of(&mut stream);
            stream.write_all(response.as_bytes()).unwrap();
            request
        })
        .collect();
    (answer_of(link), requests)
}

/// Waits for the end of the query: its thread holds the only other sender.
fn answer_of(link: FoxVerificationLink) -> Option<(u16, String)> {
    let FoxVerificationLink {
        answered, answers, ..
    } = link;
    drop(answered);
    answers.recv().ok().map(|answer| {
        assert_eq!(answer.query, query());
        (answer.status, answer.body)
    })
}

#[test]
fn a_query_is_one_get_with_the_headers_of_the_program() {
    let (answer, requests) = answered(&["HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nyesNO"]);
    assert_eq!(answer, Some((200, "yes".to_string())));
    assert_eq!(
        requests[0][0],
        "GET /check/KH1%2FKH7Z/2024-03-01T23:59:30Z/012345.text HTTP/1.1"
    );
    assert!(requests[0].contains(
        &"User-Agent: WSTX-Rust/1.2.3 (+https://github.com/SensorsIot/wsjtx-rust)".to_string()
    ));
    assert!(requests[0].contains(&"Accept: */*".to_string()));
}

#[test]
fn chunks_and_a_body_to_the_end_are_read() {
    let (answer, _) = answered(&[
        "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
         4;x=y\r\nK8R \r\n8\r\nVERIFIED\r\n0\r\n\r\n",
    ]);
    assert_eq!(answer, Some((200, "K8R VERIFIED".to_string())));
    let long = format!("HTTP/1.0 404 Not Found\r\n\r\n{}", "x".repeat(2000));
    let (answer, _) = answered(&[&long]);
    assert_eq!(answer, Some((404, "x".repeat(BODY_BYTES))));
}

#[test]
fn a_redirect_is_followed() {
    let (answer, requests) = answered(&[
        "HTTP/1.1 302 Found\r\nLocation: /other?x=1\r\nContent-Length: 0\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
    ]);
    assert_eq!(answer, Some((200, "ok".to_string())));
    assert_eq!(requests[1][0], "GET /other?x=1 HTTP/1.1");
}

#[test]
fn a_body_cut_short_gives_no_answer() {
    let (answer, _) = answered(&["HTTP/1.1 200 OK\r\nContent-Length: 30\r\n\r\nK8R VERIFIED"]);
    assert_eq!(answer, None);
}

#[test]
fn a_redirect_leads_never_from_https_to_http() {
    let secure = Address::parse("https://a.example:8443/x/y?z").unwrap();
    assert_eq!(secure.redirected("http://a.example/"), None);
    let target = |address: &Address, location: &str| {
        let target = address.redirected(location).unwrap();
        (target.secure, target.authority, target.port, target.path)
    };
    assert_eq!(
        target(&secure, "w"),
        (true, "a.example:8443".into(), 8443, "/x/w".into())
    );
    assert_eq!(
        target(&secure, "//b.example"),
        (true, "b.example".into(), 443, "/".into())
    );
    let plain = Address::parse("http://[::1]/x").unwrap();
    assert_eq!((plain.host.as_str(), plain.port), ("::1", 80));
    assert!(target(&plain, "https://b.example/v").0);
}

#[test]
fn an_address_that_could_change_the_request_is_none() {
    for url in [
        "https://a.example/x y",
        "https://a.example/\r\nX: y",
        "ftp://a.example/",
        "https://user@a.example/",
        "https:///x",
        "a.example",
    ] {
        assert_eq!(Address::parse(url), None, "{url}");
    }
}

/// The answer over TLS from a service with a certificate of its own, taken as a root or not.
fn answered_over_tls(root_accepted: bool) -> Option<(u16, String)> {
    let CertifiedKey { cert, signing_key } =
        generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let key = PrivateKeyDer::Pkcs8(signing_key.serialize_der().into());
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.der().clone()], key)
        .unwrap();
    let listener = TcpListener::bind("localhost:0").unwrap();
    let url = format!(
        "https://localhost:{}",
        listener.local_addr().unwrap().port()
    );
    let service = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let connection = ServerConnection::new(Arc::new(config)).unwrap();
        let mut stream = StreamOwned::new(connection, stream);
        // A client that refuses the certificate ends the connection here.
        if stream.conn.complete_io(&mut stream.sock).is_err() {
            return;
        }
        request_of(&mut stream);
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        let _ = stream.flush();
    });
    let roots = if root_accepted {
        vec![RootCertificate(cert.der().to_vec())]
    } else {
        Vec::new()
    };
    let mut link = FoxVerificationLink::new("1", roots);
    link.query(&url, query());
    let answer = answer_of(link);
    service.join().unwrap();
    answer
}

#[test]
fn only_a_certificate_of_an_accepted_root_gives_an_answer() {
    assert_eq!(answered_over_tls(true), Some((200, "ok".to_string())));
    assert_eq!(answered_over_tls(false), None);
}
