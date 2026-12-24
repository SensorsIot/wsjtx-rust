//! TC-103-001 'The app windows on the shack's PC and on another device' ('CL-103-01'): the window
//! the shack opens at its start on the shack's PC, by the product's OperatingSystemAppWindow over
//! a PC whose programs the test gives. `detached` is in tests/page_link; `otherPC`, `phone` and
//! `reopened` are manual, as they need another device or a visible desktop.

use crate::common::program::{Happened, RadioSetup, Start, TestProgram, NEW_CALLSIGN};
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

/// A change of the callsign starts the shack again: the window stands already, and its origin is
/// the same.
// Proves: TC-103-001-N
// Factor: device=shacksPC
#[test]
fn the_new_start_after_a_change_of_the_callsign_opens_no_window() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.edge_missing = Some(false);
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    program.run_until("a window opened", |p| !started(p).is_empty());
    let origin = program.program().origin();
    program.callsign_changed(NEW_CALLSIGN);
    program.wait_in_service();
    program.run(1000);
    assert_eq!(program.callsign().as_deref(), Some(NEW_CALLSIGN));
    assert_eq!(program.program().origin(), origin);
    let started = started(&program);
    assert_eq!(started.len(), 1, "the one of the first start: {started:?}");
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
