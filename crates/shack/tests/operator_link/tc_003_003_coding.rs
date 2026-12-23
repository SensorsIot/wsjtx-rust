//! TC-003-003: the files of the BrowserPage coded with gzip where the request selects it, and
//! every other answer without a coding ('CL-003-09').

use wsjt_rust_ui::{PageFile, PAGE_FILES};

use crate::common::gzip::gunzip;
use crate::common::link::{assert_answer_headers, TestLink};
use crate::common::web::{Answer, Request};

/// A file of the BrowserPage that is not its manifest.
fn script() -> &'static PageFile {
    let mut files = PAGE_FILES.iter();
    files
        .find(|f| f.name == "page.mjs")
        .expect("page.mjs is a file of the BrowserPage")
}

fn get(link: &TestLink, target: &str, accept: Option<&str>) -> Answer {
    let mut request = Request::get(target);
    if let Some(accept) = accept {
        request = request.with("Accept-Encoding", accept);
    }
    link.ask(&request)
}

#[track_caller]
fn assert_coded(answer: &Answer, file: &PageFile) {
    assert_eq!(answer.status, 200);
    assert_answer_headers(answer);
    assert_eq!(answer.one("Content-Encoding"), "gzip");
    assert_eq!(answer.one("Content-Type"), file.content_type);
    let vary = answer.all("Vary").join(",").to_ascii_lowercase();
    assert!(vary.contains("accept-encoding"), "{vary}");
    // A length is the coded body's, never the uncoded one's.
    for length in answer.all("Content-Length") {
        assert_eq!(length, answer.body.len().to_string());
    }
    assert_eq!(gunzip(&answer.body), file.bytes, "{}", file.name);
}

#[track_caller]
fn assert_not_coded(answer: &Answer) {
    assert!(answer.all("Content-Encoding").is_empty(), "{answer:?}");
}

// Proves: TC-003-003-P
#[test]
fn every_file_goes_with_gzip_where_the_request_gives_it() {
    let link = TestLink::start();
    for file in PAGE_FILES
        .iter()
        .filter(|f| !f.name.ends_with(".webmanifest"))
    {
        let answer = get(&link, &format!("/{}", file.name), Some("gzip"));
        assert_coded(&answer, file);
    }
}

/// gzip by name or by *, with a weight above 0 and at least that of identity; identity 1 unless
/// named or * names it.
// Proves: TC-003-003-P
// Factor: acceptEncoding=gzip
#[test]
fn gzip_is_selected_by_its_weight_against_identity() {
    let link = TestLink::start();
    let target = format!("/{}", script().name);
    for accept in [
        "gzip, deflate, br",
        "GZIP",
        "*",
        "gzip;q=1.0",
        "gzip;q=0.5, identity;q=0.5",
        "gzip;q=0.001, identity;q=0",
        "*;q=0.5",
        "br;q=1, *;q=0.2, identity;q=0.1",
    ] {
        assert_coded(&get(&link, &target, Some(accept)), script());
    }
}

// Proves: TC-003-003-N
// Factor: acceptEncoding=notChosen
#[test]
fn gzip_not_chosen_leaves_the_file_without_a_coding() {
    let link = TestLink::start();
    let target = format!("/{}", script().name);
    for accept in [
        "gzip;q=0",
        "gzip;q=0.5",
        "gzip;q=0.4, identity;q=0.5",
        "*;q=0",
        "br, deflate",
        "identity",
    ] {
        let answer = get(&link, &target, Some(accept));
        assert_eq!(answer.status, 200, "{accept}");
        assert_not_coded(&answer);
        assert_eq!(answer.body, script().bytes, "{accept}");
    }
}

// Proves: TC-003-003-N
// Factor: acceptEncoding=neither
#[test]
fn a_request_without_accept_encoding_gets_the_file_uncoded() {
    let link = TestLink::start();
    let answer = get(&link, &format!("/{}", script().name), None);
    assert_not_coded(&answer);
    assert_eq!(answer.body, script().bytes);
}

/// The BrowserPage itself, its manifest, the export and the radio list go uncoded.
// Proves: TC-003-003-N
// Factor: answer=other
#[test]
fn every_other_answer_goes_without_a_coding() {
    let link = TestLink::start();
    for target in ["/", "/manifest.webmanifest", "/shack/radio_list"] {
        let answer = get(&link, target, Some("gzip"));
        assert_eq!(answer.status, 200, "{target}");
        assert_not_coded(&answer);
    }
    let export = link
        .post_of("/shack/export_log", r#"{"v":1}"#)
        .with("Accept-Encoding", "gzip");
    let answer = link.ask(&export);
    assert_eq!(answer.status, 200);
    assert_not_coded(&answer);
    let refused = get(&link, "/no_such_file.js", Some("gzip"));
    assert_eq!(refused.status, 404);
    assert_not_coded(&refused);
}
