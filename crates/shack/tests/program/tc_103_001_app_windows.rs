//! TC-103-001 'The app windows on the shack's PC and on another device' ('CL-103-01'): the window
//! the shack opens at its start on the shack's PC, by the product's OperatingSystemAppWindow over
//! a PC whose programs the test gives. `detached` is in tests/page_link; `otherPC`, `phone` and
//! `reopened` are manual, as they need another device or a visible desktop.

use super::tc_005_004_start_end::in_service;
use crate::common::program::{Browser, Happened, RadioSetup, Start, TestProgram};
use crate::common::TestFolder;

<<<<<<< HEAD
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
=======
/// A start on a PC with these browsers, in service and some time on: the program, its origin and
/// what opened or was told.
fn started_with(folder: &TestFolder, browser: Browser) -> (TestProgram, String, Vec<Happened>) {
    let mut start = Start::in_folder(folder, RadioSetup::Cat);
    start.browser = browser;
>>>>>>> cd0bae3f1a4d3c57ef7423acdc8115047792ba19
    let program = TestProgram::start(&start);
    program.wait_in_service();
    let origin = program.program().origin().expect("the origin");
    program.run(1000);
    let mut happened = program.record.all();
    happened.retain(|h| {
        matches!(
            h,
            Happened::ProgramStarted(..) | Happened::DefaultBrowser(_) | Happened::Told(_)
        )
    });
    (program, origin, happened)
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
