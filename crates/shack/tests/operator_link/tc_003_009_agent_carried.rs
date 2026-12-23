//! TC-003-009: a request at the MCP endpoint handed to the agent link as it came, and its answer
//! back unchanged with AnswerHeaders ('CL-003-17').
//!
//! What the agent link answers is judged by a second AgentLink over the same UIs, given the
//! request as the operator link must hand it on.

use std::sync::Arc;

use wsjt_rust_shack::mcp_endpoint::{BODY_BYTES_MAX, PATH};
use wsjt_rust_shack::{AgentAnswer, AgentLink, LogUpload};

use crate::common::link::{assert_answer_headers, assert_refused, TestLink};
use crate::common::mcp::{agent_request, Rpc, Version};
use crate::common::web::{Answer, Request};
use crate::common::HANGS;

/// The agent link's own answer to the request as it came.
fn direct(link: &TestLink, request: &Request) -> AgentAnswer {
    let uis = link.uis.clone();
    let upload = Arc::new(LogUpload::new(uis.clone(), Arc::new(link.clock.clone())));
    let agent = AgentLink::new(uis, upload);
    let (give, take) = std::sync::mpsc::channel();
    let request = agent_request(request, &link.origin());
    agent.request(request, Box::new(move |a| give.send(a).expect("waits")));
    take.recv_timeout(HANGS).expect("the agent link answers")
}

/// The answer of the listener is the agent link's, with AnswerHeaders added.
#[track_caller]
fn assert_carried(answer: &Answer, agent: &AgentAnswer) {
    assert_eq!(answer.status, agent.status, "{answer:?}");
    assert_eq!(answer.body, agent.body);
    for (name, value) in &agent.headers {
        assert_eq!(answer.all(name), [value.as_str()], "{name}");
    }
    assert_answer_headers(answer);
}

// Proves: TC-003-009-P
#[test]
fn an_agents_request_is_carried_and_its_answer_comes_back_unchanged() {
    let link = TestLink::start();
    for rpc in [
        Rpc::new("ping", Version::Modern),
        Rpc::new("tools/list", Version::Handshake(1)),
        Rpc::notification("notifications/initialized", Version::Modern),
    ] {
        let request = rpc.request(None);
        assert_carried(&link.ask(&request), &direct(&link, &request));
    }
}

/// From a browser with the shack's origin, the operator link's own checks are not made: the agent
/// link answers what they would refuse.
// Proves: TC-003-009-P
// Factor: fromBrowser=true
#[test]
fn a_request_from_a_browser_is_judged_by_the_agent_link_alone() {
    let link = TestLink::start();
    let rpc = Rpc::new("ping", Version::Modern);
    let own = rpc.request(Some(&link.origin()));
    for request in [
        own.clone(),
        own.clone().instead("Content-Type", "text/plain"),
        own.clone().instead("Origin", "http://other.example"),
        own.clone().with("Content-Encoding", "gzip"),
        Request {
            target: format!("{PATH}?x=1"),
            ..own.clone()
        },
        Request {
            method: "GET".into(),
            ..own.clone()
        },
    ] {
        assert_carried(&link.ask(&request), &direct(&link, &request));
    }
}

/// bodyBytesMax bytes are handed on; of a longer body the agent link gets one byte more.
// Proves: TC-003-009-P
// Factor: oversize=true
#[test]
fn a_body_above_the_limit_is_handed_on_with_one_byte_more() {
    let link = TestLink::start();
    let rpc = Rpc::new("ping", Version::Modern);
    let base = rpc.request(None);
    let with_body = |size: usize| {
        let text = rpc.body_text();
        let padded = text.replacen('{', &format!("{{{}", " ".repeat(size - text.len())), 1);
        base.clone().body(padded)
    };
    let at_limit = with_body(BODY_BYTES_MAX);
    let answer = link.ask(&at_limit);
    assert_eq!(answer.status, 200);
    assert_carried(&answer, &direct(&link, &at_limit));
    let above = with_body(BODY_BYTES_MAX + 1);
    let answer = link.ask(&above);
    assert_eq!(answer.status, 413);
    assert_carried(&answer, &direct(&link, &above));
    let far_above = with_body(BODY_BYTES_MAX + 5000);
    let answer = link.ask(&far_above);
    let mut cut = far_above.clone();
    cut.body.truncate(BODY_BYTES_MAX + 1);
    assert_carried(&answer, &direct(&link, &cut));
}

/// A path with anything after the endpoint's is the operator link's own.
// Proves: TC-003-009-N
// Factor: pathExtended=true
#[test]
fn a_path_beyond_the_endpoints_is_the_operator_links_own() {
    let link = TestLink::start();
    let rpc = Rpc::new("ping", Version::Modern);
    for target in [format!("{PATH}/x"), format!("{PATH}/"), format!("{PATH}x")] {
        let request = Request {
            target,
            ..rpc.request(Some(&link.origin()))
        };
        assert_refused(&link.ask(&request), 404, "notFound", None);
    }
}
