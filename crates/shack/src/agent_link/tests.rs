use wsjt_rust_settings::Json;

use super::{read_body, refused, version, AgentRequest, Body, Era, RpcRequest};
use crate::limits::mcp_endpoint::BODY_BYTES_MAX;

const ORIGIN: &str = "http://127.0.0.1:8073";

fn request(change: impl FnOnce(&mut AgentRequest)) -> Option<(u16, String)> {
    let mut request = AgentRequest {
        origin: ORIGIN.to_owned(),
        method: "POST".to_owned(),
        query: None,
        headers: headers(&[("content-type", "application/json")]),
        body: b"{}".to_vec(),
    };
    change(&mut request);
    refused(&request).map(|answer| {
        let body = String::from_utf8(answer.body).unwrap();
        (answer.status, body)
    })
}

fn headers(headers: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
    headers
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.as_bytes().to_vec()))
        .collect()
}

fn add(request: &mut AgentRequest, name: &str, value: &str) {
    request.headers.extend(headers(&[(name, value)]));
}

#[test]
fn the_first_check_of_the_endpoint_that_fails_refuses() {
    assert_eq!(request(|_| ()), None);
    assert_eq!(request(|r| add(r, "origin", ORIGIN)), None);
    assert_eq!(request(|r| r.body = vec![b' '; BODY_BYTES_MAX]), None);

    let get = request(|r| {
        r.method = "GET".to_owned();
        add(r, "origin", "http://x");
    });
    assert_eq!(get, Some((405, String::new())));
    let code_of = |change: &mut dyn FnMut(&mut AgentRequest)| {
        let (status, body) = request(|r| change(r)).unwrap();
        let code = body.split('"').nth(5).unwrap().to_owned();
        (status, code)
    };
    let forbidden = (403, "forbiddenOrigin".to_owned());
    assert_eq!(
        code_of(&mut |r| {
            add(r, "origin", "http://x");
            r.query = Some(String::new());
        }),
        forbidden
    );
    assert_eq!(
        code_of(&mut |r| {
            add(r, "origin", ORIGIN);
            add(r, "origin", ORIGIN);
        }),
        forbidden
    );
    assert_eq!(
        code_of(&mut |r| {
            r.query = Some(String::new());
            r.headers.clear();
        }),
        (400, "invalidRequest".to_owned())
    );
    assert_eq!(
        code_of(&mut |r| {
            r.headers.clear();
            r.body = vec![0; BODY_BYTES_MAX + 1];
        }),
        (415, "unsupportedMediaType".to_owned())
    );
    assert_eq!(
        code_of(&mut |r| r.body = vec![0; BODY_BYTES_MAX + 1]),
        (413, "requestTooLarge".to_owned())
    );
}

#[test]
fn a_body_that_is_no_request_is_refused_with_its_id() {
    for (body, id, code) in [
        ("{", "null", -32700),
        ("\u{1}", "null", -32700),
        ("[]", "null", -32600),
        (
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
            "null",
            -32600,
        ),
        (r#"{"id":1,"method":"ping"}"#, "1", -32600),
        (
            r#"{"jsonrpc":"1.0","id":"a","method":"ping"}"#,
            "\"a\"",
            -32600,
        ),
        (r#"{"jsonrpc":"2.0","id":1,"result":{}}"#, "1", -32600),
        (
            r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":1}"#,
            "1",
            -32600,
        ),
        (
            r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#,
            "null",
            -32600,
        ),
        (
            r#"{"jsonrpc":"2.0","id":null,"method":"notifications/x"}"#,
            "null",
            -32600,
        ),
        (r#"{"jsonrpc":"2.0","method":"ping"}"#, "null", -32600),
        (
            r#"{"jsonrpc":"2.0","id":1,"method":"ping","method":"ping"}"#,
            "1",
            -32600,
        ),
    ] {
        let (given, error) = read_body(body.as_bytes()).unwrap_err();
        assert_eq!((given.text().as_str(), error.code), (id, code), "{body}");
    }
}

#[test]
fn a_notification_is_taken_whatever_it_is() {
    let body = br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    assert_eq!(read_body(body).unwrap(), Body::Notification);
}

fn version_of(method: &str, params: &str, given: &[(&str, &str)]) -> Result<Era, i64> {
    let rpc = RpcRequest {
        id: Json::Null,
        method: method.to_owned(),
        params: Json::parse(params),
    };
    version(&rpc, &headers(given)).map_err(|error| error.code)
}

#[test]
fn the_version_of_a_request_follows_its_meta_and_its_headers() {
    let meta = |version: &str| {
        format!(
            r#"{{"name":"t","_meta":{{"io.modelcontextprotocol/protocolVersion":{version},"io.modelcontextprotocol/clientCapabilities":{{}}}}}}"#
        )
    };
    let no_capabilities = |version: &str| {
        format!(r#"{{"_meta":{{"io.modelcontextprotocol/protocolVersion":{version}}}}}"#)
    };
    let modern = meta("\"2026-07-28\"");
    let version = ("mcp-protocol-version", "2026-07-28");
    let method = ("mcp-method", "tools/call");
    let name = ("mcp-name", "t");
    let old = ("mcp-protocol-version", "2025-06-18");
    let other = ("mcp-protocol-version", "2024-11-05");
    for (rpc_method, params, given, era) in [
        (
            "tools/call",
            modern.as_str(),
            &[version, method, name][..],
            Ok(Era::Modern),
        ),
        ("tools/call", &modern, &[version, method], Err(-32020)),
        ("tools/call", &modern, &[version, name], Err(-32020)),
        ("tools/call", &modern, &[old, method, name], Err(-32020)),
        (
            "ping",
            &modern,
            &[version, ("mcp-method", "ping")],
            Ok(Era::Modern),
        ),
        ("initialize", &modern, &[], Err(-32020)),
        ("ping", &meta("1"), &[], Err(-32602)),
        ("ping", &meta("\"2025-06-18\""), &[old], Err(-32022)),
        (
            "ping",
            &no_capabilities("\"2026-07-28\""),
            &[version, ("mcp-method", "ping")],
            Err(-32602),
        ),
        (
            "ping",
            &no_capabilities("\"2025-06-18\""),
            &[old],
            Err(-32602),
        ),
        ("initialize", "{}", &[other], Ok(Era::Handshake)),
        ("ping", "{}", &[old], Ok(Era::Handshake)),
        ("ping", "{}", &[], Err(-32020)),
        ("ping", "{}", &[version], Err(-32020)),
        ("ping", "{}", &[other], Err(-32022)),
    ] {
        assert_eq!(
            version_of(rpc_method, params, given),
            era,
            "{params} {given:?}"
        );
    }
}

#[test]
fn a_modern_result_says_that_it_is_complete() {
    let server = format!(
        r#""_meta":{{"io.modelcontextprotocol/serverInfo":{{"name":"wsjt-rust","version":"{}"}}}}"#,
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(
        Era::Modern.result(vec![]).text(),
        format!(r#"{{"resultType":"complete",{server}}}"#)
    );
    assert_eq!(
        Era::Modern.listing(vec![]).text(),
        format!(r#"{{"resultType":"complete","ttlMs":0,"cacheScope":"private",{server}}}"#)
    );
    assert_eq!(Era::Handshake.result(vec![]).text(), "{}");
    assert_eq!(Era::Handshake.listing(vec![]).text(), "{}");
}
