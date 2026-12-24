//! TC-103-001 'The app windows on the shack's PC and on another device' ('CL-103-01'): the window
//! the shack opens at its start on the shack's PC, by the product's OperatingSystemAppWindow over
//! a PC whose programs the test gives. `detached` is in tests/page_link; `otherPC`, `phone` and
//! `reopened` are manual, as they need another device or a visible desktop.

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
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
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
