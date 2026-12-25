//! TC-103-001 'The app windows on the shack's PC and on another device' ('CL-103-01'): the window
//! the shack opens at its start on the shack's PC, by the product's OperatingSystemAppWindow over
//! a PC whose programs the test gives. `detached` is in tests/page_link; `otherPC`, `phone` and
//! `reopened` are manual, each with its reason at the end of this file.

use crate::common::program::{Happened, RadioSetup, Start, TestProgram};
use crate::common::TestFolder;

fn started(program: &TestProgram) -> Vec<(String, Vec<String>)> {
    program
        .record
        .all()
        .into_iter()
        .filter_map(|h| match h {
            Happened::ProgramStarted(name, arguments) => Some((name, arguments)),
            _ => None,
        })
        .collect()
}

fn opens_window(edge_missing: bool) -> (String, Vec<(String, Vec<String>)>) {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.edge_missing = Some(edge_missing);
    let program = TestProgram::start(&start);
    program.wait_in_service();
    let origin = program.program().origin().expect("the origin");
    program.run_until("a window opened", |p| !started(p).is_empty());
    program.run(1000);
    (origin, started(&program))
}

// Proves: TC-103-001-P
// Factor: device=shacksPC
#[test]
fn the_shack_opens_its_origin_as_an_edge_app_once_it_listens() {
    let (origin, started) = opens_window(false);
    assert_eq!(
        started,
        vec![("msedge".to_owned(), vec![format!("--app={origin}")])],
        "one app window of the origin"
    );
}

// Proves: TC-103-001-P
// Factor: device=shacksPCWithoutEdge
#[test]
fn without_edge_the_shack_opens_its_origin_in_the_default_browser() {
    let (origin, started) = opens_window(true);
    assert_eq!(
        started,
        vec![("explorer".to_owned(), vec![origin])],
        "the origin in the default browser"
    );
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
