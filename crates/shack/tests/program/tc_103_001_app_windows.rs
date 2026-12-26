//! TC-103-001 'The app windows on the shack's PC and on another device' ('CL-103-01'): the window
//! the shack opens at its start on the shack's PC, by the product's OperatingSystemAppWindow over
//! a PC whose programs the test gives. `detached` is in tests/page_link; `otherPC`, `phone` and
//! `reopened` are manual, each with its reason at the end of this file.

use super::tc_005_004_start_end::in_service;
use crate::common::program::{Browser, Happened, RadioSetup, Start, TestProgram, NEW_CALLSIGN};
use crate::common::TestFolder;

/// A start on a PC with these browsers, in service and some time on: the program, its origin and
/// what opened or was told.
fn started_with(folder: &TestFolder, browser: Browser) -> (TestProgram, String, Vec<Happened>) {
    let mut start = Start::in_folder(folder, RadioSetup::Cat).with_settings();
    start.browser = browser;
    let program = TestProgram::start(&start);
    program.wait_in_service();
    let origin = program.program().origin().expect("the origin");
    program.run(1000);
    let happened = opened_or_told(&program);
    (program, origin, happened)
}

fn opened_or_told(program: &TestProgram) -> Vec<Happened> {
    let mut happened = program.record.all();
    happened.retain(|h| {
        matches!(
            h,
            Happened::ProgramStarted(..) | Happened::DefaultBrowser(_) | Happened::Told(_)
        )
    });
    happened
}

// Proves: TC-103-001-P
// Factor: device=shacksPC
#[test]
fn the_shack_opens_its_origin_as_an_edge_app_once_it_listens() {
    let folder = TestFolder::new();
    let (_program, origin, happened) = started_with(&folder, Browser::Edge);
    let edge = Happened::ProgramStarted("msedge".into(), vec![format!("--app={origin}")]);
    assert_eq!(happened, [edge], "one app window of the origin");
}

/// A change of the callsign starts the shack again: the window stands already, and its origin is
/// the same.
// Proves: TC-103-001-N
// Factor: device=shacksPC
#[test]
fn the_new_start_after_a_change_of_the_callsign_opens_no_window() {
    let folder = TestFolder::new();
    let (mut program, origin, opened) = started_with(&folder, Browser::Edge);
    assert_eq!(opened.len(), 1, "the one of the first start: {opened:?}");
    program.callsign_changed(NEW_CALLSIGN);
    program.wait_in_service();
    program.run(1000);
    assert_eq!(program.callsign().as_deref(), Some(NEW_CALLSIGN));
    assert_eq!(program.program().origin(), Some(origin));
    assert_eq!(opened_or_told(&program), opened, "nothing more");
}

// Proves: TC-103-001-P
// Factor: device=shacksPCWithoutEdge
#[test]
fn without_edge_the_shack_opens_its_origin_in_the_default_browser() {
    let folder = TestFolder::new();
    let (_program, origin, happened) = started_with(&folder, Browser::NoEdge);
    assert_eq!(happened, [Happened::DefaultBrowser(origin)]);
}

// Proves: TC-103-001-N
// Factor: device=shacksPCWithoutBrowser
#[test]
fn without_a_browser_the_operator_is_told_the_origin_and_the_shack_goes_on() {
    let folder = TestFolder::new();
    let (program, origin, happened) = started_with(&folder, Browser::Neither);
    let text = format!("Page not opened \u{b7} {origin}");
    assert_eq!(happened, [Happened::Told(text)], "told once");
    in_service(&program);
    assert_eq!(program.start_refusal(), None);
}

// Factor: device=otherPC
// Manual: it needs a second PC that trusts the root certificate and installs the page as an app; a
// second PC the test can control would automate it.

// Factor: device=phone
// Manual: it needs a phone that trusts the root certificate and installs the page as an app; a
// phone the test can control would automate it.

// Factor: reopened=true
// Manual: it needs a real Edge app window on a visible desktop; a desktop session of the test's own
// would automate it. What needs no window is proven by
// `the_end_of_a_resize_of_the_window_saves_its_place` and
// `open_its_window_opens_it_at_the_kept_place_and_a_tab_again_closes_it` (TC-010-021), and by
// `the_station_ui_places_are_taken_up_at_the_next_start` (TC-045-004).
