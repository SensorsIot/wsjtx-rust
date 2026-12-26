//! TC-103-001 'The app windows on the shack's PC and on another device' ('CL-103-01'): the window
//! the shack opens at its start on the shack's PC, by the product's OperatingSystemAppWindow over
//! a PC whose programs the test gives; and where the main window opens again (`reopened`), with the
//! PC's Edge on a desktop of the test's own (`tc_103_002_main_window::edge`). `detached` is in
//! tests/page_link; `otherPC` and `phone` are manual, each with its reason in this file.

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use wsjt_rust_shack::{ShackLife, WindowPlace};

use super::tc_005_004_start_end::in_service;
use super::tc_103_002_main_window::edge::{self, Seen, Shack, PLACE};
use crate::common::program::{
    Browser, Happened, RadioSetup, Start, TestDesktop, TestProgram, NEW_CALLSIGN,
};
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
// Factor: base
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
// Factor: base; from the requirement: the shack starts anew after a change of the callsign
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

// --- The place of the main window, with the PC's Edge on a desktop of the test's own. That of a
// detached StationUI's window is TC-010-021's and TC-045-004's.

/// What the process on the desktop does in the tests of this file.
pub(super) const SCENARIOS: &[edge::Scenario] = &[
    ("reopened after the shack's end", after_the_shacks_end),
    (
        "reopened after the operator's close",
        after_the_operators_close,
    ),
    ("reopened maximised", maximised_before),
    ("reopened off the screen", off_the_screen),
    ("reopened without a file", without_a_usable_file),
];

/// The file with the place of the main window, in the dataDirectory.
const PLACE_FILE: &str = "main_window_place.txt";

/// Time in which the shack sees where the operator has put its window.
const SEEN: Duration = Duration::from_secs(1);

/// The main window stands at PLACE, where the operator has moved it.
#[track_caller]
fn moved(shack: &Shack, program: &TestProgram) -> Seen {
    shack.one_main_window(program).move_to(PLACE);
    let main = shack.one_main_window_at(program, PLACE);
    edge::goes_on_for(program, SEEN);
    main
}

/// The one main window stands at PLACE and stays there.
#[track_caller]
fn stands_at_its_place(shack: &Shack, program: &TestProgram) -> Seen {
    shack.one_main_window_at(program, PLACE);
    edge::goes_on_for(program, 2 * SEEN);
    shack.one_main_window_at(program, PLACE)
}

/// The second time it is closed while minimised, and opens as it stood before that.
fn after_the_shacks_end(folder: &Path) {
    let shack = Shack::in_folder(folder);
    let program = shack.starts();
    moved(&shack, &program);
    edge::ends_in_order(program);

    let program = shack.starts();
    let main = stands_at_its_place(&shack, &program);
    assert!(!main.maximised && !main.minimised);
    main.minimise();
    edge::waits(&program, "the window minimised", || {
        edge::windows()[0].minimised.then_some(())
    });
    edge::goes_on_for(&program, SEEN);
    edge::ends_in_order(program);

    let program = shack.starts();
    let main = stands_at_its_place(&shack, &program);
    assert!(!main.maximised && !main.minimised);
    edge::ends_in_order(program);
}

// Proves: TC-103-001-P
// Factor: reopened=withShacksEnd
#[test]
fn the_main_window_opens_where_it_stood_at_the_end_of_the_shack() {
    edge::on_a_desktop_of_its_own("reopened after the shack's end");
}

fn after_the_operators_close(folder: &Path) {
    let shack = Shack::in_folder(folder);
    let program = shack.starts();
    moved(&shack, &program).close();
    edge::waits(&program, "the window closed", || {
        edge::windows().is_empty().then_some(())
    });
    let mut second = TestProgram::start(&shack.start);
    // Both clocks stand: the second start ends once its window stands, and the shack that runs sees
    // to the place of that window.
    edge::comes(&program, "the second start ended", || {
        (second.life() == ShackLife::Ended).then_some(())
    });
    assert_eq!(second.run_to_end(), ExitCode::SUCCESS);
    let main = stands_at_its_place(&shack, &program);
    assert!(!main.maximised);
    assert_eq!(edge::edges_started(&program), 1, "none by the shack itself");
    edge::ends_in_order(program);
}

// Proves: TC-103-001-P
// Factor: reopened=byOperator
#[test]
fn the_main_window_a_second_start_opens_stands_where_the_operator_closed_it() {
    edge::on_a_desktop_of_its_own("reopened after the operator's close");
}

fn maximised_before(folder: &Path) {
    let shack = Shack::in_folder(folder);
    let program = shack.starts();
    let is_maximised = || edge::windows()[0].maximised.then_some(());
    moved(&shack, &program).maximise();
    edge::waits(&program, "the window maximised", is_maximised);
    edge::goes_on_for(&program, SEEN);
    edge::ends_in_order(program);

    let program = shack.starts();
    shack.one_main_window(&program);
    edge::comes(&program, "the window maximised", is_maximised);
    // Its place beneath is kept too.
    assert!(stands_at_its_place(&shack, &program).maximised);
    edge::ends_in_order(program);
}

// Proves: TC-103-001-P
// Factor: reopened=maximised
#[test]
fn a_main_window_closed_maximised_opens_maximised() {
    edge::on_a_desktop_of_its_own("reopened maximised");
}

#[allow(unsafe_code, reason = "std has nothing for the screens")]
fn off_the_screen(folder: &Path) {
    use windows_sys::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONULL};
    let shack = Shack::in_folder(folder);
    fs::write(
        shack.start.data_directory.join(PLACE_FILE),
        "30000 30000 30900 30600 normal\n",
    )
    .expect("the file of the place");
    let program = shack.starts();
    // Its size tells that the place has been set, and not only Edge's own.
    let size = |seen: &Seen| [seen.place[2] - seen.place[0], seen.place[3] - seen.place[1]];
    shack.one_main_window(&program);
    edge::comes(&program, "the size kept", || {
        (size(&edge::windows()[0]) == [900, 600]).then_some(())
    });
    edge::goes_on_for(&program, 2 * SEEN);
    let main = shack.one_main_window(&program);
    // SAFETY: the call takes any handle.
    let on = unsafe { MonitorFromWindow(main.window as _, MONITOR_DEFAULTTONULL) };
    assert!(!on.is_null(), "on a screen: {main:?}");
    edge::ends_in_order(program);
}

// Proves: TC-103-001-E
// Factor: reopened=placeOffScreen
#[test]
fn a_main_window_whose_place_is_on_no_screen_opens_on_one() {
    edge::on_a_desktop_of_its_own("reopened off the screen");
}

fn without_a_usable_file(folder: &Path) {
    let shack = Shack::in_folder(folder);
    let file = shack.start.data_directory.join(PLACE_FILE);
    for text in [None, Some("no place")] {
        println!("{text:?}");
        let _ = fs::remove_file(&file);
        if let Some(text) = text {
            fs::write(&file, text).expect("the file of the place");
        }
        let program = shack.starts();
        shack.one_main_window(&program);
        in_service(&program);
        assert!(program.texts().is_empty(), "{:?}", program.texts());
        edge::ends_in_order(program);
    }
}

// Proves: TC-103-001-E
// Factor: reopened=noUsableFile
#[test]
fn a_main_window_without_a_usable_file_of_its_place_opens_where_edge_puts_it() {
    edge::on_a_desktop_of_its_own("reopened without a file");
}

/// No file, one that holds no place, and a folder in its place, which cannot be written either: that
/// loses the place alone. With a usable one the shack does place the window.
// Proves: TC-103-001-E
// Factor: reopened=noUsableFile
#[test]
fn a_place_that_cannot_be_read_or_written_is_not_told_and_the_shack_goes_on() {
    let elsewhere = WindowPlace {
        left: 300,
        ..TestDesktop::FIRST_PLACE
    };
    for (what, is_usable) in [
        ("usable", true),
        ("missing", false),
        ("no place", false),
        ("folder", false),
    ] {
        println!("{what}");
        let folder = TestFolder::new();
        let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
        let file = start.data_directory.join(PLACE_FILE);
        match what {
            "usable" => fs::write(&file, "300 20 1290 820 normal\n").expect("the file"),
            "no place" => fs::write(&file, [0xFF, 0xFE, 0x00]).expect("the file"),
            "folder" => fs::create_dir(&file).expect("a folder in its place"),
            _ => {}
        }
        let mut program = TestProgram::start(&start);
        program.wait_in_service();
        program.run(1000);
        let [window] = &start.desktop.windows()[..] else {
            panic!("one main window: {:?}", start.desktop.windows());
        };
        let place = if is_usable {
            elsewhere
        } else {
            TestDesktop::FIRST_PLACE
        };
        assert_eq!(window.place, place);
        start.desktop.moves(window.id, elsewhere);
        program.run(1000);
        in_service(&program);
        assert!(program.texts().is_empty(), "{:?}", program.texts());
        assert_eq!(program.close(), ExitCode::SUCCESS);
        // What is missing or holds no place is there at the next start.
        let next = TestProgram::start(&start);
        next.wait_in_service();
        next.run(1000);
        let kept = if what == "folder" {
            TestDesktop::FIRST_PLACE
        } else {
            elsewhere
        };
        assert_eq!(start.desktop.windows()[0].place, kept);
        assert!(next.texts().is_empty());
    }
}
