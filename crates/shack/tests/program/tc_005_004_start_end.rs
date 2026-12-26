//! TC-005-004 'The start and the end of the shack' ('CL-005-09'), on the assembled program.
//!
//! The runs with more than one station use the stand-in FlexRadio at FlexSessionSeam
//! ('flex-waits'); slicesOffered 1 is the IC-7300 stand-in over CAT.
//!
//! The order at the radio is read from the record of the OutsideThings: the release of the
//! transmitter before the close of the link, where the link can key the radio ('CL-008-09').
//!
//! A BrowserPage is the tests' own WebSocket client at the program's listener: of a page, a tab, a
//! window or a browser that closes the shack sees only that the socket ends. A close request goes to
//! the product's own session window.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use wsjt_rust_radiocontroller::{HaltCause, HamlibExchange, SliceLostAnswer};
use wsjt_rust_settings::StationLetter::{self, A, B, C, D};
use wsjt_rust_settings::{OperatingMode, SettingChange, SettingsQuestion};
use wsjt_rust_shack::{
    app_window_limits, shack_end_limits, OperatingSystemOtherShack, OtherShackSeam, ShackLife,
    ShackStartRefusal, ShackThread, UiAct,
};
use wsjt_rust_transmit::SetTune;
use wsjt_rust_ui::{SetLogFields, ShackAct, ShackValue, ShackValueName, StationAct};

use super::tc_005_015_taking_over::{hold, not_ready, TAKING_OVER};
use crate::common::program::{
    first_settings, is_key, is_link_close, is_release, kept_record, kept_settings, log_file, page,
    put_settings, revision_conflict, station_locations, taken, Happened, RadioSetup, Start,
    TestProgram, CALLSIGN, LETTERS, OTHER, PERIOD_MS, STEP_MS,
};
use crate::common::signal::signal;
use crate::common::{wait_until, TestFolder, HANGS};

fn active(folder: &TestFolder, radio: RadioSetup) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, radio))
}

/// The release at the radio comes before the close of the link, both after `from`.
#[track_caller]
pub(super) fn released_before_closed(program: &TestProgram, from: usize) {
    let release = program.record.first_from(from, is_release);
    let close = program.record.first_from(from, is_link_close);
    let all = program.record.all();
    assert!(release.is_some(), "a release at the end: {all:?}");
    assert!(close.is_some(), "the link closed at the end: {all:?}");
    assert!(release < close, "the release before the close: {all:?}");
}

/// A radio that cannot be keyed over its link is sent no release, also at the end
/// ('CL-008-09'); its link is closed all the same.
#[track_caller]
fn closed_without_a_release(program: &TestProgram, from: usize) {
    let all = program.record.all();
    assert_eq!(
        program.record.first_from(from, is_release),
        None,
        "no release to a radio that cannot be keyed: {all:?}"
    );
    assert!(
        program.record.first_from(from, is_link_close).is_some(),
        "the link closed at the end: {all:?}"
    );
}

#[track_caller]
fn stations_are(program: &TestProgram, letters: &[StationLetter]) {
    program.run_until("the stations", |p| p.stations() == letters);
}

// --- The start, by the slices the radio offers.

fn starts_with_slices(radio: RadioSetup, letters: &[StationLetter]) {
    let folder = TestFolder::new();
    let mut program = active(&folder, radio);
    stations_are(&program, letters);
    program.run(PERIOD_MS);
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
    let from = program.record.len();
    program.close();
    match radio {
        // The FlexRadio stand-in reports no keyOverLink (CL-013-09 is NotStated).
        RadioSetup::Flex(_) => closed_without_a_release(&program, from),
        RadioSetup::Cat => released_before_closed(&program, from),
    }
}

// Proves: TC-005-004-P
// Factor: slicesOffered=2
#[test]
fn two_slices_give_two_stations_and_the_end_closes_the_link() {
    starts_with_slices(RadioSetup::Flex(2), &[A, B]);
}

// Proves: TC-005-004-P
// Factor: slicesOffered=1
#[test]
fn one_slice_gives_one_station() {
    starts_with_slices(RadioSetup::Cat, &[A]);
}

// Proves: TC-005-004-P
// Factor: slicesOffered=4
#[test]
fn four_slices_give_four_stations() {
    starts_with_slices(RadioSetup::Flex(4), &[A, B, C, D]);
}

// Proves: TC-005-004-P
// Factor: slicesOffered=6
#[test]
fn six_slices_give_six_stations_at_most() {
    starts_with_slices(RadioSetup::Flex(6), &LETTERS);
}

// --- A start that is refused.

/// The name of the test that stands in for another shack's process.
const OTHER_PROCESS: &str = "tc_005_004_start_end::another_process_holds_the_claim";
const CLAIM_FILE: &str = "WSJT_RUST_TEST_CLAIM_FILE";
/// The origin the other process gives. Nothing listens there: no page is opened by a test.
pub(super) const OTHER_ORIGIN: &str = "http://127.0.0.1:1";

/// Not a test of its own: the process of `OtherProcess`. It claims the PC by the file the variable
/// names, gives OTHER_ORIGIN, says so, and holds both until told.
#[test]
fn another_process_holds_the_claim() {
    let Some(file) = std::env::var_os(CLAIM_FILE).map(PathBuf::from) else {
        return;
    };
    let mut claim = OperatingSystemOtherShack::at(file.clone());
    assert!(claim.claim(), "the other process claims the PC first");
    claim.give_origin(Some(OTHER_ORIGIN));
    fs::write(file.with_extension("claimed"), b"").expect("the sign of the claim");
    let done = file.with_extension("done");
    let start = Instant::now();
    while !done.exists() && start.elapsed() < HANGS {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Another process that holds the PC as a shack in service does, ended by force when dropped, also
/// where the test fails: it holds the claim file in the test's folder, which goes only after it.
pub(super) struct OtherProcess(std::process::Child);

impl OtherProcess {
    /// Returns once the process holds the PC of this start and gives its origin.
    #[track_caller]
    pub(super) fn holds_the_pc_of(start: &Start) -> Self {
        let me = std::env::current_exe().expect("this test program");
        let other = OtherProcess(
            Command::new(me)
                .args(["--exact", OTHER_PROCESS, "--test-threads=1"])
                .env(CLAIM_FILE, &start.lock_file)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("the other process"),
        );
        let claimed = start.lock_file.with_extension("claimed");
        wait_until("the other process's claim", || claimed.exists());
        other
    }
}

impl Drop for OtherProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// Proves: TC-005-004-N
// Factor: shackStart=otherShack
#[test]
fn another_shack_on_the_pc_ends_the_start_at_once() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    // The read of the shack log never comes: the refusal must not wait for it.
    start.hold_at_start = vec![ShackThread::Log];
    another_shack_ends(&start);
    assert!(
        !start.data_directory.exists(),
        "the dataDirectory is another shack's"
    );
}

/// The dataDirectory comes after another shack: that one decides, and the operator is told nothing
/// of the folder.
// Proves: TC-005-004-N
// Factor: shackStart=otherShack
#[test]
fn another_shack_decides_before_a_data_directory_that_is_not_ready() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    fs::write(&start.data_directory, "a file, no folder").expect("a file in its place");
    another_shack_ends(&start);
}

/// A dataDirectory that cannot be created: a file stands in its place. The text names the folder.
// Proves: TC-005-004-N
// Factor: shackStart=dataDirectoryNotReady
#[test]
fn a_data_directory_that_cannot_be_created_ends_the_start_and_names_its_path() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    fs::write(&start.data_directory, "a file, no folder").expect("a file in its place");
    assert_eq!(not_ready(&start), start.data_directory);
}

/// The listener's port is taken and the log file cannot be read too: the dataDirectory decides. Its
/// cause is a file, which the text names.
// Proves: TC-005-004-N
// Factor: shackStart=dataDirectoryNotReady
#[test]
fn a_data_directory_that_is_not_ready_decides_before_the_listener_and_the_log() {
    let folder = TestFolder::new();
    let taken_port = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.web_bind = Some(taken_port.local_addr().expect("its address").to_string());
    fs::create_dir_all(log_file(&start.data_directory)).expect("the unreadable log file");
    let unfinished = start.data_directory.join(TAKING_OVER);
    fs::create_dir(&unfinished).expect("a taking over");
    let files = unfinished.join("files.txt");
    fs::write(&files, "").expect("its record");
    let held = hold(&files);
    assert_eq!(not_ready(&start), files);
    // Without that cause the next one decides, so that both were there.
    drop(held);
    let program = TestProgram::start(&start);
    program.run_until("the start ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(
        program.start_refusal(),
        Some(ShackStartRefusal::ListenerRefused)
    );
}

/// A start while another process runs a shack, which holds the PC until the start has ended: it ends
/// at once as otherShack, the clock standing still. No main window of that shack stands: it opens
/// one, without a station, a key or a text.
#[track_caller]
fn another_shack_ends(start: &Start) {
    let mut other = OtherProcess::holds_the_pc_of(start);
    let program = TestProgram::start(start);
    wait_until("the start ended", || program.life() == ShackLife::Ended);
    assert_eq!(program.start_refusal(), Some(ShackStartRefusal::OtherShack));
    assert!(program.stations().is_empty(), "no station started");
    let holds_on = other.0.try_wait().expect("the other process").is_none();
    assert!(holds_on, "the other shack still holds the PC");
    fs::write(start.lock_file.with_extension("done"), b"").expect("the end of the other");
    let _ = other.0.wait();
    let mut happened = program.record.all();
    happened.retain(|h| *h != Happened::PcReleased);
    assert_eq!(happened, [Happened::AppWindow(OTHER_ORIGIN.into())]);
}

/// A start with a log file that cannot be read, `held` held from its first moment. `before_the_end`
/// brings the order of the log's read and the station, and releases the thread. Whether a station
/// stands at the end is not promised: the stations start while the shack waits for the read, and
/// only a start ended at once, without that wait, starts none ('CL-005-09').
#[track_caller]
fn unreadable_log_ends_the_start(held: ShackThread, before_the_end: impl FnOnce(&TestProgram)) {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.hold_at_start = vec![held];
    let log = log_file(&start.data_directory);
    // A directory where the file should stand: it is there and cannot be read.
    fs::create_dir_all(&log).expect("the unreadable log file");
    let mut program = TestProgram::start(&start);
    before_the_end(&program);
    program.run_until("the start ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(
        program.start_refusal(),
        Some(ShackStartRefusal::ShackLogUnusable)
    );
    // Every thread has ended: nothing is keyed after what is read here.
    let ended = program.run_to_end();
    assert_eq!(ended, ExitCode::FAILURE, "it ends with an error");
    let all = program.record.all();
    let text = format!("Log file read error \u{b7} {}", log.display());
    assert_eq!(program.texts(), [text.as_str()], "told once");
    let told = program.record.first(|h| *h == Happened::Told(text.clone()));
    let ended = program.record.first(|h| *h == Happened::PcReleased);
    assert!(
        told.is_some(),
        "the operator is told the path {}: {all:?}",
        log.display()
    );
    assert!(ended.is_some(), "the shack ended: {all:?}");
    assert!(told < ended, "told before the end: {all:?}");
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
}

// Proves: TC-005-004-N
// Factor: shackStart=shackLogUnusable
#[test]
fn a_log_file_that_cannot_be_read_ends_the_start_and_names_its_path() {
    unreadable_log_ends_the_start(ShackThread::Shack, |program| {
        // The log thread's second round begins once its read has ended: the shack finds the
        // readError in its first round.
        wait_until("the read ended", || {
            program.pace.rounds(ShackThread::Log) >= 2
        });
        program.pace.release(ShackThread::Shack);
    });
}

// Proves: TC-005-004-N
// Factor: shackStart=shackLogUnusable
#[test]
fn a_log_read_that_fails_after_a_station_started_ends_the_start_and_names_its_path() {
    unreadable_log_ends_the_start(ShackThread::Log, |program| {
        program.run_until("A there", |p| p.stations().contains(&A));
        assert_eq!(program.life(), ShackLife::Startup, "the read is waited for");
        program.pace.release(ShackThread::Log);
    });
}

// Proves: TC-005-004-N
// Factor: shackStart=listenerRefused
#[test]
fn a_listener_that_cannot_listen_ends_the_start_at_once() {
    let folder = TestFolder::new();
    let taken_port = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.web_bind = Some(taken_port.local_addr().expect("its address").to_string());
    start.hold_at_start = vec![ShackThread::Log];
    let mut program = TestProgram::start(&start);
    program.run_until("the start ended", |p| p.life() == ShackLife::Ended);
    assert_eq!(
        program.start_refusal(),
        Some(ShackStartRefusal::ListenerRefused)
    );
    assert!(program.stations().is_empty());
    let ended = program.run_to_end();
    assert_eq!(ended, ExitCode::FAILURE, "it ends with an error");
    assert_eq!(program.record.first(is_key), None);
}

// Proves: TC-005-004-P
// Factor: shackStart=alone
#[test]
fn a_start_without_a_log_file_is_in_service() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    assert!(!log_file(&start.data_directory).exists());
    let program = TestProgram::start(&start);
    program.wait_in_service();
    assert_eq!(program.start_refusal(), None);
}

// --- The radio.

// Proves: TC-005-004-P
// Factor: radioAt=noRadio
#[test]
fn without_a_radio_the_stations_stay_in_startup() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let program = TestProgram::start(&start);
    program.wait_in_service();
    // The IC-7300 stand-in is not named, and nothing answers a search for a FlexRadio.
    program.cat.set(|c| c.silent = true);
    program.run_until("noRadio shown", |p| {
        p.shack_value(ShackValueName::NoRadio) == Some(ShackValue::NoRadio(true))
    });
    program.run(PERIOD_MS);
    for letter in program.stations() {
        assert!(!program.slice_live(letter), "{letter:?} in startup");
    }
    assert_eq!(program.record.first(is_key), None);
}

// Proves: TC-005-004-P
// Factor: radioAt=otherAddress
#[test]
fn another_address_of_the_flexradio_takes_every_station_to_startup_and_back() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    assert!(taken(&program.set_mode(B, OperatingMode::Ft4)));
    // The search at the new address takes its time, as on a network, so that the stations are
    // seen in startup before the radio is linked again.
    program.flex.set(|f| f.search_takes_ms = 10 * STEP_MS);
    let answer = program.save(vec![SettingChange::FlexRadioAddress(Some(
        "192.168.1.20".into(),
    ))]);
    assert!(taken(&answer), "{answer:?}");
    program.run_until("every station in startup", |p| {
        !p.slice_live(A) && !p.slice_live(B)
    });
    program.wait_stations_active();
    assert_eq!(program.operating_mode(B), Some(OperatingMode::Ft4), "kept");
    assert_eq!(program.record.first(is_key), None);
}

// Proves: TC-005-004-P
// Factor: radioAt=otherRadio
#[test]
fn another_radio_starts_and_ends_stations_and_their_records_stay() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    program.flex.becomes(4);
    program.name_radio_as(RadioSetup::Flex(4));
    program.wait_stations_active_of(RadioSetup::Flex(4));
    stations_are(&program, &[A, B, C, D]);
    for letter in [B, C, D] {
        assert!(taken(&program.set_mode(letter, OperatingMode::Ft4)));
    }
    let directory = program.data_directory.clone();
    for letter in ["B", "C", "D"] {
        program.run_until("the record kept", |_| {
            kept_record(&directory, letter).is_some_and(|r| r.operating_mode == OperatingMode::Ft4)
        });
    }
    program.name_radio_as(RadioSetup::Cat);
    stations_are(&program, &[A]);
    let kept = program.settings_kept();
    for letter in ["B", "C", "D"] {
        let mut records = kept.station_records.iter();
        let record = records
            .find(|r| r.station_letter == letter)
            .expect("the record stays");
        assert_eq!(record.operating_mode, OperatingMode::Ft4);
    }
    assert_eq!(program.record.first(is_key), None);
}

// --- The slices.

// Proves: TC-005-004-P
// Factor: sliceEvent=sliceGone
#[test]
fn a_slice_gone_takes_its_station_to_startup_with_its_values() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    assert!(taken(&program.set_mode(B, OperatingMode::Ft4)));
    program.flex.slice_goes('B');
    program.run_until("B in startup", |p| !p.slice_live(B));
    assert!(program.stations().contains(&B), "B is not shut down");
    assert_eq!(program.operating_mode(B), Some(OperatingMode::Ft4));
    assert!(program.slice_live(A), "A goes on");
}

// Proves: TC-005-004-P
// Factor: sliceEvent=attachedAgain
#[test]
fn a_slice_attached_again_makes_its_station_active_with_its_values() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    assert!(taken(&program.set_mode(B, OperatingMode::Ft4)));
    program.flex.slice_goes('B');
    program.run_until("B in startup", |p| !p.slice_live(B));
    let answer = program.shack_act(ShackAct::SliceLostAnswer(SliceLostAnswer {
        letter: B,
        open_new: true,
    }));
    assert!(taken(&answer), "{answer:?}");
    program.run_until("B active again", |p| p.slice_live(B));
    assert_eq!(program.operating_mode(B), Some(OperatingMode::Ft4));
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
}

// Proves: TC-005-004-N
// Factor: sliceEvent=sliceGoneAtStart
#[test]
fn a_slice_gone_as_a_qso_starts_halts_it_and_nothing_transmits_later() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    // The radio thread is held, so that the QSO's start cannot reach the transmitter first.
    program.pace.hold(ShackThread::Radio);
    let _cq = program.act_later(wsjt_rust_shack::UiAct::Station(
        B,
        StationAct::StartCq(wsjt_rust_qso::StartCQ),
    ));
    program.flex.slice_goes('B');
    program.pace.release(ShackThread::Radio);
    program.run_until("B in startup without a QSO", |p| {
        !p.slice_live(B) && p.message_to_send(B).is_none()
    });
    let answer = program.shack_act(ShackAct::SliceLostAnswer(SliceLostAnswer {
        letter: B,
        open_new: true,
    }));
    assert!(taken(&answer));
    program.run_until("B active again", |p| p.slice_live(B));
    program.run(2 * PERIOD_MS);
    assert_eq!(program.record.first(is_key), None, "nothing transmits");
    assert!(!program.logged(B), "not logged");
}

// --- The end.

// Proves: TC-005-004-P
// Factor: closeAnswer=pcEnds
#[test]
fn the_pcs_end_closes_without_a_question_and_releases_the_pc() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Cat);
    program.calls_cq_on_air(A);
    let from = program.record.len();
    program.session.ends.store(true, Ordering::SeqCst);
    program.run_to_end();
    released_before_closed(&program, from);
    let released = program.record.first(|h| *h == Happened::PcReleased);
    let closed = program.record.first_from(from, is_link_close);
    assert!(released > closed, "released once the shack has ended");
}

/// The program and the PC's session wait for the window alone: they go on as soon as it is closed.
// Proves: TC-005-004-E
// Factor: closeAnswer=pcEnds; from the requirement: an app window is not closed yet
#[test]
fn the_pcs_session_goes_on_with_its_end_only_once_the_app_windows_are_closed() {
    let folder = TestFolder::new();
    let start = with_session_window(&folder);
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    program.shack_settles();
    let main = start.desktop.ids()[0];
    start.desktop.stays(main);
    let returned = program.session_ends();
    program.life_ends();
    assert!(program.closes_on(app_window_limits::CLOSES_MS / 2));
    assert!(returned.try_recv().is_err(), "the PC's session waits");
    start.desktop.goes(main);
    assert!(!program.closes_on(0), "nothing more is waited for");
    returned.recv_timeout(HANGS).expect("the PC's call returns");
    assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
}

// Proves: TC-005-004-E
// Factor: closeAnswer=confirmed; from the requirement: an app window is not closed yet
#[test]
fn the_program_ends_after_a_confirmed_closing_only_once_the_app_windows_are_closed() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    program.shack_settles();
    let main = start.desktop.ids()[0];
    start.desktop.stays(main);
    program.closes_to_its_windows();
    assert!(program.closes_on(app_window_limits::CLOSES_MS / 2));
    // The program that runs holds the PC until its end.
    let mut looks = OperatingSystemOtherShack::at(start.lock_file.clone());
    assert!(!looks.claim(), "the program has not ended");
    start.desktop.goes(main);
    assert!(!program.closes_on(0), "nothing more is waited for");
    assert_eq!(program.ends_within(HANGS), ExitCode::SUCCESS);
    assert!(looks.claim(), "the PC is free");
}

// Proves: TC-005-004-P
// Factor: closeAnswer=pcEndsInStartup
#[test]
fn the_pcs_end_in_startup_closes_and_releases_the_pc() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    start.hold_at_start = vec![ShackThread::Log];
    let mut program = TestProgram::start(&start);
    program.run(500);
    assert_eq!(program.life(), ShackLife::Startup);
    program.session.ends.store(true, Ordering::SeqCst);
    program.pace.release(ShackThread::Log);
    program.run_to_end();
    assert!(program.record.all().contains(&Happened::PcReleased));
}

/// The clock goes on until the shack has ended, at `latest` on the clock; one that has not is told
/// with what it still waits for.
#[track_caller]
fn ended_by(program: &TestProgram, latest: i64, promise: &str) {
    while program.life() != ShackLife::Ended {
        assert!(
            program.clock.now() + STEP_MS <= latest,
            "{promise}: {}",
            program.waits_for()
        );
        program.run(STEP_MS);
    }
}

// Proves: TC-005-004-P
// Factor: linkAtEnd=notClosed
#[test]
fn a_link_that_does_not_close_is_waited_for_close_wait_ms() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Cat);
    program.cat.set(|c| c.close_hangs = true);
    // The probe of the port at the start has closed the link too.
    let from = program.record.len();
    let ordered = program.clock.now();
    let _closing = program.confirm_closing();
    let just_before = ordered + shack_end_limits::CLOSE_WAIT_MS - STEP_MS;
    let runs = |p: &TestProgram| {
        let is_ended = p.life() == ShackLife::Ended;
        assert!(!is_ended, "still running just before: {}", p.waits_for());
    };
    program.run_until("the close begun", |p| {
        runs(p);
        let is_close = |h: &Happened| *h == Happened::Exchange(HamlibExchange::Close);
        p.record.first_from(from, is_close).is_some()
    });
    assert!(program.clock.now() < just_before);
    program.run(just_before - program.clock.now());
    runs(&program);
    let latest = ordered + shack_end_limits::CLOSE_WAIT_MS + 3 * STEP_MS;
    ended_by(&program, latest, "ended at closeWaitMs");
    // The call of Hamlib that hangs is not waited for.
    program.run_to_end();
}

// Proves: TC-005-004-P
// Factor: linkAtEnd=missing
#[test]
fn a_missing_link_is_not_waited_for() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Cat);
    // The link goes missing and its close ends: linkClosed is true from then until the next
    // attempt, while the radio controller waits for it (retryAfterMs, 'CL-008-04'). A close that
    // has not ended is the case notClosed.
    let from = program.record.len();
    program.cat.set(|c| c.silent = true);
    program.run_until("the missing link closed, the next attempt awaited", |p| {
        let closed = p.record.first_from(from, is_link_close).is_some();
        let waiting = matches!(
            p.shack_value(ShackValueName::RetryAfterMs),
            Some(ShackValue::RetryAfterMs(Some(_)))
        );
        closed && waiting
    });
    let ordered = program.clock.now();
    let _closing = program.confirm_closing();
    let latest = ordered + shack_end_limits::CLOSE_WAIT_MS / 2 - 1;
    ended_by(&program, latest, "no wait for a link that is missing");
    program.run_to_end();
}

// Proves: TC-005-004-P
// Factor: lotwUploading=true
#[test]
fn the_end_waits_for_the_upload_to_lotw() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Cat);
    let answer = program.save(vec![station_locations(&[(CALLSIGN, "Home")])]);
    assert!(taken(&answer), "{answer:?}");
    program.qso_completed(A);
    let _closing = program.confirm_closing();
    program.run_until("the upload begun", |p| {
        p.record.first(|h| *h == Happened::TqslStarted).is_some()
    });
    program.run(3 * shack_end_limits::CLOSE_WAIT_MS);
    assert_ne!(program.life(), ShackLife::Ended, "the upload runs");
    program.tqsl.ends.store(true, Ordering::SeqCst);
    program.run_to_end();
}

// Proves: TC-005-004-P
// Factor: settingsSaving=true
#[test]
fn the_end_waits_until_the_settings_have_kept() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Cat);
    program.storage_hold.store(true, Ordering::SeqCst);
    let held = program.storage_ends_held.load(Ordering::SeqCst);
    let save = || program.save_later(vec![SettingChange::CallFirst(false)]);
    let mut saved = save();
    // The closing is asked once the change is being kept, not at a time on the clock: a save
    // still on its way at the closing is not this run. A save against a revision that is gone is
    // given again, as `TestProgram::save` does; any other refused save fails here with its answer.
    let mut answer = None;
    program.run_until("the change being kept", |p| {
        if let Ok(given) = saved.try_recv() {
            if revision_conflict(&given) {
                saved = save();
                return false;
            }
            assert!(taken(&given), "the save: {given:?}");
            answer = Some(given);
        }
        p.storage_ends_held.load(Ordering::SeqCst) > held
    });
    let _closing = program.confirm_closing();
    program.run(3 * shack_end_limits::CLOSE_WAIT_MS);
    assert_ne!(program.life(), ShackLife::Ended, "the keeping runs");
    program.storage_hold.store(false, Ordering::SeqCst);
    program.run_to_end();
    let answer = answer.or_else(|| saved.recv_timeout(HANGS).ok());
    assert!(answer.as_ref().is_some_and(taken), "the save: {answer:?}");
    let kept = kept_settings(&program.data_directory).expect("the settings kept");
    assert!(!kept.call_first, "the change kept before the end");
}

// Proves: TC-005-004-P
// Factor: handedOverLast=true
#[test]
fn what_a_station_hands_over_last_is_logged_and_kept_before_the_upload() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Cat);
    let answer = program.save(vec![station_locations(&[(CALLSIGN, "Home")])]);
    assert!(taken(&answer));
    program.qso_started(A);
    // OTHER's RR73 comes, our 73 completes the QSO, and the station's last handing over meets the
    // closing: the log thread waits while the closing is given and the record changes.
    // OTHER answers in the period after our report, which is OTHER's.
    let mode = program.operating_mode(A).unwrap_or(OperatingMode::Ft8);
    program.report_on_air(A);
    let report = format!("{CALLSIGN} {OTHER} RR73");
    let report = [signal(&report, 1200.0).snr(-5.0)];
    program.called_until("the QSO at its end", mode, &report, |p, _| {
        p.message_to_send(A).is_some_and(|m| m.ends_with("73"))
    });
    // The QSO completes, and hands its CompletedQSO over, when its Tx5 starts ('CL-010-02'); the
    // log thread is held from before, so that what was handed over waits there for the closing.
    program.pace.hold(ShackThread::Log);
    let sent = program.sent_messages(A);
    program.run_until("the QSO completed", |p| {
        p.message_to_send(A).is_none() && p.sent(A)[sent..].iter().any(|m| m.ends_with(" 73"))
    });
    let fields = SetLogFields {
        tx_power: Some("100".into()),
        propagation_mode: None,
    };
    let _fields = program.act_later(wsjt_rust_shack::UiAct::Station(
        A,
        StationAct::SetLogFields(fields),
    ));
    let _closing = program.confirm_closing();
    program.run(PERIOD_MS);
    program.pace.release(ShackThread::Log);
    program.tqsl.ends.store(true, Ordering::SeqCst);
    program.run_to_end();
    let log = fs::read_to_string(log_file(&program.data_directory)).expect("the log file");
    assert!(
        log.contains(OTHER),
        "the QSO handed over last is logged before the end"
    );
    let record = kept_record(&program.data_directory, "A").expect("A's record");
    assert_eq!(record.tx_power.as_deref(), Some("100"), "the record kept");
}

// Proves: TC-005-004-N
// Factor: closeAnswer=confirmed
#[test]
fn a_second_confirmed_closing_changes_nothing() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Cat);
    let from = program.record.len();
    let _first = program.confirm_closing();
    program.run(STEP_MS);
    let _second = program.confirm_closing();
    program.run_to_end();
    // Counted from the closing on: the radio controller's probe of the port at the start closes
    // the link too.
    let since = program.record.all().split_off(from);
    assert_eq!(
        since.iter().filter(|h| is_link_close(h)).count(),
        1,
        "the link closed once: {since:?}"
    );
    released_before_closed(&program, from);
}

// --- While the settings ask ('CL-005-24').

/// A search for a radio, a link to one or anything sent to it.
fn is_of_the_radio(h: &Happened) -> bool {
    matches!(
        h,
        Happened::PortsRead
            | Happened::Exchange(_)
            | Happened::Flex(_)
            | Happened::FlexSearch
            | Happened::FlexAttempt
            | Happened::FlexClose
    )
}

/// Nothing was asked of a radio: in service the shack searches for one at once.
#[track_caller]
fn nothing_reached_a_radio(program: &TestProgram) {
    let all = program.record.all();
    assert!(!all.iter().any(is_of_the_radio), "{all:?}");
}

/// A start over a directory without settings, which asks.
#[track_caller]
fn asking(folder: &TestFolder) -> TestProgram {
    let start = Start::in_folder(folder, RadioSetup::Cat);
    let program = TestProgram::start(&start);
    let asked = program.wait_asking();
    assert_eq!(Some(asked.as_str()), start.data_directory.to_str());
    program
}

/// The closing of a shack that was never in service: it waits for no link, and the PC is released.
#[track_caller]
fn ends_without_service(program: &mut TestProgram) {
    let ordered = program.clock.now();
    program.run_until("ended", |p| {
        let life = p.life();
        assert_ne!(life, ShackLife::InService, "never in service");
        life == ShackLife::Ended
    });
    assert!(
        program.clock.now() < ordered + shack_end_limits::CLOSE_WAIT_MS / 2,
        "no wait for a link that was never made"
    );
    nothing_reached_a_radio(program);
    program.run_to_end();
    let released = program.record.first(|h| *h == Happened::PcReleased);
    assert!(released.is_some(), "{:?}", program.record.all());
}

// Proves: TC-005-004-P
// Factor: settingsAsked=created
#[test]
fn no_radio_is_searched_before_the_settings_are_created_and_then_the_shack_is_in_service() {
    let folder = TestFolder::new();
    let mut program = asking(&folder);
    drop(page(&program));
    let _tune = program.act_later(UiAct::Station(
        A,
        StationAct::SetTune(SetTune {
            enabled: true,
            tx_offset_hz: None,
        }),
    ));
    program.run(2 * PERIOD_MS);
    assert_eq!(program.life(), ShackLife::AwaitingSettings);
    nothing_reached_a_radio(&program);
    for letter in program.stations() {
        assert!(!program.slice_live(letter), "{letter:?} in startup");
    }

    assert!(taken(&program.create_settings()));
    program.wait_in_service();
    program.run_until("a radio searched", |p| {
        p.record.first(is_of_the_radio).is_some()
    });
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
    program.name_radio();
    program.wait_stations_active_after_asking();
    let from = program.record.len();
    program.close();
    released_before_closed(&program, from);
}

// Proves: TC-005-004-P
// Factor: settingsAsked=closedWhileAsked, linkAtEnd=missing
#[test]
fn a_confirmed_closing_while_the_settings_ask_ends_the_shack_without_service() {
    let folder = TestFolder::new();
    let mut program = asking(&folder);
    let _closing = program.confirm_closing();
    ends_without_service(&mut program);
    assert!(
        kept_settings(&program.data_directory).is_none(),
        "no answer"
    );
}

// Proves: TC-005-004-P
// Factor: settingsAsked=pcEndsWhileAsked, closeAnswer=pcEnds, linkAtEnd=missing
#[test]
fn the_pcs_end_while_the_settings_ask_ends_the_shack_without_service() {
    let folder = TestFolder::new();
    let mut program = asking(&folder);
    program.session.ends.store(true, Ordering::SeqCst);
    ends_without_service(&mut program);
    assert!(
        kept_settings(&program.data_directory).is_none(),
        "no answer"
    );
}

/// The end comes while the shack log still reads its file: it is taken once startup is left, and the
/// question stays without an answer.
// Proves: TC-005-004-E
// Factor: settingsAsked=pcEndsWhileAsked, closeAnswer=pcEndsInStartup, linkAtEnd=missing; from the requirement
#[test]
fn the_pcs_end_in_startup_without_settings_ends_the_shack_without_service() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.hold_at_start = vec![ShackThread::Log];
    let mut program = TestProgram::start(&start);
    program.run_until("the question", |p| {
        p.settings_question() == Some(SettingsQuestion::Open)
    });
    assert_eq!(program.life(), ShackLife::Startup);
    program.session.ends.store(true, Ordering::SeqCst);
    program.run(PERIOD_MS);
    assert_eq!(program.life(), ShackLife::Startup, "taken after startup");
    program.pace.release(ShackThread::Log);
    ends_without_service(&mut program);
    assert!(kept_settings(&start.data_directory).is_none(), "no answer");
}

// Proves: TC-005-004-P
// Factor: settingsAsked=haltWhileAsked
#[test]
fn an_emergency_halt_while_the_settings_ask_reaches_every_station_and_the_question_stays() {
    let folder = TestFolder::new();
    let program = asking(&folder);
    program.run_until("a station there", |p| !p.stations().is_empty());
    assert!(taken(&program.emergency_halt()));
    program.run_until("every station halted", |p| {
        let asked = Some(HaltCause::OperatorAsked);
        p.stations().into_iter().all(|l| p.halt_cause(l) == asked)
    });
    program.run(PERIOD_MS);
    assert_eq!(program.life(), ShackLife::AwaitingSettings);
    assert_eq!(program.settings_question(), Some(SettingsQuestion::Open));
    nothing_reached_a_radio(&program);

    assert!(taken(&program.create_settings()));
    program.wait_in_service();
}

// Proves: TC-005-004-P
// Factor: settingsAsked=otherDirectoryNamed, linkAtEnd=missing
#[test]
fn after_another_directory_is_named_the_shack_waits_until_it_is_closed() {
    let folder = TestFolder::new();
    let other = folder.join("other");
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.callsign = OTHER.into();
    put_settings(&other, settings);
    let mut program = asking(&folder);
    let named = other.to_str().expect("a path in Unicode").to_owned();
    let answer = program.save(vec![SettingChange::SettingsDirectory(Some(named))]);
    assert!(taken(&answer), "{answer:?}");
    program.run(2 * PERIOD_MS);
    assert_eq!(program.life(), ShackLife::AwaitingSettings);
    let asked = program.settings_question();
    assert_eq!(asked, Some(SettingsQuestion::OtherDirectoryNamed));
    nothing_reached_a_radio(&program);
    let _closing = program.confirm_closing();
    ends_without_service(&mut program);

    // The next start takes the settings named.
    let program = TestProgram::start(&Start::in_folder(&folder, RadioSetup::Cat));
    program.wait_in_service();
    assert_eq!(
        program.shack_value(ShackValueName::Callsign),
        Some(ShackValue::Callsign(OTHER.into()))
    );
}

// Proves: TC-005-004-E
// Factor: settingsAsked=created, closedUnconfirmed=everyBrowserPage
#[test]
fn every_page_closed_while_the_settings_ask_ends_nothing() {
    let folder = TestFolder::new();
    let program = asking(&folder);
    drop([page(&program), page(&program)]);
    program.run(2 * PERIOD_MS);
    assert_eq!(program.life(), ShackLife::AwaitingSettings);
    assert_eq!(program.settings_question(), Some(SettingsQuestion::Open));
    // A page opened now is served, and the question can be answered.
    drop(page(&program));
    assert!(taken(&program.create_settings()));
    program.wait_in_service();
}

/// A start whose settings are created while the shack log still reads its file.
#[track_caller]
fn created_while_the_log_is_read(start: &mut Start) -> TestProgram {
    start.hold_at_start = vec![ShackThread::Log];
    let program = TestProgram::start(start);
    program.run_until("the question", |p| {
        p.settings_question() == Some(SettingsQuestion::Open)
    });
    assert!(taken(&program.create_settings()));
    program.run(PERIOD_MS);
    assert_eq!(program.life(), ShackLife::Startup, "the read is waited for");
    nothing_reached_a_radio(&program);
    program
}

// Proves: TC-005-004-E
// Factor: settingsAsked=created, while the shack log reads its file
#[test]
fn settings_created_while_the_log_is_read_bring_the_shack_into_service_after_the_read() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    let program = created_while_the_log_is_read(&mut start);
    program.pace.release(ShackThread::Log);
    program.wait_in_service();
}

// Proves: TC-005-004-E
// Factor: settingsAsked=created, while the shack log reads a file it cannot read
#[test]
fn settings_created_while_the_log_is_read_do_not_save_a_start_whose_log_cannot_be() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    let log = log_file(&start.data_directory);
    // A directory where the file should stand: it is there and cannot be read.
    fs::create_dir_all(&log).expect("the unreadable log file");
    let mut program = created_while_the_log_is_read(&mut start);
    program.pace.release(ShackThread::Log);
    program.run_until("the start ended", |p| p.life() == ShackLife::Ended);
    let refusal = program.start_refusal();
    assert_eq!(refusal, Some(ShackStartRefusal::ShackLogUnusable));
    nothing_reached_a_radio(&program);
    program.run_to_end();
    let text = format!("Log file read error \u{b7} {}", log.display());
    let told = program.record.first(|h| *h == Happened::Told(text.clone()));
    assert!(told.is_some(), "{:?}", program.record.all());
    let kept = kept_settings(&start.data_directory);
    assert!(kept.is_some(), "the settings created stay");
}

// Proves: TC-005-004-E
// Factor: settingsAsked=created, while the shack log reads its file, closeAnswer=pcEndsInStartup
#[test]
fn the_pcs_end_after_settings_created_while_the_log_is_read_closes_the_shack() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut program = created_while_the_log_is_read(&mut start);
    program.session.ends.store(true, Ordering::SeqCst);
    program.run(STEP_MS);
    program.pace.release(ShackThread::Log);
    program.run_to_end();
    assert!(program.record.all().contains(&Happened::PcReleased));
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
    assert!(kept_settings(&start.data_directory).is_some());
}

// Proves: TC-005-004-E
// Factor: settingsAsked=created, closedUnconfirmed=sessionWindow
#[test]
fn a_close_request_to_the_session_window_while_the_settings_ask_changes_nothing() {
    let folder = TestFolder::new();
    let start = Start {
        product_session: true,
        ..Start::in_folder(&folder, RadioSetup::Cat)
    };
    let mut program = TestProgram::start(&start);
    program.wait_asking();
    program.session_window().close_request();
    program.run(PERIOD_MS);
    assert_eq!(program.life(), ShackLife::AwaitingSettings);
    assert_eq!(program.settings_question(), Some(SettingsQuestion::Open));
    assert!(taken(&program.create_settings()));
    program.wait_in_service();
    program.name_radio();
    program.wait_stations_active_after_asking();
    closes_at_the_pcs_end(&mut program);
}

// --- What is closed without a confirmed closing.

/// The shack is in service and shows no closing.
#[track_caller]
pub(super) fn in_service(program: &TestProgram) {
    assert_eq!(program.life(), ShackLife::InService);
    assert_eq!(
        program.shack_value(ShackValueName::ShackClosing),
        Some(ShackValue::ShackClosing(false))
    );
}

// Proves: TC-005-004-P
// Factor: closedUnconfirmed=everyBrowserPage
#[test]
fn every_page_closed_leaves_the_shack_in_service_until_the_confirmed_closing() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Flex(2));
    let pages = [page(&program), page(&program)];
    drop(pages);
    program.run(2 * PERIOD_MS);
    in_service(&program);
    assert_eq!(program.stations(), [A, B]);
    assert!(
        program.slice_live(A) && program.slice_live(B),
        "both active"
    );
    // A page opened now is served as ever, and it closes too.
    drop(page(&program));
    program.run(PERIOD_MS);
    in_service(&program);
    let from = program.record.len();
    program.close();
    closed_without_a_release(&program, from);
}

/// How long after the start of its period the transmission on the air ends, on the clock.
#[track_caller]
fn transmission_ends_after(program: &TestProgram) -> i64 {
    let start = program.period_start();
    program.run_until("the transmission ended", |p| !p.on_air(A) && !p.keyed());
    program.clock.now() - start
}

// Proves: TC-005-004-P
// Factor: closedUnconfirmed=everyBrowserPage
#[test]
fn a_transmission_goes_on_to_its_end_when_the_last_page_closes() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let last = page(&program);
    program.calls_cq_on_air(A);
    let undisturbed = transmission_ends_after(&program);
    program.run_until("the next CQ on the air", |p| p.on_air(A) && p.keyed());
    drop(last);
    let ended = transmission_ends_after(&program);
    // The clock is read in steps: the same length may read a few steps apart.
    assert!(
        (ended - undisturbed).abs() <= 3 * STEP_MS,
        "the transmission ends after {ended} ms, that with the page open after {undisturbed} ms"
    );
    in_service(&program);
}

// Proves: TC-005-004-P
// Factor: closedUnconfirmed=everyBrowserPage
#[test]
fn a_qso_goes_on_to_its_end_and_is_logged_when_the_last_page_closes() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let last = page(&program);
    program.qso_started(A);
    drop(last);
    program.qso_goes_to_its_end(A);
    program.run_until("the QSO logged", |p| p.logged(A));
    in_service(&program);
}

// Proves: TC-005-004-P
// Factor: closedUnconfirmed=everyBrowserPage
#[test]
fn auto_stays_on_and_answers_a_cq_after_the_last_page_closes() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let last = page(&program);
    assert!(taken(&program.set_auto(A, true)));
    program.run_until("Auto on", |p| p.auto_on(A));
    drop(last);
    program.hears_cq(A);
    let answer = format!("{OTHER} {CALLSIGN}");
    program.run_until("Auto's answer sent", |p| {
        p.sent(A).iter().any(|m| m.starts_with(&answer))
    });
    assert!(program.auto_on(A), "Auto stays on");
    in_service(&program);
}

/// A start with the product's own session window.
pub(super) fn with_session_window(folder: &TestFolder) -> Start {
    Start {
        product_session: true,
        ..Start::in_folder(folder, RadioSetup::Cat).with_settings()
    }
}

/// The PC's session ends by the window: the shack closes in order, and the PC's call returns once
/// it has ended.
#[track_caller]
fn closes_at_the_pcs_end(program: &mut TestProgram) {
    let from = program.record.len();
    let returned = program.session_ends();
    program.run_to_end();
    returned.recv_timeout(HANGS).expect("the PC's call returns");
    released_before_closed(program, from);
    let released = program.record.first(|h| *h == Happened::PcReleased);
    let closed = program.record.first_from(from, is_link_close);
    assert!(
        released > closed,
        "the PC released once the shack has ended"
    );
}

// Proves: TC-005-004-P
// Factor: closedUnconfirmed=sessionWindow, closeAnswer=pcEnds
#[test]
fn a_close_request_to_the_session_window_changes_nothing_and_the_pcs_end_still_closes() {
    let folder = TestFolder::new();
    let mut program = TestProgram::start_active(&with_session_window(&folder));
    program.calls_cq_on_air(A);
    program.session_window().close_request();
    program.run(STEP_MS);
    assert!(program.on_air(A) && program.keyed(), "the CQ goes on");
    let sent = program.sent_messages(A);
    program.run_until("the next CQ", |p| p.sent_messages(A) > sent);
    in_service(&program);
    closes_at_the_pcs_end(&mut program);
}

// Proves: TC-005-004-E
// Factor: closedUnconfirmed=sessionWindow, closeAnswer=pcEnds
#[test]
fn several_close_requests_in_a_row_change_nothing_and_the_pcs_end_still_closes() {
    let folder = TestFolder::new();
    let mut program = TestProgram::start_active(&with_session_window(&folder));
    for _ in 0..3 {
        program.session_window().close_request();
    }
    program.run(PERIOD_MS);
    in_service(&program);
    assert!(program.slice_live(A), "the station goes on");
    closes_at_the_pcs_end(&mut program);
}

// Proves: TC-005-004-E
// Factor: closedUnconfirmed=sessionWindow, closeAnswer=pcEnds
#[test]
fn a_close_request_in_startup_leaves_the_start_and_the_pcs_end_as_they_are() {
    let folder = TestFolder::new();
    let mut start = with_session_window(&folder);
    start.hold_at_start = vec![ShackThread::Log];
    let mut program = TestProgram::start(&start);
    program.session_window().close_request();
    program.run(PERIOD_MS);
    assert_eq!(program.life(), ShackLife::Startup, "the start goes on");
    program.pace.release(ShackThread::Log);
    program.wait_in_service();
    program.name_radio();
    program.wait_stations_active();
    in_service(&program);
    closes_at_the_pcs_end(&mut program);
}

// Proves: TC-005-004-E
// Factor: closedUnconfirmed=sessionWindow
#[test]
fn a_close_request_while_the_shack_ends_leaves_its_end_as_it_is() {
    let folder = TestFolder::new();
    let mut program = TestProgram::start_active(&with_session_window(&folder));
    // The radio thread is held, so that the link cannot close: the shack waits for it.
    program.pace.hold(ShackThread::Radio);
    program.pace.wait_held(ShackThread::Radio);
    let from = program.record.len();
    let _closing = program.confirm_closing();
    program.run_until("the wait for the link", |p| {
        p.life() == ShackLife::Finishing
    });
    program.session_window().close_request();
    program.run(STEP_MS);
    assert_eq!(program.life(), ShackLife::Finishing, "it still waits");
    assert_eq!(
        program.shack_value(ShackValueName::ShackClosing),
        Some(ShackValue::ShackClosing(true))
    );
    // The PC's session ends too: its call waits for the same end.
    let returned = program.session_ends();
    program.pace.release(ShackThread::Radio);
    program.run_to_end();
    returned.recv_timeout(HANGS).expect("the PC's call returns");
    released_before_closed(&program, from);
    let since = program.record.all().split_off(from);
    let closes = since.iter().filter(|h| is_link_close(h)).count();
    assert_eq!(closes, 1, "the link closed once: {since:?}");
}
