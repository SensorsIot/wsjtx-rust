//! TC-020-005: the MCP endpoint on the operator link's listener, its versions and its refusals in
//! the order of their checks ('CL-012-01').

use wsjt_rust_shack::mcp_endpoint::{BODY_BYTES_MAX, PATH, SERVER_NAME};
use wsjt_rust_shack::protocol_versions::{HANDSHAKE, MODERN};
use wsjt_rust_ui::ShackValue;

use crate::common::json::Json;
use crate::common::link::{assert_answer_headers, TestLink};
use crate::common::mcp::{
    as_agent_answer, body_json, result, rpc_error, Rpc, Version, HEADERS_DIFFER, INVALID_PARAMS,
    INVALID_REQUEST, METHOD_HEADER, METHOD_NOT_FOUND, PARSE_ERROR, SERVER_INFO_KEY, VERSION_HEADER,
    VERSION_NOT_OFFERED,
};
use crate::common::web::{Answer, Request};

const NEW: Version = Version::Modern;
const OLD: Version = Version::Handshake(0);

/// The answer of the endpoint to the request from the shack's own origin.
fn ask(link: &TestLink, rpc: &Rpc) -> Answer {
    link.ask(&rpc.request(Some(&link.origin())))
}

/// Of the fields of the agent link: Content-Type on an answer with a body, nothing of a session.
#[track_caller]
fn assert_fields(answer: &Answer) {
    assert_answer_headers(answer);
    if !answer.body.is_empty() {
        assert_eq!(answer.one("Content-Type"), "application/json");
    }
    assert!(answer.all("Mcp-Session-Id").is_empty());
    assert!(answer
        .all("Content-Type")
        .iter()
        .all(|t| !t.contains("event-stream")));
}

/// A refusal of the checks before JSON-RPC: its status and its code, in one JSON object.
#[track_caller]
fn assert_endpoint_refusal(answer: &Answer, status: u16, code: &str) {
    assert_eq!(answer.status, status, "{answer:?}");
    assert_fields(answer);
    let text = answer.text();
    assert!(matches!(body_json(text.as_bytes()), Json::Object(_)));
    assert!(text.contains(&format!("\"{code}\"")), "{text}");
}

/// The endpoint's name and the program's version, as a result names its server.
#[track_caller]
fn assert_server_info(mut info: Json) {
    assert_eq!(info.at(&["name"]).clone(), Json::text(SERVER_NAME));
    assert!(matches!(info.at(&["version"]), Json::Text(v) if !v.is_empty()));
}

/// A result of the modern version: resultType "complete" and serverInfo in its _meta.
#[track_caller]
fn assert_modern_result(result: &Json) {
    let mut result = result.clone();
    assert_eq!(
        result.at(&["resultType"]).clone(),
        Json::text("complete"),
        "{result:?}"
    );
    assert_server_info(result.at(&["_meta", SERVER_INFO_KEY]).clone());
}

/// A result of an offered version other than the modern one: no resultType and no _meta.
#[track_caller]
fn assert_handshake_result(result: &Json) {
    let mut result = result.clone();
    let members = result.members();
    assert!(!members.contains_key("resultType"), "{members:?}");
    assert!(!members.contains_key("_meta"), "{members:?}");
}

/// The code of a refusal as a version not offered, with its data: the versions offered in their
/// order and the version the request named.
#[track_caller]
fn assert_version_not_offered(answer: &Answer, requested: &str) {
    assert_eq!(answer.status, 400, "{answer:?}");
    let mut json = body_json(&answer.body);
    let mut error = json.at(&["error"]).clone();
    assert_eq!(
        error.at(&["code"]).clone(),
        Json::Number(VERSION_NOT_OFFERED.to_string())
    );
    let supported = [MODERN, HANDSHAKE[0], HANDSHAKE[1]]
        .map(Json::text)
        .to_vec();
    assert_eq!(
        error.at(&["data", "supported"]).clone(),
        Json::Array(supported)
    );
    assert_eq!(
        error.at(&["data", "requested"]).clone(),
        Json::text(requested)
    );
}

// ---------------------------------------------------------------------------------------------
// Answered.

// Proves: TC-020-005-P
// Factor: version=modern
// Factor: method=toolsCall
#[test]
fn a_tools_call_of_the_modern_version_is_answered() {
    let link = TestLink::start();
    let answer = ask(&link, &Rpc::read("radio_list", None, NEW));
    assert_fields(&answer);
    let mut result = result(&as_agent_answer(&answer));
    assert_eq!(result.at(&["isError"]).clone(), Json::Bool(false));
    assert_modern_result(&result);
}

/// Without an Origin it passes, as with the shack's own; an Authorization is not read.
// Proves: TC-020-005-P
#[test]
fn a_request_without_origin_passes_and_no_authorization_is_asked() {
    let link = TestLink::start();
    let rpc = Rpc::read("radio_list", None, NEW).with("Authorization", "Bearer nothing");
    let answer = link.ask(&rpc.request(None));
    result(&as_agent_answer(&answer));
}

// Proves: TC-020-005-P
// Factor: version=handshake
// Factor: method=toolsCall
#[test]
fn a_tools_call_of_each_handshake_version_is_answered() {
    let link = TestLink::start();
    for at in 0..HANDSHAKE.len() {
        let answer = ask(
            &link,
            &Rpc::read("radio_list", None, Version::Handshake(at)),
        );
        assert_handshake_result(&result(&as_agent_answer(&answer)));
    }
}

/// server/discover: the versions in their order, the tools that do not change, the name and the
/// instructions with the shack's callsign.
// Proves: TC-020-005-P
// Factor: method=discover
#[test]
fn discover_lists_the_versions_in_their_order_and_names_the_shack() {
    let link = TestLink::start();
    link.uis.shack_value(ShackValue::Callsign("K1ABC".into()));
    let answer = ask(&link, &Rpc::new("server/discover", NEW));
    let result = result(&as_agent_answer(&answer));
    let text = result.write();
    let places: Vec<usize> = [MODERN, HANDSHAKE[0], HANDSHAKE[1]]
        .iter()
        .map(|v| {
            text.find(&format!("\"{v}\""))
                .unwrap_or_else(|| panic!("{v}: {text}"))
        })
        .collect();
    assert!(places[0] < places[1] && places[1] < places[2], "{text}");
    assert_modern_result(&result);
    assert!(
        !result.clone().members().contains_key("serverInfo"),
        "serverInfo under _meta, not at the top: {text}"
    );
    assert_names_the_shack(result);
}

/// The capabilities and the instructions with the shack's callsign.
#[track_caller]
fn assert_names_the_shack(mut result: Json) {
    let tools = result.at(&["capabilities", "tools"]).clone();
    assert_eq!(
        tools.clone().at(&["listChanged"]).clone(),
        Json::Bool(false)
    );
    let Json::Text(instructions) = result.at(&["instructions"]).clone() else {
        panic!("instructions");
    };
    assert!(instructions.contains("K1ABC"), "{instructions}");
}

/// A modern ping gives resultType and serverInfo alone; one of another offered version an
/// empty object.
// Proves: TC-020-005-P
// Factor: method=ping
#[test]
fn a_ping_is_answered_in_each_version() {
    let link = TestLink::start();
    let mut modern = result(&as_agent_answer(&ask(&link, &Rpc::new("ping", NEW))));
    assert_modern_result(&modern);
    let keys: Vec<String> = modern.members().keys().cloned().collect();
    assert_eq!(keys, ["_meta", "resultType"], "these two alone");
    let meta: Vec<String> = modern.at(&["_meta"]).members().keys().cloned().collect();
    assert_eq!(meta, [SERVER_INFO_KEY]);
    for version in [OLD, Version::Handshake(1)] {
        let answer = ask(&link, &Rpc::new("ping", version));
        assert_eq!(
            result(&as_agent_answer(&answer)),
            Json::read("{}"),
            "{version:?}"
        );
    }
}

/// A notification is answered 202 without a body, whatever its version and its headers.
// Proves: TC-020-005-P
// Factor: method=notification
#[test]
fn a_notification_is_202_without_a_body_whatever_its_headers() {
    let link = TestLink::start();
    let mut bare = Rpc::notification("notifications/initialized", OLD);
    bare.bare = true;
    for rpc in [
        Rpc::notification("notifications/initialized", NEW),
        Rpc::notification("notifications/cancelled", OLD),
        Rpc::notification("notifications/initialized", NEW).with(VERSION_HEADER, "1999-01-01"),
        bare,
    ] {
        let answer = ask(&link, &rpc);
        assert_eq!(answer.status, 202, "{rpc:?}");
        assert!(answer.body.is_empty());
        assert_answer_headers(&answer);
    }
    link.uis.assert_no_request();
}

/// A request without id whose method is no notification's is an Invalid Request with id null.
// Proves: TC-020-005-N
// Factor: method=notification
#[test]
fn a_request_without_id_of_another_method_is_invalid() {
    let link = TestLink::start();
    let answer = ask(&link, &Rpc::notification("tools/list", NEW));
    let (code, id) = rpc_error(&as_agent_answer(&answer), 400);
    assert_eq!((code, id), (INVALID_REQUEST, Json::Null));
}

// Proves: TC-020-005-P
// Factor: method=initialize
// Factor: version=handshake
#[test]
fn initialize_is_answered_with_the_handshake_version_it_asks_for() {
    let link = TestLink::start();
    link.uis.shack_value(ShackValue::Callsign("K1ABC".into()));
    for version in HANDSHAKE {
        let mut rpc = Rpc::new("initialize", OLD);
        rpc.params = format!(
            r#""protocolVersion":"{version}","capabilities":{{}},"clientInfo":{{"name":"t","version":"1"}}"#
        );
        // Its headers do not count.
        rpc.bare = true;
        let rpc = rpc.with(VERSION_HEADER, MODERN);
        let mut result = result(&as_agent_answer(&ask(&link, &rpc)));
        assert_eq!(result.at(&["protocolVersion"]).clone(), Json::text(version));
        assert_handshake_result(&result);
        assert_server_info(result.at(&["serverInfo"]).clone());
        assert_names_the_shack(result);
    }
}

// Proves: TC-020-005-P
// Factor: method=initializeOther
// Factor: version=handshake
#[test]
fn initialize_of_another_version_is_answered_with_the_first_handshake_one() {
    let link = TestLink::start();
    for asked in ["2024-11-05", MODERN, "nonsense"] {
        let mut rpc = Rpc::new("initialize", OLD);
        rpc.params = format!(
            r#""protocolVersion":"{asked}","capabilities":{{}},"clientInfo":{{"name":"t","version":"1"}}"#
        );
        let mut result = result(&as_agent_answer(&ask(&link, &rpc)));
        assert_eq!(
            result.at(&["protocolVersion"]).clone(),
            Json::text(HANDSHAKE[0]),
            "{asked}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// The refusals, in the order of their checks.

// Proves: TC-020-005-N
// Factor: refusal=notPost
#[test]
fn a_method_other_than_post_is_405_with_allow_post() {
    let link = TestLink::start();
    for method in ["GET", "PUT", "DELETE"] {
        let request = Request {
            method: method.into(),
            ..Rpc::new("ping", NEW).request(None)
        };
        let answer = link.ask(&request);
        assert_eq!(answer.status, 405, "{method}");
        assert_eq!(answer.one("Allow"), "POST");
        assert!(answer.body.is_empty());
        assert!(answer.all("Content-Type").is_empty());
    }
}

// Proves: TC-020-005-N
// Factor: refusal=otherOrigin
#[test]
fn an_origin_other_than_the_shacks_is_forbidden() {
    let link = TestLink::start();
    let own = link.origin();
    let rpc = Rpc::new("ping", NEW);
    for request in [
        rpc.request(Some("http://other.example")),
        rpc.request(Some(&own.to_uppercase())),
        rpc.request(Some(&own)).with("Origin", &own),
        rpc.request(Some("null")),
    ] {
        assert_endpoint_refusal(&link.ask(&request), 403, "forbiddenOrigin");
    }
}

// Proves: TC-020-005-N
// Factor: refusal=withQuery
#[test]
fn a_request_with_a_query_also_an_empty_one_is_invalid() {
    let link = TestLink::start();
    for target in [format!("{PATH}?"), format!("{PATH}?a=1")] {
        let request = Request {
            target,
            ..Rpc::new("ping", NEW).request(Some(&link.origin()))
        };
        assert_endpoint_refusal(&link.ask(&request), 400, "invalidRequest");
    }
}

// Proves: TC-020-005-N
// Factor: refusal=otherContentType
#[test]
fn a_content_type_other_than_json_is_unsupported() {
    let link = TestLink::start();
    let rpc = Rpc::new("ping", NEW);
    let base = rpc.request(Some(&link.origin()));
    for request in [
        base.clone().without("Content-Type"),
        base.clone().instead("Content-Type", "text/plain"),
        base.clone()
            .instead("Content-Type", "application/json;charset=latin1"),
        base.clone().instead("Content-Type", "application/jsonx"),
    ] {
        assert_endpoint_refusal(&link.ask(&request), 415, "unsupportedMediaType");
    }
    for passing in [
        "APPLICATION/JSON",
        "application/json;charset=utf-8",
        " application/json ; Charset=UTF-8 ",
    ] {
        let answer = link.ask(&base.clone().instead("Content-Type", passing));
        result(&as_agent_answer(&answer));
    }
}

/// bodyBytesMax is taken, one byte more refused.
// Proves: TC-020-005-N
// Factor: refusal=bodyTooLarge
#[test]
fn a_body_above_body_bytes_max_is_too_large() {
    let link = TestLink::start();
    let padded = |size: usize| {
        let mut rpc = Rpc::new("ping", NEW);
        let text = rpc.body_text();
        let pad = size - text.len();
        let body = text.replacen('{', &format!("{{{}", " ".repeat(pad)), 1);
        assert_eq!(body.len(), size);
        rpc.raw_body = Some(body.into_bytes());
        rpc
    };
    result(&as_agent_answer(&ask(&link, &padded(BODY_BYTES_MAX))));
    let above = ask(&link, &padded(BODY_BYTES_MAX + 1));
    assert_endpoint_refusal(&above, 413, "requestTooLarge");
}

// Proves: TC-020-005-N
// Factor: refusal=notJsonRpc
#[test]
fn a_body_that_is_no_json_rpc_message_is_refused_as_json_rpc_says() {
    let link = TestLink::start();
    let rows: [(&str, i64, Json); 5] = [
        ("not json", PARSE_ERROR, Json::Null),
        ("[]", INVALID_REQUEST, Json::Null),
        (
            r#"{"jsonrpc":"1.0","id":7,"method":"ping"}"#,
            INVALID_REQUEST,
            Json::Number("7".into()),
        ),
        (
            r#"{"jsonrpc":"2.0","id":"a","method":5}"#,
            INVALID_REQUEST,
            Json::text("a"),
        ),
        (
            r#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#,
            INVALID_REQUEST,
            Json::Null,
        ),
    ];
    for (body, code, id) in rows {
        let mut rpc = Rpc::new("ping", NEW);
        rpc.raw_body = Some(body.as_bytes().to_vec());
        let answer = ask(&link, &rpc);
        assert_eq!(
            rpc_error(&as_agent_answer(&answer), 400),
            (code, id),
            "{body}"
        );
    }
}

/// With the version in _meta: absent as a string is invalid params.
// Proves: TC-020-005-N
// Factor: refusal=noMetaVersion
#[test]
fn a_meta_version_that_is_no_string_is_invalid_params() {
    let link = TestLink::start();
    let mut rpc = Rpc::new("ping", NEW);
    let key = crate::common::mcp::META_KEY;
    rpc.raw_body = Some(
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"ping","params":{{"_meta":{{"{key}":5}}}}}}"#)
            .into_bytes(),
    );
    let answer = ask(&link, &rpc);
    assert_eq!(rpc_error(&as_agent_answer(&answer), 400).0, INVALID_PARAMS);
}

/// A version not offered: answered with the versions offered.
// Proves: TC-020-005-N
// Factor: refusal=versionNotOffered
#[test]
fn a_version_not_offered_is_refused_with_the_versions_offered() {
    let link = TestLink::start();
    let mut in_meta = Rpc::new("ping", NEW);
    in_meta.raw_body = Some(
        in_meta
            .body_text()
            .replace(MODERN, "2099-01-01")
            .into_bytes(),
    );
    let in_meta = in_meta.with(VERSION_HEADER, "2099-01-01");
    let mut in_header = Rpc::new("ping", OLD);
    in_header.bare = true;
    let in_header = in_header.with(VERSION_HEADER, "2024-11-05");
    for (rpc, requested) in [(in_meta, "2099-01-01"), (in_header, "2024-11-05")] {
        assert_version_not_offered(&ask(&link, &rpc), requested);
    }
}

/// With the version in _meta and no client capabilities there: invalid params, status 400.
// Proves: TC-020-005-N
// Factor: refusal=noClientCapabilities
#[test]
fn a_modern_request_without_client_capabilities_is_invalid_params() {
    let link = TestLink::start();
    for method in ["ping", "tools/list", "server/discover"] {
        let mut rpc = Rpc::new(method, NEW);
        rpc.no_capabilities = true;
        let answer = ask(&link, &rpc);
        assert_eq!(
            rpc_error(&as_agent_answer(&answer), 400).0,
            INVALID_PARAMS,
            "{method}"
        );
    }
    link.uis.assert_no_request();
}

/// Headers that do not match the body; an absent value differs from a present one.
// Proves: TC-020-005-N
// Factor: refusal=headersDiffer
#[test]
fn headers_that_do_not_match_are_refused() {
    let link = TestLink::start();
    let modern = |rpc: Rpc| {
        let mut rpc = rpc;
        rpc.bare = true;
        rpc
    };
    let call = Rpc::read("radio_list", None, NEW);
    let rows = [
        // Another version in the header.
        modern(call.clone())
            .with(VERSION_HEADER, HANDSHAKE[0])
            .with(METHOD_HEADER, "tools/call")
            .with(crate::common::mcp::NAME_HEADER, "wsjt_rust_read"),
        // No method header.
        modern(call.clone())
            .with(VERSION_HEADER, MODERN)
            .with(crate::common::mcp::NAME_HEADER, "wsjt_rust_read"),
        // Another tool's name.
        modern(call.clone())
            .with(VERSION_HEADER, MODERN)
            .with(METHOD_HEADER, "tools/call")
            .with(crate::common::mcp::NAME_HEADER, "wsjt_rust_shack"),
        // Another method.
        modern(call)
            .with(VERSION_HEADER, MODERN)
            .with(METHOD_HEADER, "tools/list")
            .with(crate::common::mcp::NAME_HEADER, "wsjt_rust_read"),
    ];
    for rpc in rows {
        let answer = ask(&link, &rpc);
        assert_eq!(
            rpc_error(&as_agent_answer(&answer), 400).0,
            HEADERS_DIFFER,
            "{rpc:?}"
        );
    }
    // Without the version in _meta: a request with no header, or with the modern version in it.
    let mut handshake = Rpc::new("tools/list", OLD);
    handshake.bare = true;
    let answer = ask(&link, &handshake);
    assert_eq!(rpc_error(&as_agent_answer(&answer), 400).0, HEADERS_DIFFER);
    let handshake = handshake.with(VERSION_HEADER, MODERN);
    let answer = ask(&link, &handshake);
    assert_eq!(rpc_error(&as_agent_answer(&answer), 400).0, HEADERS_DIFFER);
    link.uis.assert_no_request();
}

/// A method not found: 404 in the modern version, 200 in another offered one; discover is a
/// method of the modern version alone.
// Proves: TC-020-005-N
// Factor: refusal=methodNotFound
#[test]
fn a_method_not_found_is_404_modern_and_200_handshake() {
    let link = TestLink::start();
    let answer = ask(&link, &Rpc::new("resources/list", NEW));
    assert_eq!(
        rpc_error(&as_agent_answer(&answer), 404).0,
        METHOD_NOT_FOUND
    );
    for method in ["resources/list", "server/discover"] {
        let answer = ask(&link, &Rpc::new(method, OLD));
        assert_eq!(
            rpc_error(&as_agent_answer(&answer), 200).0,
            METHOD_NOT_FOUND
        );
    }
}

/// Every two neighbouring checks that both apply: the first decides.
// Proves: TC-020-005-N
#[test]
fn of_two_neighbouring_checks_the_first_decides() {
    let link = TestLink::start();
    let rpc = Rpc::new("ping", NEW);
    let base = rpc.request(Some(&link.origin()));
    // 1 and 2.
    let get = Request {
        method: "GET".into(),
        ..base.clone().instead("Origin", "http://x")
    };
    assert_eq!(link.ask(&get).status, 405);
    // 2 and 3.
    let both = Request {
        target: format!("{PATH}?a"),
        ..base.clone().instead("Origin", "http://x")
    };
    assert_endpoint_refusal(&link.ask(&both), 403, "forbiddenOrigin");
    // 3 and 4.
    let both = Request {
        target: format!("{PATH}?a"),
        ..base.clone().instead("Content-Type", "text/plain")
    };
    assert_endpoint_refusal(&link.ask(&both), 400, "invalidRequest");
    // 4 and 5.
    let both = base
        .clone()
        .instead("Content-Type", "text/plain")
        .body(vec![b' '; BODY_BYTES_MAX + 1]);
    assert_endpoint_refusal(&link.ask(&both), 415, "unsupportedMediaType");
    // 5 and 6.
    let both = base.clone().body(vec![b'x'; BODY_BYTES_MAX + 1]);
    assert_endpoint_refusal(&link.ask(&both), 413, "requestTooLarge");
    // 6 and 7: no JSON-RPC 2.0, and a version not offered in the header.
    let mut no_rpc = Rpc::new("ping", NEW).with(VERSION_HEADER, "2099-01-01");
    no_rpc.raw_body = Some(br#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#.to_vec());
    let answer = ask(&link, &no_rpc);
    assert_eq!(rpc_error(&as_agent_answer(&answer), 400).0, INVALID_REQUEST);
    // 7 and 8: a version not offered and a method not found.
    let mut both = Rpc::new("resources/list", NEW);
    both.raw_body = Some(both.body_text().replace(MODERN, "2099-01-01").into_bytes());
    assert_version_not_offered(&ask(&link, &both), "2099-01-01");
    // Within 7, with the version in _meta: a version not offered before headers that differ.
    let mut both = Rpc::new("ping", NEW);
    both.bare = true;
    both.raw_body = Some(both.body_text().replace(MODERN, "2099-01-01").into_bytes());
    let both = both.with(VERSION_HEADER, HANDSHAKE[1]);
    assert_version_not_offered(&ask(&link, &both), "2099-01-01");
    // Within 7, with the version in _meta: no client capabilities before a version not offered.
    let mut both = Rpc::new("ping", NEW);
    both.no_capabilities = true;
    both.bare = true;
    both.raw_body = Some(both.body_text().replace(MODERN, "2099-01-01").into_bytes());
    let answer = ask(&link, &both);
    assert_eq!(rpc_error(&as_agent_answer(&answer), 400).0, INVALID_PARAMS);
}
