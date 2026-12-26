//! TC-103-002 'The windows on the shack's PC from its start to its end' ('CL-103-02'), on the
//! assembled program.
//!
//! What the shack decides and its times are tested on a desktop of the test ('TestDesktop', a TestFake
//! at AppWindowSeam) with the clock of the test. That its windows really come and close is tested with
//! the PC's Edge, on a Windows desktop and with a profile of the test's own (`edge`): no window of the
//! operator is seen or touched there. An end by force is among these runs alone, since a program of
//! this process cannot be ended so.

use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::process::ExitCode;
use std::thread;
use std::time::Instant;

use wsjt_rust_shack::app_window_limits::{CLOSES_MS, OPENS_MS, RETURN_MS};
use wsjt_rust_shack::{AppWindowId, ShackLife, ShackStartRefusal};

use super::tc_005_004_start_end::in_service;
use crate::common::program::{
    free_port, log_file, page, Happened, RadioSetup, Start, TestDesktop, TestProgram, WindowKind,
    CALLSIGN, NEW_CALLSIGN,
};
use crate::common::{wait_until, TestFolder, HANGS};

const CONNECTED: WindowKind = WindowKind::Main { connected: true };
const NOT_CONNECTED: WindowKind = WindowKind::Main { connected: false };

/// A start with settings whose origin is known before it listens, and that origin.
fn known_origin(folder: &TestFolder) -> (Start, String) {
    let mut start = Start::in_folder(folder, RadioSetup::Cat).with_settings();
    let address = format!("127.0.0.1:{}", free_port());
    let origin = format!("http://{address}");
    start.web_bind = Some(address);
    (start, origin)
}

/// The program started, listening and with its windows looked at, the clock standing still.
#[track_caller]
fn listening(start: &Start) -> TestProgram {
    let program = TestProgram::start(start);
    wait_until("the shack listens", || program.program().origin().is_some());
    program.shack_settles();
    program
}

/// What the program did with app windows so far, and the texts it told.
fn done_with_windows(program: &TestProgram) -> Vec<Happened> {
    let mut happened = program.record.all();
    happened.retain(|h| {
        matches!(
            h,
            Happened::AppWindow(_)
                | Happened::WindowToFront(_)
                | Happened::WindowToClose(_)
                | Happened::Told(_)
        )
    });
    happened
}

/// The clock goes on by `ms`, and the shack has worked off what that brings.
#[track_caller]
fn goes_on(program: &TestProgram, ms: i64) {
    program.run(ms);
    program.shack_settles();
}

/// The shack, its life ended, still closes its windows until exactly closesMs after this one was asked
/// to close; the program has then ended without an error.
#[track_caller]
fn ends_at_closes_ms_of(program: &mut TestProgram, desktop: &TestDesktop, window: AppWindowId) {
    assert!(program.closes_on(0), "it waits for its windows");
    let asked = desktop.window(window).asked_to_close;
    let since = asked.expect("the window is asked to close");
    let left = since + CLOSES_MS - program.clock.now();
    assert!(program.closes_on(left - 1), "just before closesMs");
    assert!(!program.closes_on(1), "at closesMs");
    assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
}

// --- The start.

// Proves: TC-103-002-P
// Factor: base
#[test]
fn a_start_opens_one_main_window_at_once_and_its_end_closes_it() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let mut program = listening(&start);
    let opened = [Happened::AppWindow(origin)];
    assert_eq!(done_with_windows(&program), opened, "at once");
    program.wait_in_service();
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&program), opened, "one and no more");
    let [window] = start.desktop.ids()[..] else {
        panic!("{:?}", start.desktop.windows());
    };
    assert_eq!(program.close(), ExitCode::SUCCESS);
    let closed = Happened::WindowToClose(window);
    assert_eq!(done_with_windows(&program)[1..], [closed]);
    assert!(start.desktop.windows().is_empty());
}

// Proves: TC-103-002-P
// Factor: windowsAtStart=leftAndConnects
#[test]
fn a_left_window_that_connects_just_in_time_is_the_main_window() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let left = start.desktop.stands(&origin, NOT_CONNECTED);
    let program = listening(&start);
    goes_on(&program, RETURN_MS - 1);
    start.desktop.connects(left);
    program.shack_settles();
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&program), [], "opened or closed none");
    assert_eq!(start.desktop.ids(), [left]);
}

// Proves: TC-103-002-E
// Factor: windowsAtStart=leftNotConnecting
#[test]
fn a_left_window_not_connected_at_return_ms_is_closed_and_one_opened() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let left = start.desktop.stands(&origin, NOT_CONNECTED);
    let program = listening(&start);
    goes_on(&program, RETURN_MS - 1);
    assert_eq!(done_with_windows(&program), [], "it waits until then");
    goes_on(&program, 1);
    let done = [Happened::WindowToClose(left), Happened::AppWindow(origin)];
    assert_eq!(done_with_windows(&program), done);
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&program), done, "nothing more");
    assert_eq!(start.desktop.windows().len(), 1);
}

// Proves: TC-103-002-P
// Factor: windowsAtStart=severalLeft
#[test]
fn of_several_left_windows_the_first_connected_stays_and_the_others_close() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let left = [(); 3].map(|()| start.desktop.stands(&origin, NOT_CONNECTED));
    let program = listening(&start);
    goes_on(&program, RETURN_MS / 2);
    assert_eq!(done_with_windows(&program), []);
    start.desktop.connects(left[1]);
    program.shack_settles();
    assert_eq!(start.desktop.ids(), [left[1]], "at once");
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(start.desktop.ids(), [left[1]]);
    let opened = |h: &Happened| matches!(h, Happened::AppWindow(_));
    assert_eq!(program.record.count(opened), 0);
}

// Proves: TC-103-002-E
// Factor: windowsAtStart=severalLeft; from the requirement: none connects
#[test]
fn several_left_windows_of_which_none_connects_all_close_and_one_opens() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let left = [(); 2].map(|()| start.desktop.stands(&origin, NOT_CONNECTED));
    let program = listening(&start);
    goes_on(&program, RETURN_MS);
    let ids = start.desktop.ids();
    assert!(ids.len() == 1 && !left.contains(&ids[0]), "{ids:?}");
    let opened = |h: &Happened| matches!(h, Happened::AppWindow(_));
    assert_eq!(program.record.count(opened), 1);
}

/// A page in a tab of a browser and one on another device are sockets to the shack, and no app
/// window.
// Proves: TC-103-002-P
// Factor: windowsAtStart=otherPagesOnly
#[test]
fn connected_pages_that_are_no_app_window_keep_no_main_window_from_opening() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let program = listening(&start);
    let pages = [page(&program), page(&program)];
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&program), [Happened::AppWindow(origin)]);
    assert_eq!(start.desktop.windows().len(), 1);
    drop(pages);
}

// Proves: TC-103-002-E
// Factor: windowsAtStart=leftNotConnecting; from the requirement: other pages are connected
#[test]
fn connected_pages_that_are_no_app_window_do_not_count_for_a_left_one() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let left = start.desktop.stands(&origin, NOT_CONNECTED);
    let program = listening(&start);
    let pages = [page(&program), page(&program)];
    goes_on(&program, RETURN_MS);
    assert_eq!(
        done_with_windows(&program),
        [Happened::WindowToClose(left), Happened::AppWindow(origin)]
    );
    drop(pages);
}

/// The first exception to one main window.
// Proves: TC-103-002-E
// Factor: windowsAtStart=leftNotConnecting; from the requirement: it does not close
#[test]
fn a_left_window_that_does_not_close_stays_and_the_shack_opens_its_own_at_closes_ms() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let left = start.desktop.stands(&origin, NOT_CONNECTED);
    start.desktop.stays(left);
    let program = listening(&start);
    goes_on(&program, RETURN_MS);
    goes_on(&program, CLOSES_MS - 1);
    let done = [Happened::WindowToClose(left), Happened::AppWindow(origin)];
    assert_eq!(done_with_windows(&program), done[..1], "none yet");
    goes_on(&program, 1);
    assert_eq!(done_with_windows(&program), done);
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&program), done, "the shack goes on");
    in_service(&program);
    assert_eq!(start.desktop.windows().len(), 2, "both stay");
}

// Proves: TC-103-002-E
// Factor: windowsAtStart=leftNotConnecting; from the requirement: it does not close and connects
#[test]
fn a_left_window_that_connects_instead_of_closing_is_the_main_window() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let left = start.desktop.stands(&origin, NOT_CONNECTED);
    start.desktop.stays(left);
    let program = listening(&start);
    goes_on(&program, RETURN_MS);
    start.desktop.connects(left);
    goes_on(&program, CLOSES_MS + OPENS_MS);
    assert_eq!(done_with_windows(&program), [Happened::WindowToClose(left)]);
    assert_eq!(start.desktop.ids(), [left]);
}

// Proves: TC-103-002-N
// Factor: windowsAtStart=leftNotConnecting; from the requirement: the start is refused
#[test]
fn a_refused_start_closes_no_window() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let left = start.desktop.stands(&origin, NOT_CONNECTED);
    // A directory where the file should stand: it is there and cannot be read.
    fs::create_dir_all(log_file(&start.data_directory)).expect("the unreadable log file");
    let mut program = TestProgram::start(&start);
    program.run_until("the start ended", |p| p.life() == ShackLife::Ended);
    let refusal = program.start_refusal();
    assert_eq!(refusal, Some(ShackStartRefusal::ShackLogUnusable));
    assert_eq!(program.run_to_end(), ExitCode::FAILURE);
    let closes = |h: &Happened| matches!(h, Happened::WindowToClose(_));
    assert_eq!(program.record.count(closes), 0);
    assert_eq!(start.desktop.ids(), [left]);
}

// --- A window asked for.

/// It counts as standing until opensMs, so that a second start opens none; from then on as none. The
/// shack itself opens no other. The first window, which comes late, stays beside the other: the
/// second exception to one main window.
// Proves: TC-103-002-E
// Factor: base; from the requirement: a window asked for stands only after opensMs
#[test]
fn a_window_asked_for_counts_until_opens_ms_and_one_that_comes_later_stays() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    start.desktop.opens_later();
    let first = listening(&start);
    assert_eq!(start.desktop.awaited(), 1);
    let mut second = TestProgram::start(&start);
    second.waits_for_the_pc();
    goes_on(&first, OPENS_MS - 1);
    second.waits_for_the_pc();
    assert_eq!(start.desktop.awaited(), 1, "the second opens none yet");
    goes_on(&first, 1);
    wait_until("the second start's window", || start.desktop.awaited() == 2);
    let of_second = start.desktop.one_stands(CONNECTED);
    assert_eq!(second.ends_at_once(), ExitCode::SUCCESS);

    let late = start.desktop.one_stands(CONNECTED);
    goes_on(&first, RETURN_MS + OPENS_MS);
    assert_eq!(start.desktop.ids(), [late, of_second], "both stay");
    let opened = [Happened::AppWindow(origin)];
    assert_eq!(done_with_windows(&first), opened, "one by the shack");
}

// Proves: TC-103-002-E
// Factor: base; from the requirement: a window asked for never stands
#[test]
fn a_window_that_never_stands_is_not_opened_again_and_holds_up_no_end() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    start.desktop.opens_later();
    let mut program = listening(&start);
    goes_on(&program, 3 * OPENS_MS);
    let opened = [Happened::AppWindow(origin)];
    assert_eq!(done_with_windows(&program), opened, "it opens no other");
    in_service(&program);
    // The clock stands still once the shack's life has ended: nothing is awaited then.
    assert_eq!(program.close(), ExitCode::SUCCESS);
}

/// It comes as Edge brings it: at first a window whose page has not loaded. None is connected, since
/// the shack has stopped listening.
// Proves: TC-103-002-E
// Factor: base; from the requirement: a window asked for appears during the closing
#[test]
fn a_window_asked_for_that_appears_during_the_closing_is_closed_too() {
    for kind in [NOT_CONNECTED, WindowKind::Unloaded] {
        println!("{kind:?}");
        let folder = TestFolder::new();
        let (start, _) = known_origin(&folder);
        start.desktop.opens_later();
        let mut program = listening(&start);
        program.wait_in_service();
        program.closes_to_its_windows();
        assert!(program.closes_on(CLOSES_MS / 2), "it is awaited");
        let late = start.desktop.one_stands(kind);
        // At once, not at the end of closesMs.
        assert!(!program.closes_on(0), "nothing more is awaited");
        assert!(start.desktop.windows().is_empty());
        assert_eq!(
            done_with_windows(&program).last(),
            Some(&Happened::WindowToClose(late))
        );
        assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
    }
}

/// The end waits until it is closed, and not only until it has been asked to.
// Proves: TC-103-002-E
// Factor: windowsAtEnd=doesNotClose; from the requirement: a window asked for appears during the closing
#[test]
fn a_window_that_appears_during_the_closing_and_does_not_close_at_once_is_awaited() {
    for kind in [NOT_CONNECTED, WindowKind::Unloaded] {
        println!("{kind:?}");
        let folder = TestFolder::new();
        let (start, _) = known_origin(&folder);
        start.desktop.opens_later();
        let mut program = listening(&start);
        program.wait_in_service();
        program.closes_to_its_windows();
        assert!(program.closes_on(CLOSES_MS / 4), "it is awaited");
        let late = start.desktop.one_stands(kind);
        start.desktop.stays(late);
        assert!(program.closes_on(CLOSES_MS / 4), "it still stands");
        assert!(start.desktop.window(late).asked_to_close.is_some());
        start.desktop.goes(late);
        assert!(!program.closes_on(0), "it is closed");
        assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
    }
}

/// The detached window, which does not close, tells when the closing began.
// Proves: TC-103-002-E
// Factor: windowsAtEnd=doesNotClose; from the requirement: a window asked for appears after the closing
#[test]
fn a_window_asked_for_that_appears_after_the_closing_is_the_next_starts_left_one() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    start.desktop.opens_later();
    let mut program = listening(&start);
    let detached = start.desktop.stands(&origin, WindowKind::Detached);
    start.desktop.stays(detached);
    program.wait_in_service();
    program.closes_to_its_windows();
    ends_at_closes_ms_of(&mut program, &start.desktop, detached);

    let late = start.desktop.one_stands(NOT_CONNECTED);
    let next = listening(&start);
    start.desktop.connects(late);
    goes_on(&next, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&next), [], "it takes the late one");
}

/// The window of a second start, not of the shack that ends.
// Proves: TC-103-002-E
// Factor: base; from the requirement: a second start has asked for the window that appears in the closing
#[test]
fn a_window_a_second_start_has_asked_for_closes_with_the_shack() {
    let folder = TestFolder::new();
    let (start, _) = known_origin(&folder);
    let mut first = listening(&start);
    first.wait_in_service();
    start.desktop.goes(start.desktop.ids()[0]);
    start.desktop.opens_later();
    let mut second = TestProgram::start(&start);
    wait_until("the second start's window", || start.desktop.awaited() == 1);
    first.closes_to_its_windows();
    assert!(first.closes_on(CLOSES_MS / 2), "it is awaited");
    start.desktop.one_stands(NOT_CONNECTED);
    // The second start has its window, or sees that none comes: it ends either way.
    second.run_until("the second start ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(second.run_to_end(), ExitCode::SUCCESS);
    assert!(!first.closes_on(0));
    assert!(start.desktop.windows().is_empty());
    assert_eq!(first.ends_within(HANGS), ExitCode::SUCCESS);
}

// --- While the shack runs.

// Proves: TC-103-002-E
// Factor: base; from the requirement: the operator closes the main window while the shack runs
#[test]
fn a_main_window_the_operator_closes_opens_again_only_by_a_second_start() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let program = listening(&start);
    let detached = start.desktop.stands(&origin, WindowKind::Detached);
    goes_on(&program, OPENS_MS);
    let mut ids = start.desktop.ids();
    ids.retain(|id| *id != detached);
    start.desktop.goes(ids[0]);
    goes_on(&program, RETURN_MS + OPENS_MS);
    let opened = [Happened::AppWindow(origin.clone())];
    assert_eq!(done_with_windows(&program), opened, "none by itself");
    assert_eq!(start.desktop.ids(), [detached], "it stays open");

    let mut second = TestProgram::start(&start);
    assert_eq!(second.ends_at_once(), ExitCode::SUCCESS);
    assert_eq!(done_with_windows(&second), opened);
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(
        start.desktop.windows().len(),
        2,
        "the next and the detached"
    );
}

// --- The end.

// Proves: TC-103-002-P
// Factor: endOfRun=pcEnds
#[test]
fn the_end_of_the_pcs_session_closes_the_windows() {
    let folder = TestFolder::new();
    let (start, _) = known_origin(&folder);
    let mut program = listening(&start);
    program.wait_in_service();
    let [main] = start.desktop.ids()[..] else {
        panic!("{:?}", start.desktop.windows());
    };
    program
        .session
        .ends
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(program.run_to_end(), ExitCode::SUCCESS);
    let closed = Happened::WindowToClose(main);
    assert_eq!(done_with_windows(&program)[1..], [closed]);
    assert!(start.desktop.windows().is_empty());
}

/// The windows stand over the change, also one that has lost its socket; where the operator has
/// closed the main window before, the new run opens none.
// Proves: TC-103-002-N
// Factor: endOfRun=newStart
#[test]
fn a_new_start_after_a_changed_callsign_opens_and_closes_no_window() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let mut program = listening(&start);
    let detached = start.desktop.stands(&origin, WindowKind::Detached);
    program.wait_in_service();
    let stand = start.desktop.ids();
    let opened = [Happened::AppWindow(origin)];
    program.callsign_changed(NEW_CALLSIGN);
    program.wait_in_service();
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&program), opened);
    assert_eq!(start.desktop.ids(), stand);

    let main = stand.into_iter().find(|id| *id != detached);
    start.desktop.goes(main.expect("the main window"));
    program.callsign_changed(CALLSIGN);
    program.wait_in_service();
    goes_on(&program, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&program), opened);
    assert_eq!(start.desktop.ids(), [detached]);
}

// Proves: TC-103-002-E
// Factor: base; from the requirement: the closing is confirmed in awaitingSettings
#[test]
fn a_closing_confirmed_while_the_settings_ask_closes_the_window() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut program = TestProgram::start(&start);
    program.wait_asking();
    program.shack_settles();
    assert_eq!(start.desktop.windows().len(), 1);
    assert_eq!(program.close(), ExitCode::SUCCESS);
    assert!(start.desktop.windows().is_empty());
}

/// The shack has stopped listening before it closes its windows, so that no page connects again.
// Proves: TC-103-002-E
// Factor: windowsAtEnd=doesNotClose
#[test]
fn a_window_that_does_not_close_is_awaited_closes_ms_and_is_the_next_starts_left_one() {
    let folder = TestFolder::new();
    let (start, origin) = known_origin(&folder);
    let mut program = listening(&start);
    let main = start.desktop.ids()[0];
    start.desktop.stays(main);
    start.desktop.stands(&origin, WindowKind::Detached);
    program.wait_in_service();
    program.closes_to_its_windows();
    assert!(program.closes_on(0));
    assert_eq!(start.desktop.ids(), [main], "the other one is closed");
    let address = origin.trim_start_matches("http://");
    drop(TcpListener::bind(address).expect("nothing listens there"));
    ends_at_closes_ms_of(&mut program, &start.desktop, main);
    assert_eq!(start.desktop.ids(), [main]);

    let next = listening(&start);
    goes_on(&next, RETURN_MS + OPENS_MS);
    assert_eq!(done_with_windows(&next), [], "the left one, connected");
}

/// While its page still shows the link it may not know that the shack closes, and its browser could
/// ask about a typed change ('CL-227-01'): it is asked to close only once that is over.
// Proves: TC-103-002-E
// Factor: base; from the requirement: the page of the main window loses the link late in the closing
#[test]
fn a_main_window_whose_page_loses_the_link_late_is_closed_only_then() {
    let folder = TestFolder::new();
    let (start, _) = known_origin(&folder);
    let mut program = listening(&start);
    let main = start.desktop.ids()[0];
    start.desktop.shows_no_end_of_the_link(main);
    program.wait_in_service();
    program.closes_to_its_windows();
    assert!(program.closes_on(CLOSES_MS / 4), "it is awaited");
    assert_eq!(start.desktop.window(main).asked_to_close, None, "not yet");
    start.desktop.loses_the_link(main);
    assert!(!program.closes_on(0), "closed at once");
    assert!(start.desktop.windows().is_empty());
    assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
}

/// As one whose page hangs. How long the shack waits for the page is its own choice, within closesMs.
// Proves: TC-103-002-E
// Factor: base; from the requirement: the page of the main window never shows that it has lost the link
#[test]
fn a_main_window_whose_page_never_shows_the_end_of_the_link_is_closed_within_closes_ms() {
    let folder = TestFolder::new();
    let (start, _) = known_origin(&folder);
    let mut program = listening(&start);
    let main = start.desktop.ids()[0];
    start.desktop.shows_no_end_of_the_link(main);
    program.wait_in_service();
    program.closes_to_its_windows();
    assert!(!program.closes_on(CLOSES_MS - 1), "closed before closesMs");
    let closed = Happened::WindowToClose(main);
    assert_eq!(done_with_windows(&program).last(), Some(&closed));
    assert!(start.desktop.windows().is_empty());
    assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
}

// ---------------------------------------------------------------------------------------------
// With the PC's Edge.

/// The app windows of a real Edge on a Windows desktop of the test's own. The test runs this test
/// program again there, in one of the SCENARIOS; that process, the programs it starts and their Edge
/// are in a Job Object, which ends them all with the test. No window of the operator is on that
/// desktop, and Edge has a profile in the folder of the test.
///
/// No result depends on how fast Edge and the PC are. Where the shack gives Edge a time, for a left
/// window to connect, a new one to come and to stand at its place, or its windows to close, the clock
/// of the program stands until Edge has done it (`starts`, `comes`, `ends_in_order`). The shack looks
/// at its windows all the while, and its times are tested without Edge. Else the clock goes on, at
/// most as fast as the PC's (`waits`, `goes_on_for`): a page without the shack's heartbeats ends its
/// link after 15 s of the PC, and connects again.
pub(super) mod edge {
    use std::cell::Cell;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::ptr::{null, null_mut};
    use std::sync::{Mutex, PoisonError};
    use std::thread;
    use std::time::{Duration, Instant};

    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_ALL, HANDLE, HWND, LPARAM, RECT, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, CreateDesktopW, HDESK};
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, ResumeThread, WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED,
        PROCESS_INFORMATION, STARTUPINFOW,
    };
    use windows_sys::Win32::UI::HiDpi::{
        SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindow, GetWindowPlacement, GetWindowTextW, IsIconic,
        IsWindowVisible, IsZoomed, PostMessageW, SetWindowPos, ShowWindow, GW_OWNER,
        SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE, WINDOWPLACEMENT, WM_CLOSE,
    };

    use crate::common::json::{quoted, Json};
    use crate::common::program::{
        free_port, own_edge_arguments, Browser, Happened, RadioSetup, Start, TestProgram,
    };
    use crate::common::web::{self, Request, Socket};
    use crate::common::{wait_for, wait_until, TestFolder, HANGS};
    use wsjt_rust_shack::ShackLife;

    /// What the process on the desktop does, by the name of its test; it is given the test's folder.
    pub type Scenario = (&'static str, fn(&Path));

    const PROCESS: &str = "tc_103_002_main_window::edge::a_scenario_on_a_desktop_of_its_own";
    /// The process is given these as filters of tests, which no test's name meets.
    const NAME: &str = "scenario=";
    const FOLDER: &str = "folder=";
    /// The longest a scenario may take: a protection against hanging.
    const SCENARIO_MS: u32 = 300_000;

    /// How far the clock goes in one step, and how long the PC takes for it at least.
    const CLOCK_MS: i64 = 50;
    const REAL: Duration = Duration::from_millis(CLOCK_MS as u64);
    /// Between two looks at the windows: they are looked at far more often than Edge needs to open
    /// and close one.
    pub const LOOK: Duration = Duration::from_millis(5);

    pub fn arguments(name: &str, folder: &Path) -> Vec<String> {
        vec![
            "--exact".into(),
            PROCESS.into(),
            "--test-threads=1".into(),
            "--nocapture".into(),
            format!("{NAME}{name}"),
            format!("{FOLDER}{}", folder.display()),
        ]
    }

    /// Not a test of its own: the process on the desktop. It leaves how it went in the folder.
    #[test]
    #[allow(unsafe_code, reason = "std has nothing for the scale of the screens")]
    fn a_scenario_on_a_desktop_of_its_own() {
        let given = |of: &str| std::env::args().find_map(|a| Some(a.strip_prefix(of)?.to_owned()));
        let (Some(name), Some(folder)) = (given(NAME), given(FOLDER).map(PathBuf::from)) else {
            return;
        };
        let failed = folder.join(format!("{name}.failed"));
        let first = failed.clone();
        std::panic::set_hook(Box::new(move |panic| {
            if !first.exists() {
                let _ = fs::write(&first, panic.to_string());
            }
        }));
        // SAFETY: the call takes any of the contexts Windows names and changes this thread alone.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let mut all = super::SCENARIOS
            .iter()
            .chain(crate::tc_005_016_second_start::SCENARIOS)
            .chain(crate::tc_103_001_app_windows::SCENARIOS);
        let (_, scenario) = all.find(|(n, _)| *n == name).expect("a scenario");
        scenario(&folder);
        assert!(!failed.exists(), "a thread of the shack has panicked");
        fs::write(folder.join(format!("{name}.passed")), "").expect("the sign of its end");
    }

    /// Ends every process in it when it is dropped.
    struct Job(HANDLE);

    impl Job {
        #[allow(unsafe_code, reason = "std has no Job Object")]
        fn new() -> Self {
            // SAFETY: null is allowed for both, zero is a value of every field of the structure,
            // and it lives through the call.
            unsafe {
                let job = CreateJobObjectW(null(), null());
                assert!(!job.is_null(), "inconclusive: no Job Object");
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let set = SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    std::ptr::addr_of!(limits).cast(),
                    std::mem::size_of_val(&limits) as u32,
                );
                assert_ne!(set, 0, "inconclusive: the Job Object takes no limit");
                Job(job)
            }
        }
    }

    impl Drop for Job {
        #[allow(unsafe_code, reason = "std has no Job Object")]
        fn drop(&mut self) {
            // SAFETY: the handle is this Job's own, closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    struct OwnDesktop(HDESK);

    impl Drop for OwnDesktop {
        #[allow(unsafe_code, reason = "std has no desktop of Windows")]
        fn drop(&mut self) {
            // SAFETY: the handle is this one's own, closed once.
            unsafe { CloseDesktop(self.0) };
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// Runs the scenario of this name on a new desktop and fails where it failed. One at a time in
    /// this process, for the sake of the PC.
    #[track_caller]
    #[allow(unsafe_code, reason = "std has no desktop of Windows")]
    pub fn on_a_desktop_of_its_own(name: &str) {
        // Dropped last: its files are Edge's until the Job has ended it.
        let folder = TestFolder::new();
        let desktop_name = folder.path().file_name().expect("its name");
        let mut desktop_name = wide(&desktop_name.to_string_lossy());
        // SAFETY: the name lives through the call, and null is allowed for the others.
        let desktop = unsafe {
            CreateDesktopW(
                desktop_name.as_ptr(),
                null(),
                null(),
                0,
                GENERIC_ALL,
                null(),
            )
        };
        assert!(!desktop.is_null(), "inconclusive: no desktop of its own");
        let _desktop = OwnDesktop(desktop);
        runs(name, &folder, desktop_name.as_mut_ptr());
    }

    /// The same on the desktop of the operator, for a test that he starts by hand.
    #[track_caller]
    pub fn on_the_operators_desktop(name: &str) {
        runs(name, &TestFolder::new(), null_mut());
    }

    #[track_caller]
    #[allow(unsafe_code, reason = "std starts no process on another desktop")]
    fn runs(name: &str, folder: &TestFolder, desktop: *mut u16) {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let job = Job::new();
        let me = std::env::current_exe().expect("this test program");
        let mut command = format!("\"{}\"", me.display());
        for argument in arguments(name, folder.path()) {
            command.push_str(&format!(" \"{argument}\""));
        }
        let mut command = wide(&command);
        // SAFETY: both structures are plain data, for which zero is a value, and live through the
        // calls as the texts do; the two handles are closed once.
        let ended = unsafe {
            let mut startup: STARTUPINFOW = std::mem::zeroed();
            startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
            startup.lpDesktop = desktop;
            let mut process: PROCESS_INFORMATION = std::mem::zeroed();
            let started = CreateProcessW(
                null(),
                command.as_mut_ptr(),
                null(),
                null(),
                0,
                CREATE_SUSPENDED | CREATE_NO_WINDOW,
                null(),
                null(),
                &startup,
                &mut process,
            );
            assert_ne!(started, 0, "inconclusive: the process on the desktop");
            let taken = AssignProcessToJobObject(job.0, process.hProcess);
            ResumeThread(process.hThread);
            let ended = WaitForSingleObject(process.hProcess, SCENARIO_MS) == WAIT_OBJECT_0;
            CloseHandle(process.hThread);
            CloseHandle(process.hProcess);
            assert_ne!(taken, 0, "inconclusive: the process is in no Job");
            ended
        };
        let passed = folder.join(&format!("{name}.passed")).exists();
        let failed = fs::read_to_string(folder.join(&format!("{name}.failed")));
        drop(job);
        if !passed {
            let state = if ended { "it ended" } else { "it did not end" };
            panic!("{name}, {state}: {}", failed.unwrap_or_default());
        }
    }

    // --- What the process on the desktop works with.

    /// A visible window of Edge, as Windows tells it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Seen {
        pub window: isize,
        pub title: String,
        /// Left, top, right, bottom, where it is neither maximised nor minimised.
        pub place: [i32; 4],
        pub maximised: bool,
        pub minimised: bool,
    }

    /// The visible windows of a Chromium on the desktop of this thread, the foremost first: on a
    /// desktop of the test's own they are all of the test's Edge. Those that belong to another
    /// window, such as a menu, are left out.
    #[allow(unsafe_code, reason = "std has nothing for the windows of a program")]
    pub fn windows() -> Vec<Seen> {
        unsafe extern "system" fn take(window: HWND, found: LPARAM) -> BOOL {
            let (mut class, mut title) = ([0; 64], [0; 512]);
            // SAFETY: the calls take any handle and write at most what the buffers hold; `found` is
            // the Vec of the call below, which alone uses it meanwhile.
            unsafe {
                let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
                let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
                let is_shown =
                    IsWindowVisible(window) != 0 && GetWindow(window, GW_OWNER).is_null();
                if class != "Chrome_WidgetWin_1" || !is_shown {
                    return 1;
                }
                let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
                let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
                placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
                if GetWindowPlacement(window, &mut placement) == 0 {
                    return 1;
                }
                let RECT {
                    left,
                    top,
                    right,
                    bottom,
                } = placement.rcNormalPosition;
                (*(found as *mut Vec<Seen>)).push(Seen {
                    window: window as isize,
                    title: String::from_utf16_lossy(&title[..length.max(0) as usize]),
                    place: [left, top, right, bottom],
                    maximised: IsZoomed(window) != 0,
                    minimised: IsIconic(window) != 0,
                });
            }
            1
        }
        let mut found: Vec<Seen> = Vec::new();
        // SAFETY: `take` has the form Windows calls, and `found` lives through the call.
        unsafe { EnumWindows(Some(take), std::ptr::addr_of_mut!(found) as LPARAM) };
        found
    }

    impl Seen {
        /// The operator closes it.
        #[allow(unsafe_code, reason = "std has nothing for the windows of a program")]
        pub fn close(&self) {
            // SAFETY: the call takes any handle, and the message carries no pointer.
            unsafe { PostMessageW(self.window as HWND, WM_CLOSE, 0, 0) };
        }

        #[allow(unsafe_code, reason = "std has nothing for the windows of a program")]
        pub fn maximise(&self) {
            // SAFETY: the call takes any handle.
            unsafe { ShowWindow(self.window as HWND, SW_MAXIMIZE) };
        }

        #[allow(unsafe_code, reason = "std has nothing for the windows of a program")]
        pub fn minimise(&self) {
            // SAFETY: the call takes any handle.
            unsafe { ShowWindow(self.window as HWND, SW_MINIMIZE) };
        }

        /// Moves it so that Windows tells this place, which counts from the work area.
        #[track_caller]
        #[allow(unsafe_code, reason = "std has nothing for the windows of a program")]
        pub fn move_to(&self, place: [i32; 4]) {
            for _ in 0..2 {
                let now = windows().into_iter().find(|w| w.window == self.window);
                let now = now.expect("the window").place;
                let mut at: RECT = RECT::default();
                // SAFETY: both calls take any handle, and the structure lives through its call.
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(
                        self.window as HWND,
                        &mut at,
                    );
                    SetWindowPos(
                        self.window as HWND,
                        null_mut(),
                        at.left + place[0] - now[0],
                        at.top + place[1] - now[1],
                        place[2] - place[0],
                        place[3] - place[1],
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }
    }

    const SETTINGS_CLOSE: &str = "[data-overlay=\"settings\"] [data-control=\"close\"]";

    /// A place other than where Edge puts a window by itself, on any screen.
    pub const PLACE: [i32; 4] = [140, 90, 1040, 690];

    /// The starts of one scenario, with one origin, dataDirectory, hold of the PC and profile.
    pub struct Shack {
        pub start: Start,
        pub origin: String,
    }

    impl Shack {
        /// The same one in every process that is given the folder.
        pub fn in_folder(folder: &Path) -> Self {
            let port = folder.join("port");
            if !port.exists() {
                fs::write(&port, free_port().to_string()).expect("a file of the test");
            }
            let port = fs::read_to_string(&port).expect("a file of the test");
            let mut start = Start::in_folder_at(folder, RadioSetup::Cat).with_settings();
            start.web_bind = Some(format!("127.0.0.1:{port}"));
            start.browser = Browser::RealEdge;
            let origin = format!("http://127.0.0.1:{port}");
            Shack { start, origin }
        }

        /// Starts the program and waits until it is in service, its clock standing: no time of the
        /// shack for its windows has begun to run out.
        #[track_caller]
        pub fn starts(&self) -> TestProgram {
            let program = TestProgram::start(&self.start);
            wait_until("the shack in service", || {
                let life = program.life();
                assert_ne!(life, ShackLife::Ended, "{:?}", program.start_refusal());
                life == ShackLife::InService
            });
            program
        }

        fn title(&self) -> String {
            format!("wsjt-rust \u{b7} {}", self.origin)
        }

        /// Whether it is a main window whose page is connected.
        pub fn is_main(&self, seen: &Seen) -> bool {
            seen.title == self.title() || seen.title.ends_with(&format!(" - {}", self.title()))
        }

        pub fn is_detached(&self, seen: &Seen) -> bool {
            seen.title.ends_with(&format!(" \u{b7} {}", self.title()))
        }

        /// The main windows of this shack that are connected, among all of the desktop.
        pub fn main_windows(&self) -> Vec<Seen> {
            let mut there = windows();
            there.retain(|seen| self.is_main(seen));
            there
        }

        /// Waits until one window stands, the main window, connected, the clock standing; gives it.
        #[track_caller]
        pub fn one_main_window(&self, program: &TestProgram) -> Seen {
            comes(program, "one main window, connected", || {
                match &windows()[..] {
                    [one] if self.is_main(one) => Some(one.clone()),
                    _ => None,
                }
            })
        }

        /// The same, and it is at this place.
        #[track_caller]
        pub fn one_main_window_at(&self, program: &TestProgram, place: [i32; 4]) -> Seen {
            comes(program, "one main window at its place", || {
                let there = windows();
                let is_it = there.len() == 1 && self.is_main(&there[0]) && there[0].place == place;
                is_it.then(|| there[0].clone())
            })
        }

        /// The station A is detached by a click of the operator; waits for its window.
        #[track_caller]
        pub fn detaches(&self, program: &TestProgram) -> Seen {
            program.name_radio();
            program.wait_stations_active();
            let page = Page::of(&self.start.edge_profile, &self.origin);
            let detach = "[data-control=\"detach\"][data-station=\"A\"]";
            // Settings opened by itself where the shack had no radio yet, and stays open.
            waits(program, "Settings", || {
                page.is_shown(SETTINGS_CLOSE).then_some(())
            });
            page.click(SETTINGS_CLOSE);
            waits(program, "the control that detaches", || {
                page.is_shown(detach).then_some(())
            });
            page.click(detach);
            let begun = Instant::now();
            waits(program, "the detached window", || {
                let detached = windows().into_iter().find(|w| self.is_detached(w));
                if detached.is_none() && begun.elapsed() > HANGS - Duration::from_secs(1) {
                    let said = page.eval(
                        "[...document.querySelectorAll('[data-text=result]')]\
                         .map((e) => e.textContent).join(' / ')",
                    );
                    panic!(
                        "no detached window came; the page says {said:?}: {:?}",
                        told()
                    );
                }
                detached
            })
        }
    }

    /// Waits in the PC's time until `look` gives something, the clock of the program going on, so that
    /// the page keeps its link: for what the shack gives no time.
    #[track_caller]
    pub fn waits<T>(program: &TestProgram, what: &str, look: impl FnMut() -> Option<T>) -> T {
        looks_until(program, what, look, || goes_on(program))
    }

    /// The same with the clock standing: for what Edge does within a time of the shack.
    #[track_caller]
    pub fn comes<T>(program: &TestProgram, what: &str, look: impl FnMut() -> Option<T>) -> T {
        looks_until(program, what, look, || thread::sleep(LOOK))
    }

    #[track_caller]
    fn looks_until<T>(
        program: &TestProgram,
        what: &str,
        mut look: impl FnMut() -> Option<T>,
        between: impl Fn(),
    ) -> T {
        let begun = Instant::now();
        let mut has_seen_one = false;
        loop {
            if let Some(found) = look() {
                return found;
            }
            has_seen_one |= !windows().is_empty();
            // Seldom, Edge starts and brings no window: this tells nothing of the shack.
            assert!(
                begun.elapsed() < HANGS || has_seen_one || edges_started(program) == 0,
                "inconclusive: Edge was started and brought no window in {HANGS:?}"
            );
            assert!(begun.elapsed() < HANGS, "{what} did not come: {:?}", told());
            between();
        }
    }

    /// The windows for a text of a failure: on the operator's desktop others are his own, whose
    /// titles are nobody's concern.
    pub fn told() -> Vec<Seen> {
        let mut there = windows();
        for seen in &mut there {
            if !["wsjt-rust", "127.0.0.1"]
                .iter()
                .any(|t| seen.title.contains(t))
            {
                seen.title = "(another title)".into();
            }
        }
        there
    }

    fn goes_on(program: &TestProgram) {
        let begun = Instant::now();
        program.run(CLOCK_MS);
        thread::sleep(REAL.saturating_sub(begun.elapsed()));
    }

    /// The program goes on for this time on its clock, which takes the PC as long at least. The shack
    /// looks at its windows at each step, however slow the PC is.
    pub fn goes_on_for(program: &TestProgram, time: Duration) {
        for _ in 0..time.as_millis().div_ceil(REAL.as_millis()) {
            goes_on(program);
        }
    }

    /// The operator confirms the closing, and the program ends in order: the clock stands from the
    /// beginning of the closing of the windows on, so that only their closing lets the shack end.
    #[track_caller]
    pub fn ends_in_order(mut program: TestProgram) {
        program.closes_to_its_windows();
        let begun = Instant::now();
        while program.closes_on(0) {
            let is_over = begun.elapsed() >= HANGS;
            assert!(!is_over, "the shack still closes its windows: {:?}", told());
        }
        assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
    }

    /// The self-test of the two ways to wait and of the time that goes on: only `comes` leaves the
    /// clock as it is.
    #[test]
    fn the_clock_stands_while_something_comes_and_goes_on_else() {
        let folder = TestFolder::new();
        let program =
            TestProgram::start(&Start::in_folder(&folder, RadioSetup::Cat).with_settings());
        program.wait_in_service();
        let third_look = || {
            let mut looks = 0;
            move || {
                looks += 1;
                (looks == 3).then_some(looks)
            }
        };
        let begun = program.clock.now();
        assert_eq!(comes(&program, "the third look", third_look()), 3);
        assert_eq!(program.clock.now(), begun);
        assert_eq!(waits(&program, "the third look", third_look()), 3);
        assert_eq!(program.clock.now(), begun + 2 * CLOCK_MS);
        goes_on_for(&program, 3 * REAL);
        assert_eq!(program.clock.now(), begun + 5 * CLOCK_MS);
    }

    /// How often the program has started Edge.
    pub fn edges_started(program: &TestProgram) -> usize {
        let started = |h: &Happened| matches!(h, Happened::ProgramStarted(..));
        program.record.count(started)
    }

    /// The end of an Edge's window over its DevTools protocol, for the operator's clicks and keys.
    pub struct Page {
        socket: Socket,
        asked: Cell<u64>,
    }

    impl Page {
        /// The page of this origin in the Edge with this profile.
        #[track_caller]
        pub fn of(profile: &Path, origin: &str) -> Self {
            let port = wait_for("the port of Edge", || {
                let text = fs::read_to_string(profile.join("DevToolsActivePort")).ok()?;
                text.lines().next()?.parse::<u16>().ok()
            });
            let address = format!("127.0.0.1:{port}");
            let id = wait_for("the page in Edge", || {
                let listed = web::ask(&address, &Request::get("/json/list")).json();
                let Json::Array(targets) = listed else {
                    return None;
                };
                targets.into_iter().find_map(|mut target| {
                    let is_page = *target.at(&["type"]) == Json::text("page");
                    let url = format!("{origin}/");
                    let is_ours = *target.at(&["url"]) == Json::Text(url);
                    match target.at(&["id"]) {
                        Json::Text(id) if is_page && is_ours => Some(id.clone()),
                        _ => None,
                    }
                })
            });
            // Without an Origin, as from no page: Edge refuses the socket of a page.
            let opening = web::opening("", &format!("/devtools/page/{id}"), "")
                .without("Origin")
                .without("Sec-WebSocket-Protocol");
            let socket = Socket::open(&address, &opening).expect("the page's DevTools");
            Page {
                socket,
                asked: Cell::new(0),
            }
        }

        fn send(&self, method: &str, params: &str) -> u64 {
            let id = self.asked.get() + 1;
            self.asked.set(id);
            let text = format!(
                "{{\"id\":{id},\"method\":{},\"params\":{params}}}",
                quoted(method)
            );
            self.socket.send(&text);
            id
        }

        #[track_caller]
        pub fn ask(&self, method: &str, params: &str) -> Json {
            let id = Json::Number(self.send(method, params).to_string());
            loop {
                let mut message = self.socket.message();
                if message.members().get("id") == Some(&id) {
                    let result = message.members().remove("result");
                    return result.unwrap_or_else(|| panic!("{method}: {message:?}"));
                }
            }
        }

        /// Waits for the event of this name.
        #[track_caller]
        pub fn event(&self, method: &str) -> Json {
            loop {
                let mut message = self.socket.message();
                if message.members().get("method") == Some(&Json::text(method)) {
                    return message;
                }
            }
        }

        #[track_caller]
        pub fn eval(&self, script: &str) -> Json {
            let params = format!(
                "{{\"expression\":{},\"returnByValue\":true}}",
                quoted(script)
            );
            let mut result = self.ask("Runtime.evaluate", &params);
            let value = result.at(&["result"]).members().remove("value");
            value.unwrap_or_else(|| panic!("{script}: {result:?}"))
        }

        pub fn is_shown(&self, selector: &str) -> bool {
            let of = quoted(selector);
            let script = format!(
                "(() => {{ const e = document.querySelector({of}); \
                 return e !== null && e.checkVisibility() && !e.disabled; }})()"
            );
            self.eval(&script) == Json::Bool(true)
        }

        /// A click of the mouse in the middle of the element, which counts as the operator's own. Edge
        /// drops all input to a page it has not painted yet, on which an operator sees nothing to
        /// click: the click waits for the first paint, and is given once.
        #[track_caller]
        pub fn click(&self, selector: &str) {
            wait_until("the first paint of the page", || {
                let painted = "performance.getEntriesByName('first-contentful-paint').length > 0";
                self.eval(painted) == Json::Bool(true)
            });
            let of = quoted(selector);
            let script = format!(
                "(() => {{ const e = document.querySelector({of}); window.clickOfTheTest = 'none'; \
                 window.addEventListener('click', (c) => {{ window.clickOfTheTest = \
                 e.contains(c.target) && c.isTrusted ? 'arrived' : c.target.outerHTML.slice(0, 80); }}, \
                 {{ capture: true, once: true }}); \
                 e.scrollIntoView({{ block: 'center' }}); const b = e.getBoundingClientRect(); \
                 return `${{b.x + b.width / 2}},${{b.y + b.height / 2}}`; }})()"
            );
            let Json::Text(at) = self.eval(&script) else {
                panic!("the place of {selector}");
            };
            let (x, y) = at.split_once(',').expect("two numbers");
            for (kind, buttons) in [("mousePressed", 1), ("mouseReleased", 0)] {
                let params = format!(
                    "{{\"type\":\"{kind}\",\"x\":{x},\"y\":{y},\"button\":\"left\",\
                     \"buttons\":{buttons},\"clickCount\":1}}"
                );
                self.ask("Input.dispatchMouseEvent", &params);
            }
            let click = self.eval("`${window.clickOfTheTest}, ${document.visibilityState}`");
            assert_eq!(click, Json::text("arrived, visible"), "{selector}");
        }

        /// The operator types a text where the focus is.
        #[track_caller]
        pub fn types(&self, text: &str) {
            for key in text.chars() {
                let key = quoted(&key.to_string());
                let down = format!("{{\"type\":\"keyDown\",\"key\":{key},\"text\":{key}}}");
                self.ask("Input.dispatchKeyEvent", &down);
                let up = format!("{{\"type\":\"keyUp\",\"key\":{key}}}");
                self.ask("Input.dispatchKeyEvent", &up);
            }
        }
    }

    /// A tab of an ordinary window of the same Edge with this address.
    #[track_caller]
    pub fn opens_a_tab(profile: &Path, address: &str) {
        use wsjt_rust_shack::{OperatingSystemStartProgram, StartProgramSeam};
        let mut arguments = own_edge_arguments(profile);
        arguments.extend(["--new-window".into(), address.into()]);
        let mut programs = OperatingSystemStartProgram;
        programs.start("msedge", &arguments).expect("Edge");
    }
}

/// What the process on the desktop does in the tests of this file.
const SCENARIOS: &[edge::Scenario] = &[
    ("main window only", main_window_only),
    ("with detached", with_detached),
    ("detached alone", detached_alone),
    ("typed not given", typed_not_given),
    ("other pages only", other_pages_only),
    ("ends as it asks", ends_as_it_asks),
    ("the whole sequence", the_whole_sequence),
    ("holds the shack", holds_the_shack),
];

fn main_window_only(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let program = shack.starts();
    shack.one_main_window(&program);
    edge::ends_in_order(program);
    assert_eq!(edge::windows(), []);
}

// Proves: TC-103-002-P
// Factor: base; from the requirement: the main window is one of the PC's Edge
#[test]
fn with_edge_the_main_window_closes_with_the_program() {
    edge::on_a_desktop_of_its_own("main window only");
}

fn with_detached(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let program = shack.starts();
    shack.one_main_window(&program);
    shack.detaches(&program);
    assert_eq!(edge::windows().len(), 2);
    edge::ends_in_order(program);
    assert_eq!(edge::windows(), []);
}

// Proves: TC-103-002-P
// Factor: windowsAtEnd=withDetached
#[test]
fn with_edge_the_window_of_a_detached_station_ui_closes_too() {
    edge::on_a_desktop_of_its_own("with detached");
}

fn detached_alone(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let program = shack.starts();
    let main = shack.one_main_window(&program);
    let detached = shack.detaches(&program);
    main.close();
    edge::waits(&program, "the detached window alone", || {
        let there = edge::windows();
        (there.len() == 1 && there[0].window == detached.window).then_some(())
    });
    edge::ends_in_order(program);
    assert_eq!(edge::windows(), []);
}

// Proves: TC-103-002-P
// Factor: windowsAtEnd=detachedAlone
#[test]
fn with_edge_a_detached_window_whose_main_window_is_gone_closes_too() {
    edge::on_a_desktop_of_its_own("detached alone");
}

/// First the operator closes the window himself: Edge asks him, so that the typed change would hold
/// up a closing that is not the shack's.
fn typed_not_given(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let program = shack.starts();
    let main = shack.one_main_window(&program);
    let page = edge::Page::of(&shack.start.edge_profile, &shack.origin);
    // Settings is open: the shack has no radio yet.
    let tab = "[data-overlay=\"settings\"] [data-control=\"section\"][data-choice=\"shack\"]";
    edge::waits(&program, "Settings", || page.is_shown(tab).then_some(()));
    page.click(tab);
    let field = "[data-overlay=\"settings\"] [data-setting=\"callsign\"]";
    edge::waits(&program, "the field of the callsign", || {
        page.is_shown(field).then_some(())
    });
    page.click(field);
    page.types("X");
    page.ask("Page.enable", "{}");
    main.close();
    let mut question = page.event("Page.javascriptDialogOpening");
    let kind = question.at(&["params", "type"]);
    assert_eq!(*kind, crate::common::json::Json::text("beforeunload"));
    page.ask("Page.handleJavaScriptDialog", "{\"accept\":false}");
    page.ask("Page.disable", "{}");
    drop(page);
    assert_eq!(edge::windows().len(), 1, "it stays");
    // Connected, also after a slow question: its page learns that the shack closes.
    shack.one_main_window(&program);
    edge::ends_in_order(program);
    assert_eq!(edge::windows(), []);
}

// Proves: TC-103-002-P
// Factor: windowsAtEnd=typedNotGiven
#[test]
fn with_edge_a_window_with_a_typed_change_closes_without_a_question() {
    edge::on_a_desktop_of_its_own("typed not given");
}

fn other_pages_only(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let program = shack.starts();
    let main = shack.one_main_window(&program);
    edge::opens_a_tab(&shack.start.edge_profile, &shack.origin);
    let title = format!("wsjt-rust \u{b7} {} ", shack.origin);
    let is_tab = |w: &edge::Seen| w.title.starts_with(&title);
    let tab = edge::waits(&program, "the tab, connected", || {
        edge::windows().into_iter().find(is_tab)
    });
    assert_ne!(tab.window, main.window);
    edge::ends_in_order(program);
    let windows = |of: &[edge::Seen]| of.iter().map(|w| w.window).collect::<Vec<_>>();
    assert_eq!(windows(&edge::windows()), [tab.window], "the tab stays");

    let program = shack.starts();
    edge::waits(
        &program,
        "the tab connected again and a main window",
        || {
            let there = edge::windows();
            let both = there.iter().any(is_tab) && there.iter().any(|w| shack.is_main(w));
            (both && there.len() == 2).then_some(())
        },
    );
    edge::ends_in_order(program);
    assert_eq!(windows(&edge::windows()), [tab.window]);
}

// Proves: TC-103-002-N
// Factor: windowsAtStart=otherPagesOnly
#[test]
fn with_edge_a_page_in_a_tab_counts_for_nothing_and_is_never_closed() {
    edge::on_a_desktop_of_its_own("other pages only");
}

/// Edge itself starts only once the closing has begun, when the shack has stopped listening: the
/// window shows no page of the shack. The clock stands from then on, so that the shack can end only
/// because that window has come and is closed.
fn ends_as_it_asks(folder: &Path) {
    let mut shack = edge::Shack::in_folder(folder);
    shack.start.hold_edge = true;
    let mut program = shack.starts();
    assert_eq!(edge::edges_started(&program), 1, "it has asked");
    let asked = program.clock.now();
    program.closes_to_its_windows();
    let since = program.clock.now() - asked;
    assert!(
        since < OPENS_MS,
        "inconclusive: the closing began {since} ms after the asking, when none is awaited any more"
    );
    assert_eq!(edge::windows(), [], "none has come yet");
    assert!(
        program.closes_on(0),
        "it awaits the window it has asked for"
    );

    program.edge_gate.release();
    let released = Instant::now();
    let mut has_come = false;
    // A shack that has ended before a window was seen is no proof yet: that one may still come.
    while !program.pc_released() || !has_come {
        has_come |= !edge::windows().is_empty();
        if released.elapsed() >= HANGS {
            assert!(
                has_come,
                "inconclusive: Edge brought no window in {HANGS:?}"
            );
            panic!("the shack still closes its windows: {:?}", edge::told());
        }
        thread::sleep(edge::LOOK);
    }
    assert_eq!(edge::windows(), [], "none stands once the shack has ended");
    assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
}

// Proves: TC-103-002-E
// Factor: base; from the requirement: the window asked for does not stand yet when the closing begins
#[test]
fn with_edge_no_window_stands_after_a_program_that_ends_as_it_asks_for_its_window() {
    edge::on_a_desktop_of_its_own("ends as it asks");
}

/// The sign that the process of `holds_the_shack` has its window.
const STANDS: &str = "stands";

/// Not a scenario of its own: a program that is ended by force.
fn holds_the_shack(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let program = shack.starts();
    shack.one_main_window_at(&program, edge::PLACE);
    fs::write(folder.join(STANDS), "").expect("a file of the test");
    edge::goes_on_for(&program, 2 * HANGS);
}

/// The proof of the issue: three starts with an end in order between them, then an end by force and
/// one more start.
fn the_whole_sequence(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let program = shack.starts();
    let main = shack.one_main_window(&program);
    main.move_to(edge::PLACE);
    shack.one_main_window_at(&program, edge::PLACE);
    edge::goes_on_for(&program, std::time::Duration::from_secs(1));
    edge::ends_in_order(program);
    assert_eq!(edge::windows(), []);
    for _ in 0..2 {
        let program = shack.starts();
        shack.one_main_window_at(&program, edge::PLACE);
        edge::ends_in_order(program);
        assert_eq!(edge::windows(), []);
    }

    let me = std::env::current_exe().expect("this test program");
    let mut held = std::process::Command::new(me)
        .args(edge::arguments("holds the shack", folder))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the program to end by force");
    let failed = folder.join("holds the shack.failed");
    wait_until("the window of the program to end by force", || {
        let why = fs::read_to_string(&failed).unwrap_or_default();
        assert!(!failed.exists(), "{why}");
        folder.join(STANDS).exists()
    });
    held.kill().expect("its end by force");
    held.wait().expect("its end");
    let left = edge::windows();
    assert_eq!(left.len(), 1, "the window stays: {left:?}");
    // It is one that has still to connect, which the shack awaits.
    wait_until("the left window without its link", || {
        edge::windows().iter().all(|window| !shack.is_main(window))
    });

    let program = shack.starts();
    let main = shack.one_main_window_at(&program, edge::PLACE);
    assert_eq!(main.window, left[0].window, "the left one");
    edge::goes_on_for(&program, std::time::Duration::from_secs(2));
    shack.one_main_window_at(&program, edge::PLACE);
    assert_eq!(edge::edges_started(&program), 0, "none is opened");
    edge::ends_in_order(program);
    assert_eq!(edge::windows(), []);
}

// Proves: TC-103-002-P
// Factor: endOfRun=byForce
#[test]
fn with_edge_one_window_stands_after_every_start_and_none_after_every_end_in_order() {
    edge::on_a_desktop_of_its_own("the whole sequence");
}

/// The self-test of the way to the desktop: a scenario that fails fails the test, and says why.
#[test]
#[should_panic(expected = "a scenario")]
fn a_scenario_that_fails_on_its_desktop_fails_the_test() {
    edge::on_a_desktop_of_its_own("no such one");
}
