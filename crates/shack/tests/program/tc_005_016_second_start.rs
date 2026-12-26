//! TC-005-016 'A second start on the same PC' ('CL-005-22'), on the assembled program.
//!
//! The shack that runs and the second start are two programs of this process on the claim file of
//! the test's folder; they meet each other there as two processes do. Each has a clock of its own,
//! so a wait of the second start costs the shack that runs no time.
//!
//! That the page a second start opens during the closing shows 'Stopping' is TC-010-022's; here the
//! page's socket is given that the shack closes.

use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::{
    app_window_limits, shack_end_limits, socket_protocol, OperatingSystemOtherShack,
    OtherShackSeam, Shack, ShackLife, ShackStartRefusal, ShackThread,
};

use super::tc_005_004_start_end::{in_service, OtherProcess, OTHER_ORIGIN};
use super::tc_005_015_taking_over::{
    ends_in_the_middle, hold_against_renaming, start_with_every_file, tree,
    works_on_with_every_file,
};
use super::tc_103_002_main_window::edge;
use crate::common::json::Json;
use crate::common::program::{
    free_port, is_link_close, listener_takes, log_file, page, taken, Browser, Happened, RadioSetup,
    Start, TestDesktop, TestProgram, WindowKind, CALLSIGN, NEW_CALLSIGN, OTHER, STEP_MS,
};
use crate::common::web::{self, Socket};
use crate::common::{wait_until, TestFolder, HANGS};

const NO_ADDRESS: &str = "Page not opened \u{b7} the shack that runs gives no address";

/// A start with a dataDirectory of its own on the same PC, as another user of Windows has it.
fn of_another_user(folder: &TestFolder, name: &str) -> Start {
    Start {
        lock_file: folder.join("shack.lock"),
        ..Start::in_folder_at(&folder.join(name), RadioSetup::Cat)
    }
}

/// A shack that holds the PC and does not listen yet; it goes on by its `listen_gate`.
#[track_caller]
fn not_listening_yet(start: &mut Start) -> TestProgram {
    start.hold_before_listening = true;
    let program = TestProgram::start(start);
    wait_until("the PC held", || program.listen_gate.is_reached());
    start.hold_before_listening = false;
    program
}

/// A shack that has ended and does not listen, and holds the PC until its radio thread is released.
#[track_caller]
fn ended_and_holding(start: &Start) -> TestProgram {
    let program = TestProgram::start(start);
    program.wait_in_service();
    program.pace.hold(ShackThread::Radio);
    program.pace.wait_held(ShackThread::Radio);
    let _closing = program.confirm_closing();
    program.run(shack_end_limits::CLOSE_WAIT_MS);
    program.run_until("the shack ended", |p| p.life() == ShackLife::Ended);
    let looks = OperatingSystemOtherShack::at(start.lock_file.clone());
    wait_until("no address any more", || looks.origin().is_none());
    program
}

/// The shack ended and holding lets the PC go.
#[track_caller]
fn lets_the_pc_go(mut program: TestProgram) {
    program.pace.release(ShackThread::Radio);
    program.run_to_end();
}

#[track_caller]
fn origin_of(program: &TestProgram) -> String {
    program.program().origin().expect("the origin")
}

/// The second start has ended as one, and did nothing but this at the PC: no station, no key, no
/// listener, no thread of the radio or of the log, no settings file read or changed.
#[track_caller]
fn ends_having_done(second: &mut TestProgram, exit: ExitCode, done: &[Happened]) {
    wait_until("the second start ended", || {
        second.life() == ShackLife::Ended
    });
    assert_eq!(second.start_refusal(), Some(ShackStartRefusal::OtherShack));
    assert_eq!(second.program().origin(), None, "it does not listen");
    assert!(second.stations().is_empty(), "no station started");
    assert_eq!(second.run_to_end(), exit);
    let mut happened = second.record.all();
    assert_eq!(happened.pop(), Some(Happened::PcReleased), "last");
    assert_eq!(happened, done);
    for thread in [ShackThread::Radio, ShackThread::Log] {
        assert_eq!(second.pace.rounds(thread), 0, "{thread:?}");
    }
    assert!(second.keepings.untouched(), "no settings file");
    assert_eq!(second.standard_output.text(), "", "no listening line");
}

/// The second start opens the page of this origin and ends without an error or a text, the clock
/// standing still.
#[track_caller]
fn opens_the_page_of(second: &mut TestProgram, origin: &str) {
    let opened = Happened::AppWindow(origin.to_owned());
    ends_having_done(second, ExitCode::SUCCESS, &[opened]);
}

/// The second start, and not the shack that runs, brings the one main window of the desktop to the
/// front, opens none and ends without an error or a text, the clock standing still.
#[track_caller]
fn shows_the_main_window_of(second: &mut TestProgram, desktop: &TestDesktop) {
    let [main] = desktop.windows().try_into().expect("one main window");
    ends_having_done(
        second,
        ExitCode::SUCCESS,
        &[Happened::WindowToFront(main.id)],
    );
    let there = desktop.windows();
    assert_eq!(there.len(), 1, "no other: {there:?}");
    assert_eq!((there[0].id, there[0].place), (main.id, main.place));
    assert!(!there[0].minimised);
}

/// The operator closes the one main window of the desktop.
#[track_caller]
fn closes_the_main_window(desktop: &TestDesktop) {
    let [main] = desktop.windows().try_into().expect("one main window");
    desktop.goes(main.id);
}

/// The second start tells the text and ends with an error.
#[track_caller]
fn tells(second: &mut TestProgram, text: &str) {
    let told = Happened::Told(text.to_owned());
    ends_having_done(second, ExitCode::FAILURE, &[told]);
}

/// The second start goes on as an ordinary start: in service, its own page opened, nothing told.
#[track_caller]
fn goes_into_service(second: &TestProgram) {
    second.wait_in_service();
    in_service(second);
    assert_eq!(second.start_refusal(), None);
    let origin = origin_of(second);
    let opened = |h: &Happened| matches!(h, Happened::AppWindow(_) | Happened::Told(_));
    let all = second.record.all().into_iter();
    let shown: Vec<Happened> = all.filter(opened).collect();
    assert_eq!(shown, [Happened::AppWindow(origin)]);
}

// --- The shack that runs is in service.

/// The shack in service, transmitting the answer of its Auto in a QSO with OTHER.
#[track_caller]
fn transmitting_in_a_qso(start: &Start) -> TestProgram {
    let first = TestProgram::start_active(start);
    assert!(taken(&first.set_auto(A, true)));
    first.run_until("Auto on", |p| p.auto_on(A));
    first.hears_cq(A);
    let answer = format!("{OTHER} {CALLSIGN}");
    first.run_until("Auto's answer on the air", |p| {
        let sent = p.sent(A);
        p.on_air(A) && p.keyed() && sent.last().is_some_and(|m| m.starts_with(&answer))
    });
    first
}

/// The transmission, the QSO and Auto go on, over the end of this transmission too, and nothing was
/// asked of a window by the shack that runs.
#[track_caller]
fn goes_on_undisturbed(first: &TestProgram, from: usize) {
    assert!(first.on_air(A) && first.keyed(), "it goes on transmitting");
    assert_eq!(first.other_callsign(A).as_deref(), Some(OTHER));
    assert!(first.auto_on(A));
    let sent = first.sent_messages(A);
    first.run_until("the QSO's next transmission", |p| p.sent_messages(A) > sent);
    let last = first.sent(A).pop().expect("a message");
    assert!(last.starts_with(OTHER), "{last}");
    assert!(first.auto_on(A));
    in_service(first);
    let disturbed = |h: &Happened| {
        is_link_close(h)
            || matches!(
                h,
                Happened::AppWindow(_)
                    | Happened::WindowToFront(_)
                    | Happened::WindowToClose(_)
                    | Happened::Told(_)
            )
    };
    let all = first.record.all();
    assert_eq!(first.record.first_from(from, disturbed), None, "{all:?}");
}

// Proves: TC-005-016-P
// Factor: base
#[test]
fn a_second_start_brings_the_main_window_to_the_front_and_the_shack_goes_on_transmitting() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let first = transmitting_in_a_qso(&start);
    let from = first.record.len();
    let mut second = TestProgram::start(&start);
    shows_the_main_window_of(&mut second, &start.desktop);
    goes_on_undisturbed(&first, from);
}

// Proves: TC-005-016-P
// Factor: mainWindow=minimised
#[test]
fn a_second_start_shows_a_minimised_main_window_at_its_place() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let first = transmitting_in_a_qso(&start);
    start.desktop.minimises(start.desktop.ids()[0]);
    let from = first.record.len();
    let mut second = TestProgram::start(&start);
    shows_the_main_window_of(&mut second, &start.desktop);
    goes_on_undisturbed(&first, from);
}

// Proves: TC-005-016-P
// Factor: mainWindow=none
#[test]
fn a_second_start_opens_one_main_window_where_none_stands() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let first = transmitting_in_a_qso(&start);
    closes_the_main_window(&start.desktop);
    let from = first.record.len();
    let mut second = TestProgram::start(&start);
    opens_the_page_of(&mut second, &origin_of(&first));
    assert_eq!(start.desktop.windows().len(), 1);
    goes_on_undisturbed(&first, from);
}

/// The window the shack that runs has asked for at its start.
// Proves: TC-005-016-E
// Factor: mainWindow=askedFor; from the requirement: the shack that runs has asked for it
#[test]
fn a_second_start_awaits_the_main_window_the_shack_has_asked_for_and_then_shows_it() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    start.desktop.opens_later();
    let first = TestProgram::start(&start);
    wait_until("the window asked for", || start.desktop.awaited() == 1);
    let mut second = TestProgram::start(&start);
    second.waits_for_the_pc();
    assert!(second.record.all().is_empty(), "nothing opened yet");
    start
        .desktop
        .one_stands(WindowKind::Main { connected: true });
    shows_the_main_window_of(&mut second, &start.desktop);
    assert_eq!(start.desktop.awaited(), 0, "one in all");
    goes_into_service(&first);
}

/// The window a second start has asked for: the third start awaits that one.
// Proves: TC-005-016-P
// Factor: mainWindow=askedFor
#[test]
fn of_two_second_starts_at_once_one_opens_the_main_window_and_the_other_awaits_it() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let first = transmitting_in_a_qso(&start);
    closes_the_main_window(&start.desktop);
    let from = first.record.len();
    start.desktop.opens_later();
    let mut second = TestProgram::start(&start);
    wait_until("the window asked for", || start.desktop.awaited() == 1);
    let mut third = TestProgram::start(&start);
    third.waits_for_the_pc();
    assert!(third.record.all().is_empty(), "nothing opened");
    start
        .desktop
        .one_stands(WindowKind::Main { connected: false });
    shows_the_main_window_of(&mut third, &start.desktop);
    opens_the_page_of(&mut second, &origin_of(&first));
    assert_eq!(start.desktop.awaited(), 0, "one in all");
    goes_on_undisturbed(&first, from);
}

/// Each desktop has its main window: that of the user who runs the shack is neither shown to the
/// other one nor closed by his start, and at the end the shack closes its own user's alone.
// Proves: TC-005-016-E
// Factor: mainWindow=none; from the requirement: another Windows user starts the program
#[test]
fn a_second_start_of_another_windows_user_opens_a_main_window_on_his_own_desktop() {
    let folder = TestFolder::new();
    let own = of_another_user(&folder, "first").with_settings();
    let other = of_another_user(&folder, "second");
    let mut first = TestProgram::start(&own);
    first.wait_in_service();
    first.shack_settles();
    let of_own = own.desktop.ids();
    let mut second = TestProgram::start(&other);
    opens_the_page_of(&mut second, &origin_of(&first));
    assert_eq!(own.desktop.ids(), of_own);
    let mut third = TestProgram::start(&other);
    shows_the_main_window_of(&mut third, &other.desktop);
    assert_eq!(first.close(), ExitCode::SUCCESS);
    assert!(own.desktop.windows().is_empty());
    assert_eq!(other.desktop.windows().len(), 1, "it stays");
}

/// Two stand by an exception of 'CL-103-02', the one that is not connected before the other.
// Proves: TC-005-016-E
// Factor: base; from the requirement: two main windows, of which one is connected
#[test]
fn of_two_main_windows_a_second_start_shows_the_connected_one() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    // The time in which the shack closes a second one is over.
    first.run(app_window_limits::OPENS_MS);
    let connected = start.desktop.ids()[0];
    let kind = WindowKind::Main { connected: false };
    let other = start.desktop.stands(&origin_of(&first), kind);
    assert_eq!(start.desktop.ids(), [other, connected]);
    let mut second = TestProgram::start(&start);
    let shown = Happened::WindowToFront(connected);
    ends_having_done(&mut second, ExitCode::SUCCESS, &[shown]);
    assert_eq!(start.desktop.ids(), [connected, other]);
}

/// The foremost of the three is neither the first nor the last that came to stand; before it stands
/// the window of a detached StationUI, which is no main window.
// Proves: TC-005-016-E
// Factor: base; from the requirement: several main windows, of which none is connected
#[test]
fn of_several_main_windows_without_a_link_a_second_start_shows_the_foremost() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    // The time in which the shack closes a second one is over.
    first.run(app_window_limits::OPENS_MS);
    let origin = origin_of(&first);
    let oldest = start.desktop.ids()[0];
    start.desktop.loses_the_link(oldest);
    let [foremost, newest] = [(); 2].map(|()| {
        start
            .desktop
            .stands(&origin, WindowKind::Main { connected: false })
    });
    let shows = |window| {
        let mut second = TestProgram::start(&start);
        let shown = Happened::WindowToFront(window);
        ends_having_done(&mut second, ExitCode::SUCCESS, &[shown]);
    };
    // A second start brings it before the others while it alone is connected.
    start.desktop.connects(foremost);
    shows(foremost);
    start.desktop.loses_the_link(foremost);
    let detached = start.desktop.stands(&origin, WindowKind::Detached);
    assert_eq!(start.desktop.ids(), [detached, foremost, newest, oldest]);
    shows(foremost);
    assert_eq!(start.desktop.ids(), [foremost, detached, newest, oldest]);
}

// Proves: TC-005-016-E
// Factor: base; from the requirement: Windows refuses the front
#[test]
fn a_second_start_whose_front_is_refused_opens_none_and_ends_without_an_error() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    first.shack_settles();
    let main = start.desktop.ids()[0];
    start
        .desktop
        .stands("http://127.0.0.1:1", WindowKind::Detached);
    start.desktop.refuses_front();
    let there = start.desktop.windows();
    let mut second = TestProgram::start(&start);
    let shown = Happened::WindowToFront(main);
    ends_having_done(&mut second, ExitCode::SUCCESS, &[shown]);
    assert_eq!(start.desktop.windows(), there, "they stay as they are");
    in_service(&first);
}

// Proves: TC-005-016-N
// Factor: pageOpens=cannotOpen, mainWindow=none
#[test]
fn a_second_start_that_cannot_open_the_page_tells_its_origin_and_ends_with_an_error() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    first.shack_settles();
    // The second start looks at the PC's own windows: none has this origin.
    closes_the_main_window(&start.desktop);
    start.browser = Browser::Neither;
    let mut second = TestProgram::start(&start);
    let text = format!("Page not opened \u{b7} {}", origin_of(&first));
    tells(&mut second, &text);
    in_service(&first);
}

/// The settings a second start would work with give no address: the shack that runs gives its own.
// Proves: TC-005-016-E
// Factor: mainWindow=none; from the requirement: webBind has changed since the first start
#[test]
fn a_web_bind_changed_since_the_first_start_leaves_the_address_of_the_shack_that_runs() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    first.shack_settles();
    // None stands: the second start has to open the origin it has found.
    closes_the_main_window(&start.desktop);
    let changed = free_port();
    start.web_bind = Some(format!("127.0.0.1:{changed}"));
    let mut second = TestProgram::start(&start);
    opens_the_page_of(&mut second, &origin_of(&first));
    assert!(listener_takes(changed), "nothing listens there");
}

// Proves: TC-005-016-E
// Factor: mainWindow=none; from the requirement: after further second starts, a page elsewhere is connected
#[test]
fn every_further_start_shows_the_one_main_window_and_a_page_elsewhere_counts_for_nothing() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    first.shack_settles();
    let open = page(&first);
    for _ in 0..2 {
        let mut second = TestProgram::start(&start);
        shows_the_main_window_of(&mut second, &start.desktop);
    }
    closes_the_main_window(&start.desktop);
    let mut second = TestProgram::start(&start);
    opens_the_page_of(&mut second, &origin_of(&first));
    // Fails where the page's socket has ended.
    open.messages_settled();
    in_service(&first);
}

// --- With the PC's Edge.

/// What the process on the desktop does in the tests of this file.
pub(super) const SCENARIOS: &[edge::Scenario] = &[
    ("second start, open", open_before),
    ("second start, minimised", minimised_before),
    ("second start, covered", covered_before),
    (BY_A_SHORTCUT, started_by_a_shortcut),
    ("the way by the shortcut", covering_works),
];

const BY_A_SHORTCUT: &str = "second start by a shortcut";

/// The shack with its main window at PLACE.
#[track_caller]
fn stands_at_a_place(shack: &edge::Shack) -> TestProgram {
    let first = shack.starts();
    shack.one_main_window(&first).move_to(edge::PLACE);
    shack.one_main_window_at(&first, edge::PLACE);
    first
}

/// A second start on the same desktop opens and closes no window and shows this one, not minimised
/// and at its place. Only the TestFake shows that the second start asks for the front: on a desktop
/// that is not the operator's Windows gives no window the front, which is checked on the installed
/// program.
#[track_caller]
fn shows_with_edge(shack: &edge::Shack, first: &TestProgram, main: &edge::Seen) {
    let number = edge::windows().len();
    let mut second = TestProgram::start(&shack.start);
    edge::waits(first, "the second start ended", || {
        second.run(20);
        (second.life() == ShackLife::Ended).then_some(())
    });
    assert_eq!(second.run_to_end(), ExitCode::SUCCESS);
    assert_eq!(edge::edges_started(&second), 0, "it opens none");
    let shown = edge::waits(first, "the main window shown", || {
        let mut there = edge::windows().into_iter();
        there.find(|seen| seen.window == main.window && !seen.minimised)
    });
    assert!(shack.is_main(&shown), "{shown:?}");
    assert_eq!(shown.place, main.place);
    assert_eq!(edge::windows().len(), number);
}

/// The window of a detached StationUI stands beside it and is not taken for it.
fn open_before(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let first = stands_at_a_place(&shack);
    shack.detaches(&first);
    let [main] = &shack.main_windows()[..] else {
        panic!("one main window: {:?}", edge::windows());
    };
    shows_with_edge(&shack, &first, main);
    edge::ends_in_order(first);
}

// Proves: TC-005-016-P
// Factor: base; from the requirement: with Edge, a detached StationUI's window stands beside the main window
#[test]
fn with_edge_a_second_start_finds_the_main_window_beside_a_detached_one_and_opens_none() {
    edge::on_a_desktop_of_its_own("second start, open");
}

/// Once from a window that was open before, and once from one that was maximised.
fn minimised_before(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let first = stands_at_a_place(&shack);
    for maximised in [false, true] {
        let main = shack.one_main_window(&first);
        if maximised {
            main.maximise();
            edge::waits(&first, "the window maximised", || {
                edge::windows()[0].maximised.then_some(())
            });
        }
        main.minimise();
        let main = edge::waits(&first, "the window minimised", || {
            let seen = shack.one_main_window(&first);
            seen.minimised.then_some(seen)
        });
        shows_with_edge(&shack, &first, &main);
        assert_eq!(edge::windows()[0].maximised, maximised);
    }
    edge::ends_in_order(first);
}

// Proves: TC-005-016-P
// Factor: mainWindow=minimised
#[test]
fn with_edge_a_second_start_shows_a_minimised_main_window_as_it_was_before() {
    edge::on_a_desktop_of_its_own("second start, minimised");
}

/// Not a scenario of its own: the program that the shortcut starts.
fn started_by_a_shortcut(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let mut second = TestProgram::start(&shack.start);
    second.run_until("the second start ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(second.run_to_end(), ExitCode::SUCCESS);
    assert_eq!(edge::edges_started(&second), 0, "it opens none");
}

/// A window of the test that covers the main window, and the shortcut that the test starts from it.
mod covering {
    use std::cell::Cell;
    use std::fs;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::ptr::{null, null_mut};
    use std::sync::mpsc;
    use std::thread;

    use windows_sys::Win32::Foundation::{CloseHandle, POINT, RECT, WAIT_OBJECT_0};
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::System::Threading::{WaitForSingleObject, CREATE_NO_WINDOW};
    use windows_sys::Win32::UI::HiDpi::{
        SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, GetLastInputInfo, SendInput, INPUT, INPUT_0, INPUT_MOUSE, LASTINPUTINFO,
        MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
        MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, MOUSE_EVENT_FLAGS,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetClipCursor, GetCursorPos, GetForegroundWindow,
        GetGUIThreadInfo, GetMessageW, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId,
        SetCursorPos, SetForegroundWindow, SetWindowPos, TranslateMessage, WindowFromPoint,
        GUITHREADINFO, GUI_INMENUMODE, GUI_INMOVESIZE, GUI_POPUPMENUMODE, GUI_SYSTEMMENUMODE,
        HWND_NOTOPMOST, HWND_TOPMOST, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SW_SHOWNORMAL, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    use super::super::stand_in;
    use super::super::tc_103_002_main_window::edge;

    /// The most the program of the shortcut may take: a protection against hanging.
    const PROGRAM_MS: u32 = 60_000;
    /// How far the window reaches over the main window on each side.
    const MARGIN: i32 = 40;
    /// How long the operator has used neither the mouse nor the keyboard in a quiet moment.
    const QUIET_MS: u32 = 5_000;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    #[allow(unsafe_code, reason = "std has nothing for windows and input")]
    pub fn in_front() -> isize {
        // SAFETY: the call takes nothing.
        unsafe { GetForegroundWindow() as isize }
    }

    #[allow(unsafe_code, reason = "std has nothing for windows and input")]
    fn rect(window: isize) -> RECT {
        let mut at = RECT::default();
        // SAFETY: the call takes any handle, and the structure lives through it.
        unsafe { GetWindowRect(window as _, &mut at) };
        at
    }

    pub fn covers(window: isize, main: isize) -> bool {
        let (over, under) = (rect(window), rect(main));
        over.left <= under.left
            && over.top <= under.top
            && over.right >= under.right
            && over.bottom >= under.bottom
    }

    pub fn middle(window: isize) -> POINT {
        let at = rect(window);
        POINT {
            x: (at.left + at.right) / 2,
            y: (at.top + at.bottom) / 2,
        }
    }

    /// Whether a click at this point is one on this window.
    #[allow(unsafe_code, reason = "std has nothing for windows and input")]
    pub fn is_at(window: isize, point: POINT) -> bool {
        // SAFETY: the call takes any point.
        unsafe { WindowFromPoint(point) as isize == window }
    }

    /// When the mouse or the keyboard was last used, by the operator or by a program, in the ms of
    /// GetTickCount.
    #[allow(unsafe_code, reason = "std has nothing for windows and input")]
    pub fn last_input() -> u32 {
        let mut last = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: the structure lives through the call and tells its size.
        let told = unsafe { GetLastInputInfo(&mut last) };
        assert_ne!(told, 0, "inconclusive: Windows tells no last input");
        last.dwTime
    }

    /// The operator uses nothing: no input for QUIET_MS, no key or button held, and in the window he
    /// works in no menu, no moving and no dragging, which a click elsewhere would end.
    #[allow(unsafe_code, reason = "std has nothing for windows and input")]
    pub fn is_quiet() -> bool {
        // SAFETY: the calls take these values, zero is a value of every field of the structure, and
        // it lives through its call and tells its size.
        unsafe {
            let mut works_in: GUITHREADINFO = std::mem::zeroed();
            works_in.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            let busy = GUI_INMENUMODE | GUI_INMOVESIZE | GUI_POPUPMENUMODE | GUI_SYSTEMMENUMODE;
            GetTickCount().wrapping_sub(last_input()) >= QUIET_MS
                && (0x01..=0xFE).all(|key| GetAsyncKeyState(key) >= 0)
                && GetGUIThreadInfo(0, &mut works_in) != 0
                && works_in.flags & busy == 0
                && works_in.hwndCapture.is_null()
        }
    }

    /// A pixel as SendInput takes it, of 65536 over all screens, which begin at `from`.
    fn absolute(pixel: i32, from: i32, size: i32) -> i32 {
        let (pixel, size) = (i64::from(pixel) - i64::from(from), i64::from(size));
        ((pixel * 65_536 + size - 1) / size) as i32
    }

    #[test]
    fn a_pixel_goes_into_the_scale_of_the_screens_and_back() {
        for (from, size) in [(0, 1920), (-2560, 6400), (-1080, 2520)] {
            for pixel in from..from + size {
                let given = i64::from(absolute(pixel, from, size));
                assert!((0..65_536).contains(&given));
                assert_eq!(given * i64::from(size) / 65_536, i64::from(pixel - from));
            }
        }
    }

    #[allow(unsafe_code, reason = "std has nothing for windows and input")]
    fn cursor() -> Option<POINT> {
        let mut at = POINT::default();
        // SAFETY: the structure lives through the call.
        (unsafe { GetCursorPos(&mut at) } != 0).then_some(at)
    }

    /// What the operator had before the test: the window in front, and the place of his mouse. He has
    /// both again when it is dropped, unless he has gone elsewhere himself.
    pub struct Operators {
        front: isize,
        /// Where the mouse was, and where the click has put it.
        mouse: Cell<Option<(POINT, POINT)>>,
        /// The address in the title of each window of the shack.
        address: String,
    }

    impl Operators {
        /// Before the shack opens its window.
        pub fn now(origin: &str) -> Self {
            Operators {
                front: in_front(),
                mouse: Cell::new(None),
                address: origin.trim_start_matches("http://").to_owned(),
            }
        }

        /// Clicks once in the middle of this window of the test, and only in a quiet moment in which
        /// that window is the one there; says whether it did. Windows lets no input of the operator
        /// between the move and the click.
        #[allow(unsafe_code, reason = "std has nothing for windows and input")]
        pub fn clicks(&self, window: isize) -> bool {
            let to = middle(window);
            let mut within = RECT::default();
            // SAFETY: the structure lives through the call, and the others take these values.
            let (told, [left, top, width, height]) = unsafe {
                let of_all = [
                    SM_XVIRTUALSCREEN,
                    SM_YVIRTUALSCREEN,
                    SM_CXVIRTUALSCREEN,
                    SM_CYVIRTUALSCREEN,
                ];
                (
                    GetClipCursor(&mut within),
                    of_all.map(|of| GetSystemMetrics(of)),
                )
            };
            // Another program can keep the mouse in an area of its own.
            let can_go_there = told != 0
                && (within.left..within.right).contains(&to.x)
                && (within.top..within.bottom).contains(&to.y);
            let Some(from) = cursor().filter(|_| can_go_there && width > 0 && height > 0) else {
                return false;
            };
            let event = |dx, dy, flags: MOUSE_EVENT_FLAGS| INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx,
                        dy,
                        mouseData: 0,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            let click = [
                event(
                    absolute(to.x, left, width),
                    absolute(to.y, top, height),
                    MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                ),
                event(0, 0, MOUSEEVENTF_LEFTDOWN),
                event(0, 0, MOUSEEVENTF_LEFTUP),
            ];
            // The last looks before it is sent.
            if !is_quiet() || !is_at(window, to) {
                return false;
            }
            // SAFETY: the events live through the call, which is told their number and size.
            let sent = unsafe {
                SendInput(
                    click.len() as u32,
                    click.as_ptr(),
                    std::mem::size_of::<INPUT>() as i32,
                )
            };
            self.mouse.set(Some((from, to)));
            assert_eq!(
                sent as usize,
                click.len(),
                "inconclusive: Windows did not take the click"
            );
            true
        }

        /// Whether no window is in front, or one of this test or of its shack.
        #[allow(unsafe_code, reason = "std has nothing for windows and input")]
        fn front_is_the_tests(&self) -> bool {
            let front = in_front();
            let mut process = 0;
            // SAFETY: the call takes any handle, and the number lives through it.
            unsafe { GetWindowThreadProcessId(front as _, &mut process) };
            let is_the_shacks =
                |seen: &edge::Seen| seen.window == front && seen.title.contains(&self.address);
            front == 0 || process == std::process::id() || edge::windows().iter().any(is_the_shacks)
        }
    }

    impl Drop for Operators {
        #[allow(unsafe_code, reason = "std has nothing for windows and input")]
        fn drop(&mut self) {
            if let (Some((from, to)), Some(at)) = (self.mouse.get(), cursor()) {
                if (at.x - to.x).abs() <= 1 && (at.y - to.y).abs() <= 1 {
                    // SAFETY: the call takes any place.
                    unsafe { SetCursorPos(from.x, from.y) };
                }
            }
            if self.front != 0 && self.front_is_the_tests() {
                // SAFETY: the call takes any handle, also of a window that has gone.
                unsafe { SetForegroundWindow(self.front as _) };
            }
        }
    }

    /// The window, above all others without the focus, which only a click gives it. It goes with the
    /// process.
    #[allow(unsafe_code, reason = "std has nothing for windows and input")]
    pub fn opens_over(main: isize) -> isize {
        let (made, window) = mpsc::channel();
        thread::spawn(move || {
            let (class, text) = (
                wide("STATIC"),
                wide("Test TC-005-016: please touch nothing for some seconds"),
            );
            // SAFETY: the texts and the structures live through the calls, null is allowed where it
            // is given, and the window belongs to this thread, which works off its messages.
            unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let at = rect(main);
                // SS_NOTIFY: a click in its area is a click on it.
                let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE | 0x0100;
                let window = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    text.as_ptr(),
                    style,
                    at.left - MARGIN,
                    at.top - MARGIN,
                    at.right - at.left + 2 * MARGIN,
                    at.bottom - at.top + 2 * MARGIN,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                );
                for place in [HWND_TOPMOST, HWND_NOTOPMOST] {
                    let as_it_is = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                    SetWindowPos(window, place, 0, 0, 0, 0, as_it_is);
                }
                let _ = made.send(window as isize);
                let mut message: MSG = std::mem::zeroed();
                while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        });
        let window = window.recv().expect("the thread of the window");
        assert_ne!(window, 0, "inconclusive: no window of the test");
        window
    }

    /// A shortcut to this test program in this scenario. The program is a copy without a console,
    /// as the product is: a console's window would take the focus.
    pub fn shortcut(folder: &Path, scenario: &str) -> PathBuf {
        let me = std::env::current_exe().expect("this test program");
        let mut program = fs::read(me).expect("its file");
        let header = u32::from_le_bytes(program[0x3C..0x40].try_into().expect("4 bytes")) as usize;
        let subsystem = header + 24 + 68;
        program[subsystem..subsystem + 2].copy_from_slice(&stand_in::WINDOWS_PROGRAM.to_le_bytes());
        let copy = folder.join("second start.exe");
        fs::write(&copy, &program).expect("the copy");
        assert_eq!(stand_in::subsystem(&copy), stand_in::WINDOWS_PROGRAM);

        let link = folder.join("second start.lnk");
        let given = edge::arguments(scenario, folder)
            .iter()
            .map(|argument| format!("\"{argument}\""))
            .collect::<Vec<_>>()
            .join(" ");
        let text = |of: &str| format!("'{}'", of.replace('\'', "''"));
        let script = format!(
            "$l = (New-Object -ComObject WScript.Shell).CreateShortcut({}); \
             $l.TargetPath = {}; $l.Arguments = {}; $l.Save()",
            text(&link.to_string_lossy()),
            text(&copy.to_string_lossy()),
            text(&given),
        );
        let made = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let is_made = made.is_ok_and(|status| status.success()) && link.exists();
        assert!(is_made, "inconclusive: no shortcut");
        link
    }

    /// Starts the shortcut as the desktop does and waits for the end of its program.
    #[allow(unsafe_code, reason = "std starts no shortcut as the desktop does")]
    pub fn starts(link: &Path) {
        let file = wide(&link.to_string_lossy());
        // SAFETY: the structure is plain data, for which zero is a value; it and the text live
        // through the call, and the handle of the process is closed once.
        unsafe {
            let mut execute: SHELLEXECUTEINFOW = std::mem::zeroed();
            execute.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            execute.fMask = SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS;
            execute.lpFile = file.as_ptr();
            execute.nShow = SW_SHOWNORMAL;
            let started = ShellExecuteExW(&mut execute);
            let is_there = started != 0 && !execute.hProcess.is_null();
            assert!(is_there, "inconclusive: the shortcut did not start");
            let ended = WaitForSingleObject(execute.hProcess, PROGRAM_MS);
            CloseHandle(execute.hProcess);
            assert_eq!(ended, WAIT_OBJECT_0, "the second start did not end");
        }
    }
}

/// The second start by the shortcut has done what `started_by_a_shortcut` says.
#[track_caller]
fn starts_by(link: &Path, folder: &Path) {
    covering::starts(link);
    let failed = fs::read_to_string(folder.join(format!("{BY_A_SHORTCUT}.failed")));
    let passed = folder.join(format!("{BY_A_SHORTCUT}.passed")).exists();
    assert!(passed, "{}", failed.unwrap_or_default());
}

fn covering_works(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    let first = stands_at_a_place(&shack);
    let main = shack.one_main_window(&first);
    let link = covering::shortcut(folder, BY_A_SHORTCUT);
    let over = covering::opens_over(main.window);
    assert!(covering::covers(over, main.window) && !covering::covers(main.window, over));
    // A click there is one on the window of the test, and not on the one it covers.
    let middle = covering::middle(over);
    assert!(covering::is_at(over, middle) && !covering::is_at(main.window, middle));
    starts_by(&link, folder);
    assert_eq!(shack.one_main_window_at(&first, edge::PLACE), main);
    edge::ends_in_order(first);
}

/// The self-test of what the test by hand works with; the click, the focus and the front show only on
/// the operator's desktop.
#[test]
fn the_window_that_covers_and_the_shortcut_of_the_test_by_hand_work() {
    edge::on_a_desktop_of_its_own("the way by the shortcut");
}

/// Waits until it holds, the program going on; where it does not come, the run shows nothing.
#[track_caller]
fn comes_or_inconclusive(first: &TestProgram, missing: &str, mut holds: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !holds() {
        assert!(begun.elapsed() < HANGS, "inconclusive: {missing}");
        edge::goes_on_for(first, Duration::from_millis(100));
    }
}

/// On the operator's desktop: his own windows are there too, so that only those of this shack's
/// origin count. The click of the test gives its own window the focus, as one of the operator would;
/// the test asks for the front of no window until it has read which one has it.
fn covered_before(folder: &Path) {
    let shack = edge::Shack::in_folder(folder);
    // Dropped after the program, also where the test fails.
    let operators = covering::Operators::now(&shack.origin);
    let first = shack.starts();
    let one_main = |what: &str, place: Option<[i32; 4]>| {
        edge::waits(&first, what, || match &shack.main_windows()[..] {
            [one] if place.unwrap_or(one.place) == one.place => Some(one.clone()),
            _ => None,
        })
    };
    one_main("the main window", None).move_to(edge::PLACE);
    let main = one_main("the main window at its place", Some(edge::PLACE));
    let link = covering::shortcut(folder, BY_A_SHORTCUT);
    let no_quiet = "no quiet moment at the mouse and the keyboard";
    comes_or_inconclusive(&first, no_quiet, covering::is_quiet);
    let over = covering::opens_over(main.window);
    let no_click = "no quiet moment in which the window of the test was the one at its middle";
    comes_or_inconclusive(&first, no_click, || operators.clicks(over));
    let no_focus = "the window of the test did not get the focus";
    comes_or_inconclusive(&first, no_focus, || covering::in_front() == over);
    let clicked = covering::last_input();
    // The click is over.
    edge::goes_on_for(&first, Duration::from_secs(1));
    assert!(
        covering::in_front() == over && covering::covers(over, main.window),
        "inconclusive: the window of the test lost the focus or does not cover the main window"
    );
    starts_by(&link, folder);
    edge::goes_on_for(&first, Duration::from_secs(1));
    let front = covering::in_front();
    // An input of the operator could have brought a window to the front, or kept one from it.
    assert_eq!(
        covering::last_input(),
        clicked,
        "inconclusive: the mouse or the keyboard was used after the click of the test"
    );
    assert_ne!(front, over, "the window of the test is still in front");
    assert_eq!(front, main.window, "a third window is in front");
    assert_eq!(shack.main_windows(), [main], "one, as it was");
    in_service(&first);
    edge::ends_in_order(first);
}

/// The argument of this test program, a filter that no test's name meets, by which the test by hand
/// goes to the operator's desktop. No TestSuite gives it.
const BY_HAND: &str = "on-the-operators-desktop";

/// It proves no VerificationCase: the front is checked on the installed program. It is started by
/// hand, with `--ignored` and BY_HAND, while nobody uses the mouse or the keyboard, because it needs
/// the desktop the operator works at, where alone Windows gives a window the front; it takes the
/// focus there, clicks once in the window it opens, and his input can spoil it. Without BY_HAND, as
/// shack-simulator runs it, it does nothing and is skipped.
#[test]
#[ignore = "started by hand: it takes the focus and clicks once on the operator's desktop"]
fn by_hand_a_second_start_by_a_shortcut_brings_a_covered_main_window_to_the_front() {
    if !std::env::args().any(|argument| argument == BY_HAND) {
        println!("skipped: it takes the operator's desktop, which only {BY_HAND} asks for");
        return;
    }
    edge::on_the_operators_desktop("second start, covered");
}

// --- It awaits its settings.

/// The shack that runs gives its origin while it asks for settings, before it is ever in service.
/// The second start answers nothing for it: the question stays, and the operator can answer it.
// Proves: TC-005-016-E
// Factor: base; from the requirement: the shack that runs awaits its settings
#[test]
fn a_second_start_shows_the_window_of_a_shack_that_awaits_its_settings_and_still_asks() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let first = TestProgram::start(&start);
    let asked = first.wait_asking();
    first.shack_settles();
    let mut second = TestProgram::start(&start);
    shows_the_main_window_of(&mut second, &start.desktop);
    first.run(STEP_MS);
    assert_eq!(first.life(), ShackLife::AwaitingSettings);
    assert_eq!(first.wait_asking(), asked, "it asks for the same directory");
    assert!(taken(&first.create_settings()));
    goes_into_service(&first);
}

// --- It is closing.

// Proves: TC-005-016-P
// Factor: shackThatRuns=closing
#[test]
fn a_second_start_shows_the_window_of_a_closing_shack_which_shows_its_closing() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut first = TestProgram::start_active(&start);
    // The radio thread is held, so that the link cannot close: the shack waits for it.
    first.pace.hold(ShackThread::Radio);
    first.pace.wait_held(ShackThread::Radio);
    let _closing = first.confirm_closing();
    first.run_until("the wait for the link", |p| {
        p.life() == ShackLife::Finishing
    });
    let origin = origin_of(&first);
    let mut second = TestProgram::start(&start);
    shows_the_main_window_of(&mut second, &start.desktop);
    assert_eq!(first.life(), ShackLife::Finishing, "it closes on");
    let opening = web::opening(&origin, socket_protocol::PATH, socket_protocol::SUBPROTOCOL);
    let address = origin.trim_start_matches("http://");
    let opened = Socket::open(address, &opening).expect("the page's socket");
    assert_eq!(shack_closing_given(&opened), Json::Bool(true));
    first.pace.release(ShackThread::Radio);
    assert_eq!(first.run_to_end(), ExitCode::SUCCESS);
}

/// The first shack_closing the socket is given.
#[track_caller]
fn shack_closing_given(socket: &Socket) -> Json {
    loop {
        let mut message = socket.message();
        if let Some(Json::Object(values)) = message.members().get("values") {
            if let Some(closing) = values.get("shack_closing") {
                return closing.clone();
            }
        }
    }
}

// --- It holds the PC and gives no address.

// Proves: TC-005-016-P
// Factor: shackThatRuns=notListeningYet
#[test]
fn a_second_start_waits_for_a_shack_that_does_not_listen_yet() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = not_listening_yet(&mut start);
    let mut second = TestProgram::start(&start);
    second.waits_for_the_pc();
    second.run(Shack::ORIGIN_WAIT_MS / 2);
    second.waits_for_the_pc();
    first.listen_gate.release();
    wait_until("the first's window", || start.desktop.windows().len() == 1);
    shows_the_main_window_of(&mut second, &start.desktop);
    goes_into_service(&first);
}

// Proves: TC-005-016-P
// Factor: shackThatRuns=endsBeforeListening
#[test]
fn a_second_start_goes_on_where_the_first_ends_before_it_listens() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let taken_port = TcpListener::bind("127.0.0.1:0").expect("a port");
    start.web_bind = Some(taken_port.local_addr().expect("its address").to_string());
    let mut first = not_listening_yet(&mut start);
    start.web_bind = None;
    let second = TestProgram::start(&start);
    second.waits_for_the_pc();
    first.listen_gate.release();
    assert_eq!(first.run_to_end(), ExitCode::FAILURE);
    goes_into_service(&second);
    let mut third = TestProgram::start(&start);
    shows_the_main_window_of(&mut third, &start.desktop);
}

/// The second start looks at the PC while the shack stands between its two runs, where a PC let go
/// at the end of the one and claimed again by the other would be free, and again while the new run
/// does not listen yet.
// Proves: TC-005-016-P
// Factor: shackThatRuns=startsAgain
#[test]
fn a_second_start_between_two_runs_waits_and_shows_the_window_of_the_new_run() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let mut first = TestProgram::start(&start);
    first.wait_in_service();
    first.listen_gate.hold();
    first.stops_between_two_runs(NEW_CALLSIGN);
    let mut second = TestProgram::start(&start);
    second.waits_for_the_pc();
    first.restart_gate.release();
    wait_until("the new run before it listens", || {
        first.listen_gate.is_waiting()
    });
    second.waits_for_the_pc();
    second.run(Shack::ORIGIN_WAIT_MS / 2);
    second.waits_for_the_pc();
    assert!(second.record.all().is_empty(), "nothing opened or told");
    first.listen_gate.release();
    first.runs_again();
    wait_until("the new run listens", || first.program().origin().is_some());
    shows_the_main_window_of(&mut second, &start.desktop);
    // One window of its own over both runs, and nothing told.
    goes_into_service(&first);
    assert_eq!(first.callsign().as_deref(), Some(NEW_CALLSIGN));
    let released = first.record.count(|h| *h == Happened::PcReleased);
    assert_eq!(released, 0, "the PC is the first's still");
}

/// The run before listened, the new one never does: its address is taken between the two.
// Proves: TC-005-016-E
// Factor: shackThatRuns=endsBeforeListening
#[test]
fn a_second_start_between_two_runs_goes_on_where_the_new_run_is_refused() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let mut first = TestProgram::start(&start);
    first.wait_in_service();
    let origin = origin_of(&first);
    first.stops_between_two_runs(NEW_CALLSIGN);
    let second = TestProgram::start(&start);
    second.waits_for_the_pc();
    let address = origin.trim_start_matches("http://");
    let _taken = TcpListener::bind(address).expect("the address, free between the runs");
    first.restart_gate.release();
    first.runs_again();
    assert_eq!(first.run_to_end(), ExitCode::FAILURE);
    let text = format!("Page not served \u{b7} another program uses the address \u{b7} {address}");
    assert_eq!(first.texts(), [text], "refused before it listened");
    goes_into_service(&second);
    assert_eq!(second.callsign().as_deref(), Some(NEW_CALLSIGN));
}

/// The dataDirectory of the second start is there only once it goes on; it holds no settings, so the
/// start asks for them as any ordinary start does ('CL-005-24').
// Proves: TC-005-016-P
// Factor: shackThatRuns=hasEnded
#[test]
fn a_second_start_goes_on_once_a_shack_that_has_ended_lets_the_pc_go() {
    let folder = TestFolder::new();
    let first = ended_and_holding(&of_another_user(&folder, "first").with_settings());
    let start = of_another_user(&folder, "second");
    let second = TestProgram::start(&start);
    second.waits_for_the_pc();
    second.run(Shack::ORIGIN_WAIT_MS / 2);
    second.waits_for_the_pc();
    assert!(!start.data_directory.exists(), "nothing created");
    lets_the_pc_go(first);
    second.wait_asking();
    assert!(taken(&second.create_settings()));
    goes_into_service(&second);
    assert!(start.data_directory.join("Logs").is_dir(), "ready");
}

// Proves: TC-005-016-N
// Factor: shackThatRuns=givesNoAddress
#[test]
fn a_second_start_without_an_address_ends_with_an_error_at_its_time_and_not_before() {
    let folder = TestFolder::new();
    let first = not_listening_yet(&mut of_another_user(&folder, "first").with_settings());
    let start = of_another_user(&folder, "second");
    let mut second = TestProgram::start(&start);
    second.waits_for_the_pc();
    second.run(Shack::ORIGIN_WAIT_MS - 1);
    second.waits_for_the_pc();
    assert!(second.record.all().is_empty(), "nothing opened or told");
    second.clock.step(1);
    tells(&mut second, NO_ADDRESS);
    assert!(!start.data_directory.exists(), "nothing created");
    first.listen_gate.release();
    goes_into_service(&first);
}

// --- Two second starts that wait at once.

/// Two starts that wait for the PC, `ms` on by their clocks when it becomes free.
#[track_caller]
fn two_waiting(folder: &TestFolder, start: &Start, ms: i64) -> [TestProgram; 2] {
    let first = ended_and_holding(&of_another_user(folder, "first").with_settings());
    let waiting = [TestProgram::start(start), TestProgram::start(start)];
    for second in &waiting {
        second.waits_for_the_pc();
        second.run(ms);
        second.waits_for_the_pc();
    }
    lets_the_pc_go(first);
    waiting
}

// Proves: TC-005-016-E
// Factor: shackThatRuns=hasEnded
#[test]
fn of_two_waiting_starts_one_goes_on_and_the_other_shows_its_window() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let [one, two] = two_waiting(&folder, &start, STEP_MS);
    let ended = |p: &TestProgram| p.life() == ShackLife::Ended;
    wait_until("one of them ended", || ended(&one) || ended(&two));
    let (goes_on, mut other) = if ended(&one) { (two, one) } else { (one, two) };
    goes_into_service(&goes_on);
    shows_the_main_window_of(&mut other, &start.desktop);
}

/// The one that goes on does not listen yet: the other's time counts from its own start, of which
/// it had waited a part before the PC was free.
// Proves: TC-005-016-E
// Factor: shackThatRuns=givesNoAddress
#[test]
fn a_waiting_start_counts_its_time_from_its_own_start_also_when_another_took_the_pc() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    start.hold_before_listening = true;
    let waited = Shack::ORIGIN_WAIT_MS / 2;
    let [one, two] = two_waiting(&folder, &start, waited);
    let holds = |p: &TestProgram| p.listen_gate.is_reached();
    wait_until("one of them has the PC", || holds(&one) || holds(&two));
    let (goes_on, mut other) = if holds(&one) { (one, two) } else { (two, one) };
    other.run(Shack::ORIGIN_WAIT_MS - waited - 1);
    other.waits_for_the_pc();
    other.clock.step(1);
    tells(&mut other, NO_ADDRESS);
    goes_on.listen_gate.release();
    goes_into_service(&goes_on);
}

// --- An address left by an earlier run.

/// One that can be removed and one that another program holds against it, as one of another user
/// may stay.
// Proves: TC-005-016-E
// Factor: shackThatRuns=notListeningYet
#[test]
fn an_address_left_by_an_earlier_run_is_not_opened_and_is_in_nobodys_way() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let left = ["shack-1-1.origin", "shack-2-2.origin"].map(|name| folder.join(name));
    for file in &left {
        fs::write(file, format!("{OTHER_ORIGIN}\n")).expect("a file of the test");
    }
    let held = hold_against_renaming(&left[1]);
    let first = not_listening_yet(&mut start);
    // The second start is on a desktop of its own, where it opens the origin it has found.
    start.desktop = TestDesktop::default();
    let mut second = TestProgram::start(&start);
    second.waits_for_the_pc();
    first.listen_gate.release();
    wait_until("the first listens", || first.program().origin().is_some());
    opens_the_page_of(&mut second, &origin_of(&first));
    assert!(left[1].exists(), "this one could not go");
    drop(held);
}

// Proves: TC-005-016-E
// Factor: shackThatRuns=hasEnded
#[test]
fn after_a_shack_ended_by_force_a_start_is_the_shack_and_the_next_shows_its_window() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    // Its drop ends the process by force.
    drop(OtherProcess::holds_the_pc_of(&start));
    let first = TestProgram::start(&start);
    goes_into_service(&first);
    let mut second = TestProgram::start(&start);
    shows_the_main_window_of(&mut second, &start.desktop);
}

// --- The dataDirectory of a start that waits.

/// With everything of an earlier version to take over, and with a taking over that an earlier start
/// ended in: both are left as they are until the start goes on, which then makes the dataDirectory
/// ready.
// Proves: TC-005-016-E
// Factor: shackThatRuns=hasEnded
#[test]
fn a_waiting_start_leaves_its_data_directory_as_it_is_and_makes_it_ready_once_it_goes_on() {
    for unfinished in [false, true] {
        println!("an unfinished taking over: {unfinished}");
        let folder = TestFolder::new();
        let mut start = start_with_every_file(&folder);
        if unfinished {
            ends_in_the_middle(&mut start, 5);
        }
        let there = || {
            start
                .data_directory
                .exists()
                .then(|| tree(&start.data_directory))
        };
        let (before, earlier) = (there(), tree(&start.program_directory));
        assert_eq!(before.is_some(), unfinished);
        let first = ended_and_holding(&of_another_user(&folder, "first").with_settings());
        let second = TestProgram::start(&start);
        second.waits_for_the_pc();
        second.run(Shack::ORIGIN_WAIT_MS / 2);
        second.waits_for_the_pc();
        assert_eq!(there(), before);
        assert_eq!(tree(&start.program_directory), earlier);
        assert!(second.keepings.untouched(), "no settings file read");
        lets_the_pc_go(first);
        goes_into_service(&second);
        works_on_with_every_file(&second);
    }
}

// --- A start that goes on and is then refused.

/// It waits without a text, goes on once the first has ended, and ends with an error for its own
/// cause.
#[track_caller]
fn goes_on_and_is_refused(
    folder: &TestFolder,
    start: &Start,
    refusal: ShackStartRefusal,
    text: &str,
) {
    let first = ended_and_holding(&of_another_user(folder, "first").with_settings());
    let mut second = TestProgram::start(start);
    second.waits_for_the_pc();
    assert!(
        second.record.all().is_empty(),
        "nothing told while it waits"
    );
    lets_the_pc_go(first);
    second.run_until("the second ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(second.start_refusal(), Some(refusal));
    assert_eq!(second.run_to_end(), ExitCode::FAILURE);
    assert_eq!(second.texts(), [text]);
}

// Proves: TC-005-016-E
// Factor: shackThatRuns=hasEnded
#[test]
fn a_waiting_start_that_goes_on_to_a_taken_port_ends_for_it() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    let taken_port = TcpListener::bind("127.0.0.1:0").expect("a port");
    let web_bind = taken_port.local_addr().expect("its address").to_string();
    let text = format!("Page not served \u{b7} another program uses the address \u{b7} {web_bind}");
    start.web_bind = Some(web_bind);
    goes_on_and_is_refused(&folder, &start, ShackStartRefusal::ListenerRefused, &text);
}

// Proves: TC-005-016-E
// Factor: shackThatRuns=hasEnded
#[test]
fn a_waiting_start_that_goes_on_to_an_unreadable_log_file_ends_for_it() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let log = log_file(&start.data_directory);
    fs::create_dir_all(&log).expect("the unreadable log file");
    let text = format!("Log file read error \u{b7} {}", log.display());
    goes_on_and_is_refused(&folder, &start, ShackStartRefusal::ShackLogUnusable, &text);
}

// Proves: TC-005-016-E
// Factor: shackThatRuns=hasEnded
#[test]
fn a_waiting_start_that_goes_on_to_a_data_directory_that_is_not_ready_ends_for_it() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    fs::write(&start.data_directory, "a file, no folder").expect("a file in its place");
    let path = start.data_directory.display();
    let text = format!("Data folder not ready \u{b7} {path}");
    let refusal = ShackStartRefusal::DataDirectoryNotReady;
    goes_on_and_is_refused(&folder, &start, refusal, &text);
}
