use std::io::Write;
use std::net::{Shutdown, TcpListener, TcpStream};

use super::{date, is_json, BodyLength, Head, HttpWire, NoBody, NoHead, Response};
use crate::operator_link::wire::Wire;

/// What a client that sends these bytes and no more looks like to the link.
fn sent(bytes: &[u8]) -> HttpWire {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    client.write_all(bytes).unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    HttpWire::new(Wire::new(server, None).unwrap())
}

fn status_of(head: &str) -> u16 {
    Head::parse(head.as_bytes()).unwrap_err()
}

#[test]
fn a_head_is_read_with_its_path_and_its_query_apart() {
    let head = Head::parse(b"GET /ws?a=1?b HTTP/1.1\r\nHost: x\r\nX-One: \t a b \t").unwrap();
    assert_eq!((head.method.as_str(), head.path.as_str()), ("GET", "/ws"));
    assert_eq!(head.query.as_deref(), Some("a=1?b"));
    assert_eq!(head.values("x-one").collect::<Vec<_>>(), [b"a b"]);
    let empty = Head::parse(b"GET /mcp? HTTP/1.1\r\nHost: x").unwrap();
    assert_eq!(empty.query.as_deref(), Some(""));
}

#[test]
fn a_target_with_its_host_is_the_same_path() {
    for (target, path) in [
        ("http://x/page.css", "/page.css"),
        ("HTTPS://x:1", "/"),
        ("http://x?a", "/"),
    ] {
        let head = format!("GET {target} HTTP/1.1\r\nHost: x");
        assert_eq!(Head::parse(head.as_bytes()).unwrap().path, path);
    }
}

#[test]
fn a_head_not_of_the_form_is_refused() {
    for (head, status) in [
        ("", 400),
        ("GET /", 400),
        ("GET  / HTTP/1.1\r\nHost: x", 400),
        ("GE\tT / HTTP/1.1\r\nHost: x", 400),
        ("GET / FTP/1.1\r\nHost: x", 400),
        ("GET / HTTP/1.0\r\nHost: x", 505),
        ("GET / HTTP/1.1", 400),
        ("GET / HTTP/1.1\r\nHost: x\r\nHost: x", 400),
        ("GET / HTTP/1.1\r\nHost: x\r\nno colon", 400),
        ("GET / HTTP/1.1\r\nHost: x\r\nName : v", 400),
        ("GET / HTTP/1.1\r\nHost: x\r\n folded: v", 400),
        ("GET / HTTP/1.1\r\nHost: x\r\nA: b\0c", 400),
        ("POST / HTTP/1.1\r\nHost: x\r\nContent-Length: +1", 400),
        (
            "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 1\r\nContent-Length: 1",
            400,
        ),
        (
            "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 99999999999999999999",
            400,
        ),
        (
            "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 1\r\nTransfer-Encoding: chunked",
            400,
        ),
        ("POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: gzip", 501),
    ] {
        assert_eq!(status_of(head), status, "{head:?}");
    }
}

#[test]
fn two_requests_on_one_connection_are_read_one_after_the_other() {
    let mut wire = sent(
        b"\r\nPOST /a HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\n\r\nabc\
          GET /b HTTP/1.1\nHost: x\n\n",
    );
    let first = wire.head().unwrap();
    assert_eq!(
        (first.path.as_str(), first.body),
        ("/a", BodyLength::Bytes(3))
    );
    let body = wire.body(&first, 10).unwrap();
    assert_eq!((body.bytes.as_slice(), body.whole), (&b"abc"[..], true));
    assert_eq!(wire.head().unwrap().path, "/b");
    assert!(matches!(wire.head(), Err(NoHead::Ended)));
}

#[test]
fn of_a_body_above_its_limit_one_byte_more_is_read() {
    let chunked = "POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n\
                   3;a=b\r\nabc\r\n2\r\nde\r\n0\r\nT: v\r\n\r\n";
    let plain = "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\nabcde";
    for request in [chunked, plain] {
        for (limit, bytes) in [
            (9, "abcde"),
            (5, "abcde"),
            (4, "abcde"),
            (3, "abcd"),
            (1, "ab"),
        ] {
            let mut wire = sent(request.as_bytes());
            let head = wire.head().unwrap();
            let body = wire.body(&head, limit).unwrap();
            assert_eq!(body.bytes, bytes.as_bytes(), "{limit}");
            if limit >= 5 {
                assert!(body.whole);
            }
        }
    }
}

#[test]
fn chunks_not_of_their_form_are_refused_and_a_broken_body_ends() {
    for (body, malformed) in [
        ("x\r\n", true),
        ("\r\n", true),
        ("-1\r\n", true),
        ("ffffffffffffffffff\r\n", true),
        ("1\r\nabc\r\n", true),
        ("3\r\nab", false),
        ("3\r\nabc\r\n", false),
    ] {
        let request =
            format!("POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n{body}");
        let mut wire = sent(request.as_bytes());
        let head = wire.head().unwrap();
        let refused = matches!(wire.body(&head, 100).unwrap_err(), NoBody::Malformed);
        assert_eq!(refused, malformed, "{body:?}");
    }
}

#[test]
fn a_head_that_never_ends_is_refused() {
    let mut request = b"GET / HTTP/1.1\r\nHost: x\r\nA: ".to_vec();
    request.resize(super::HEAD_BYTES_MAX + 1, b'a');
    assert!(matches!(sent(&request).head(), Err(NoHead::Malformed(431))));
}

#[test]
fn only_json_in_utf_8_is_json() {
    let given = |types: &[&str]| {
        let types: Vec<_> = types.iter().map(|text| text.as_bytes().to_vec()).collect();
        is_json(types.iter().map(Vec::as_slice))
    };
    for json in [
        "application/json",
        "Application/JSON ; Charset=UTF-8",
        "application/json;charset=utf-8",
    ] {
        assert!(given(&[json]), "{json}");
    }
    for other in [
        "",
        "text/json",
        "application/json;",
        "application/json;charset=latin1",
        "application/json;charset=utf-8;a=b",
    ] {
        assert!(!given(&[other]), "{other}");
    }
    assert!(!given(&[]));
    assert!(!given(&["application/json", "application/json"]));
}

#[test]
fn a_date_is_written_as_http_has_it() {
    // RFC 9110 section 5.6.7 has the second; the others are the edges of a leap year.
    for (seconds, text) in [
        (0, "Thu, 01 Jan 1970 00:00:00 GMT"),
        (784_111_777, "Sun, 06 Nov 1994 08:49:37 GMT"),
        (951_782_400, "Tue, 29 Feb 2000 00:00:00 GMT"),
        (1_709_251_199, "Thu, 29 Feb 2024 23:59:59 GMT"),
        (1_735_689_599, "Tue, 31 Dec 2024 23:59:59 GMT"),
    ] {
        assert_eq!(date(seconds), text);
    }
}

#[test]
fn the_answer_to_a_head_has_the_length_and_not_the_body() {
    let response = Response::json(200, "{}".to_owned());
    let text = |for_head| String::from_utf8(response.bytes(for_head, false)).unwrap();
    assert!(text(true).contains("Content-Length: 2\r\n") && text(true).ends_with("\r\n\r\n"));
    assert!(text(false).ends_with("\r\n\r\n{}"));
}
