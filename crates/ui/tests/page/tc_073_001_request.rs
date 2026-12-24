//! TC-073-001 'A request taken or refused' (CL-073-01), with the station's operating mode, a
//! request of the controls to the settings.

use crate::prelude::*;
use wsjt_rust_settings::{OperatingMode, WhatRuns};
use wsjt_rust_ui::{AnswerItem, OperatingModeRefused};

fn mode() -> String {
    a(&act("set_operating_mode"))
}

/// The base run: the request is given once; the value shows as changed only once its owner gives
/// it; nothing more shows in the result line.
// Proves: TC-073-001-P
#[test]
fn a_request_taken_is_given_once_and_its_value_shows_once_given() {
    let mut page = open_base();
    page.choose(&mode(), "ft4");
    let post = page.one_post();
    assert_eq!(post.name, "set_operating_mode");
    page.settle();
    assert_eq!(control_value(&mut page, &mode()).as_deref(), Some("ft8"));
    page.station(A, vec![StationValue::OperatingMode(OperatingMode::Ft4)]);
    page.settle();
    assert_eq!(control_value(&mut page, &mode()).as_deref(), Some("ft4"));
    assert_eq!(page.text(&result_a()).unwrap_or_default(), "");
    page.advance(60_000);
    assert_eq!(page.posts().len(), 1, "never given again by itself");
}

// Proves: TC-073-001-N
// Factor: outcome=refused
#[test]
fn a_refused_request_shows_its_refusal_in_the_result_line() {
    let mut page = open_base();
    let refused = AnswerItem::OperatingModeRefused(OperatingModeRefused {
        what_runs: WhatRuns::Qso,
    });
    answer_with(&mut page, "set_operating_mode", &refused);
    page.choose(&mode(), "ft4");
    page.one_post();
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&result_a())),
        "the refusal shows",
    );
    let (_, body) = answer_body(&refused);
    let text = page.shown_text(&result_a());
    if let Some(Json::String(message)) = member(&body, "message") {
        assert!(text.contains(message.as_str()), "{text}");
    }
    assert_eq!(control_value(&mut page, &mode()).as_deref(), Some("ft8"));
    assert_eq!(page.posts().len(), 1);
}

// Proves: TC-073-001-N
// Factor: outcome=noAnswer
#[test]
fn a_request_whose_link_fails_shows_no_answer_and_is_not_given_again() {
    let mut page = open_base();
    page.no_answer("set_operating_mode");
    page.choose(&mode(), "ft4");
    page.one_post();
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&result_a())),
        "no answer shows",
    );
    assert_eq!(page.shown_text(&result_a()), "No answer from the server");
    page.eval("__wsjtRust.lose()");
    page.advance(60_000);
    page.wait(
        "__wsjtRust.records.sockets.length >= 2",
        "the page opens a new socket",
    );
    page.eval("__wsjtRust.open()");
    page.give_opening(&Opening::new(shack_base(), station_base(A)));
    page.settle();
    assert_eq!(
        page.posts().len(),
        1,
        "still one request after a new socket"
    );
    assert_eq!(
        page.shown_text(&result_a()),
        "No answer from the server",
        "until the next request"
    );
}

/// An answer that is none of the operator link's own forms.
// Proves: TC-073-001-N
// Factor: outcome=refused; without a message, from the requirement
#[test]
fn a_refusal_without_a_message_is_told_as_one_of_the_server() {
    let mut page = open_base();
    let body = object(vec![("v", Json::Number("1".into()))]);
    page.answer("set_operating_mode", 500, body);
    page.choose(&mode(), "ft4");
    page.one_post();
    let shown = page.shown_text(&result_a());
    assert!(shown.contains("server"), "{shown}");
    let lower = shown.to_lowercase();
    assert!(!lower.contains("shack") && !lower.contains("program"));
}
