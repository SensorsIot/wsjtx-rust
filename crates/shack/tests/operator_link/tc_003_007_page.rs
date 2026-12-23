//! TC-003-007: the BrowserPage, its files and its manifest served, with the program's build and
//! its commit ('CL-003-16').

use wsjt_rust_shack::{client_build, source_commit};
use wsjt_rust_ui::{BUILD_PLACE, INDEX, PAGE_FILES};

use crate::common::json::Json;
use crate::common::link::{assert_answer_headers, Setup, TestLink, COMMIT};
use crate::common::{TestClock, TestFolder, T0};

/// The value of data-build of the page's body.
#[track_caller]
fn data_build(page: &str) -> String {
    let (_, after) = page.split_once("data-build=\"").expect("data-build");
    let (build, _) = after.split_once('"').expect("its end");
    build.into()
}

// Proves: TC-003-007-P
// Factor: served=page
#[test]
fn the_page_carries_the_build_the_socket_names_and_the_commit() {
    let link = TestLink::start();
    let answer = link.get("/");
    assert_eq!(answer.status, 200);
    assert_answer_headers(&answer);
    assert_eq!(answer.one("Content-Type"), INDEX.content_type);
    assert_eq!(answer.one("x-wsjt-rust-source-commit"), COMMIT);
    let page = answer.text();
    let build = data_build(page);
    assert_eq!(build.len(), client_build::HEX_DIGITS, "{build}");
    assert!(
        build.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
        "{build}"
    );
    // The page as built in, with the build in its place and nothing else changed.
    let index = std::str::from_utf8(INDEX.bytes).expect("a text");
    assert!(index.contains(BUILD_PLACE));
    assert_eq!(page, index.replacen(BUILD_PLACE, &build, 1));
    let (_, title) = page.split_once("<title>").expect("a title");
    let (title, _) = title.split_once("</title>").expect("its end");
    assert!(title.contains("wsjt-rust"), "the program's name: {title}");

    let socket = link.socket();
    let mut status = socket.message();
    assert_eq!(status.at(&["type"]).clone(), Json::text("station.status"));
    assert_eq!(status.at(&["build"]).clone(), Json::text(&build));
    assert!(matches!(status.at(&["version"]), Json::Text(v) if !v.is_empty()));
}

/// The page holds no value of a station: it is the same whatever the stations show.
// Proves: TC-003-007-P
// Factor: served=page
#[test]
fn the_page_is_the_same_whatever_the_stations_show() {
    let link = TestLink::start();
    let before = link.get("/").body;
    link.uis.value(
        wsjt_rust_settings::StationLetter::A,
        wsjt_rust_ui::StationValue::Band(Some("20m".into())),
    );
    assert_eq!(link.get("/").body, before);
    assert_eq!(link.get("/").all("x-wsjt-rust-source-commit").len(), 1);
}

// Proves: TC-003-007-P
// Factor: served=file
#[test]
fn every_file_is_served_as_built_in() {
    let link = TestLink::start();
    for file in PAGE_FILES {
        let answer = link.get(&format!("/{}", file.name));
        assert_eq!(answer.status, 200, "{}", file.name);
        assert_answer_headers(&answer);
        assert_eq!(
            answer.one("Content-Type"),
            file.content_type,
            "{}",
            file.name
        );
        assert_eq!(answer.body, file.bytes, "{}", file.name);
    }
}

/// A start or a scope relative to the origin stands for the origin's own.
fn resolved(origin: &str, url: &Json) -> String {
    let Json::Text(url) = url else {
        panic!("a URL: {url:?}");
    };
    match url.strip_prefix('/') {
        Some(path) => format!("{origin}/{path}"),
        None => url.trim_end_matches('/').to_string() + "/",
    }
}

// Proves: TC-003-007-P
// Factor: served=manifest
#[test]
fn the_manifest_names_the_shack_its_icons_its_origin_and_standalone() {
    let link = TestLink::start();
    let answer = link.get("/manifest.webmanifest");
    assert_eq!(answer.status, 200);
    let mut manifest = answer.json();
    let Json::Text(name) = manifest.at(&["name"]).clone() else {
        panic!("its name");
    };
    assert!(name.contains("wsjt-rust"), "the program's name: {name}");
    assert_eq!(manifest.at(&["display"]).clone(), Json::text("standalone"));
    let root = format!("{}/", link.origin());
    assert_eq!(resolved(&link.origin(), manifest.at(&["start_url"])), root);
    assert_eq!(resolved(&link.origin(), manifest.at(&["scope"])), root);
    let Json::Array(icons) = manifest.at(&["icons"]).clone() else {
        panic!("its icons");
    };
    let mut named: Vec<String> = Vec::new();
    for mut icon in icons {
        let Json::Text(src) = icon.at(&["src"]).clone() else {
            panic!("a src");
        };
        named.push(src.trim_start_matches('/').to_string());
        // Each icon it names is served.
        assert_eq!(link.get(&format!("/{}", named.last().unwrap())).status, 200);
    }
    named.sort();
    assert_eq!(named, ["icon_192.png", "icon_512.png"]);
}

// Proves: TC-003-007-P
// Factor: commitKnown=false
#[test]
fn a_build_without_a_commit_says_unknown() {
    let folder = TestFolder::new();
    let mut setup = Setup::plain(&folder);
    setup.source_commit = source_commit(None);
    let link = setup.listen(&TestClock::at(T0)).expect("the link listens");
    assert_eq!(link.get("/").one("x-wsjt-rust-source-commit"), "unknown");
}

/// SourceCommit: 40 lower-case hexadecimal digits as they are, every other form unknown.
// Proves: TC-003-007-N
// Factor: commitKnown=false
#[test]
fn a_commit_of_another_form_is_unknown() {
    assert_eq!(source_commit(Some(COMMIT)), COMMIT);
    for other in [
        None,
        Some(""),
        Some(&COMMIT[..39]),
        Some("0123456789abcdef0123456789abcdef012345678"),
        Some("0123456789ABCDEF0123456789abcdef01234567"),
        Some("0123456789abcdef0123456789abcdef0123456g"),
        Some(" 0123456789abcdef0123456789abcdef01234567"),
    ] {
        assert_eq!(source_commit(other), "unknown", "{other:?}");
    }
}
