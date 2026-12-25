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
use std::process::ExitCode;

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::{
    shack_end_limits, socket_protocol, OperatingSystemOtherShack, OtherShackSeam, Shack, ShackLife,
    ShackStartRefusal, ShackThread,
};

use super::tc_005_004_start_end::{in_service, page, OtherProcess, OTHER_ORIGIN};
use super::tc_005_015_taking_over::{
    ends_in_the_middle, hold_against_renaming, start_with_every_file, tree,
    works_on_with_every_file,
};
use crate::common::json::Json;
use crate::common::program::{
<<<<<<< HEAD
    free_port, is_link_close, listener_takes, log_file, Browser, Happened, RadioSetup, Start,
    TestProgram, NEW_CALLSIGN, STEP_MS,
=======
    free_port, is_link_close, listener_takes, log_file, taken, Browser, Happened, RadioSetup,
    Start, TestProgram, STEP_MS,
>>>>>>> 4964562c29acc4cb2ec1a14553081bed1205b465
};
use crate::common::web::{self, Socket};
use crate::common::{wait_until, TestFolder};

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

// Proves: TC-005-016-P
#[test]
fn a_second_start_opens_the_page_of_the_shack_in_service_which_goes_on_transmitting() {
    let folder = TestFolder::new();
    let first = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    first.calls_cq_on_air(A);
    let from = first.record.len();
    let mut second = TestProgram::start(&Start::in_folder(&folder, RadioSetup::Cat));
    opens_the_page_of(&mut second, &origin_of(&first));
    assert!(first.on_air(A) && first.keyed(), "the CQ goes on");
    let sent = first.sent_messages(A);
    first.run_until("the next CQ", |p| p.sent_messages(A) > sent);
    in_service(&first);
    assert_eq!(first.record.first_from(from, is_link_close), None);
}

// Proves: TC-005-016-N
// Factor: pageOpens=false
#[test]
fn a_second_start_that_cannot_open_the_page_tells_its_origin_and_ends_with_an_error() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    start.browser = Browser::Neither;
    let mut second = TestProgram::start(&start);
    let text = format!("Page not opened \u{b7} {}", origin_of(&first));
    tells(&mut second, &text);
    in_service(&first);
}

/// The settings a second start would work with give no address: the shack that runs gives its own.
// Proves: TC-005-016-E
#[test]
fn a_web_bind_changed_since_the_first_start_leaves_the_address_of_the_shack_that_runs() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    let changed = free_port();
    start.web_bind = Some(format!("127.0.0.1:{changed}"));
    let mut second = TestProgram::start(&start);
    opens_the_page_of(&mut second, &origin_of(&first));
    assert!(listener_takes(changed), "nothing listens there");
}

// Proves: TC-005-016-E
#[test]
fn every_further_start_opens_the_page_also_while_one_is_open() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let first = TestProgram::start(&start);
    first.wait_in_service();
    let open = page(&first);
    for _ in 0..2 {
        let mut second = TestProgram::start(&start);
        opens_the_page_of(&mut second, &origin_of(&first));
    }
    // Fails where the page's socket has ended.
    open.messages_settled();
    in_service(&first);
}

// --- It awaits its settings.

/// The shack that runs gives its origin while it asks for settings, before it is ever in service.
/// The second start answers nothing for it: the question stays, and the operator can answer it.
// Proves: TC-005-016-E
// Factor: while the shack that runs awaits its settings
#[test]
fn a_second_start_opens_the_page_of_a_shack_that_awaits_its_settings_and_still_asks() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let first = TestProgram::start(&start);
    let asked = first.wait_asking();
    let mut second = TestProgram::start(&start);
    opens_the_page_of(&mut second, &origin_of(&first));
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
fn a_second_start_opens_the_page_of_a_closing_shack_which_shows_its_closing() {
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
    opens_the_page_of(&mut second, &origin);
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
    wait_until("the first listens", || first.program().origin().is_some());
    opens_the_page_of(&mut second, &origin_of(&first));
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
    opens_the_page_of(&mut third, &origin_of(&second));
}

<<<<<<< HEAD
/// The second start looks at the PC while the shack stands between its two runs, where a PC let go
/// at the end of the one and claimed again by the other would be free, and again while the new run
/// does not listen yet.
// Proves: TC-005-016-P
// Factor: shackThatRuns=startsAgain
#[test]
fn a_second_start_between_two_runs_waits_and_opens_the_page_of_the_new_run() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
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
    opens_the_page_of(&mut second, &origin_of(&first));
    // One page of its own over both runs, and nothing told.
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
    let start = Start::in_folder(&folder, RadioSetup::Cat);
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

/// The dataDirectory of the second start is there only once it goes on.
=======
/// The dataDirectory of the second start is there only once it goes on; it holds no settings, so the
/// start asks for them as any ordinary start does ('CL-005-24').
>>>>>>> 4964562c29acc4cb2ec1a14553081bed1205b465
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
fn of_two_waiting_starts_one_goes_on_and_the_other_opens_its_page() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let [one, two] = two_waiting(&folder, &start, STEP_MS);
    let ended = |p: &TestProgram| p.life() == ShackLife::Ended;
    wait_until("one of them ended", || ended(&one) || ended(&two));
    let (goes_on, mut other) = if ended(&one) { (two, one) } else { (one, two) };
    goes_into_service(&goes_on);
    opens_the_page_of(&mut other, &origin_of(&goes_on));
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
fn after_a_shack_ended_by_force_a_start_is_the_shack_and_the_next_opens_its_page() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    // Its drop ends the process by force.
    drop(OtherProcess::holds_the_pc_of(&start));
    let first = TestProgram::start(&start);
    goes_into_service(&first);
    let mut second = TestProgram::start(&start);
    opens_the_page_of(&mut second, &origin_of(&first));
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
