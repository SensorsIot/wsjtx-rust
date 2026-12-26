//! TC-005-004 'The start and the end of the shack' ('CL-005-09'), its runs of callsignKept, on the
//! assembled program: another callsign kept ends the shack as at a confirmed closing and starts it
//! again.
//!
//! The new start is seen at the UIs of the new run ('TestProgram::runs_again'). What happened at the
//! OutsideThings is one record over all runs of the program, so that the order at the radio and at
//! the PC is read across the restart.

use std::fs;
use std::process::ExitCode;
use std::sync::atomic::Ordering;

use wsjt_rust_radiocontroller::HamlibExchange;
use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_settings::{OperatingMode, SettingChange, SettingsQuestion};
use wsjt_rust_shack::{ShackLife, ShackStartRefusal, ShackThread, UiChange};
use wsjt_rust_ui::{ShackValue, ShackValueName};

use super::tc_005_004_start_end::{in_service, released_before_closed, with_session_window};
use super::tc_005_015_taking_over::{calls, callsign_log, hold, CALLSIGN_LOG, TAKING_OVER};
use crate::common::program::{
    first_settings, is_key, is_link_close, kept_settings, log_file, log_file_of, page,
    put_settings, taken, Happened, RadioSetup, Start, TestProgram, CALLSIGN, NEW_CALLSIGN,
    PERIOD_MS, STEP_MS,
};
use crate::common::{TestFolder, HANGS};

fn active(folder: &TestFolder) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat))
}

/// How often the PC was released.
fn released(program: &TestProgram) -> usize {
    program.record.count(|h| *h == Happened::PcReleased)
}

/// The starts of the shack in this program that came as far as the listener, by the origins it
/// announced ('CL-003-07').
fn announced(program: &TestProgram) -> Vec<String> {
    let output = program.standard_output.text();
    let origins = output.lines();
    origins
        .filter_map(|line| line.strip_prefix("wsjt-rust listening "))
        .map(str::to_owned)
        .collect()
}

/// The shack has started again as at any start: in service with this callsign, its station active
/// with Auto off, and nothing keyed from `from` on, also in the periods after it.
#[track_caller]
fn started_again_as(program: &TestProgram, callsign: &str, from: usize) {
    program.wait_in_service();
    program.wait_stations_active();
    assert_eq!(program.start_refusal(), None);
    assert_eq!(program.callsign().as_deref(), Some(callsign));
    program.run(2 * PERIOD_MS);
    in_service(program);
    for letter in program.stations() {
        assert!(!program.auto_on(letter), "Auto off at {letter:?}");
        assert!(!program.on_air(letter) && !program.tune_on(letter));
    }
    assert!(!program.keyed());
    let all = program.record.all();
    assert_eq!(
        program.record.first_from(from, is_key),
        None,
        "nothing keyed: {all:?}"
    );
}

/// The callsign is changed while a Tune runs, so that the end has a transmission to end.
// Proves: TC-005-004-P
// Factor: callsignKept=changed
#[test]
fn a_changed_callsign_ends_the_shack_as_a_confirmed_closing_does_and_starts_it_again() {
    let folder = TestFolder::new();
    let mut program = active(&folder);
    let origin = program.program().origin();
    assert!(taken(&program.tune(A, true)));
    program.run_until("the Tune on the air", |p| p.on_air(A) && p.keyed());
    let from = program.record.len();
    let answer = program.save(vec![SettingChange::Callsign(NEW_CALLSIGN.into())]);
    assert!(taken(&answer), "{answer:?}");
    program.run_until("the end of the run before", |p| p.run_ended());
    let closing = program.shack_value(ShackValueName::ShackClosing);
    assert_eq!(closing, Some(ShackValue::ShackClosing(true)), "shown");
    // Judged at the radio: what the pages of an ended run showed last is not said.
    assert!(!program.keyed(), "the Tune ended");

    program.runs_again();
    released_before_closed(&program, from);
    started_again_as(&program, NEW_CALLSIGN, from);
    // The run before it is neither another shack nor another program on webBind.
    let origin = origin.expect("the origin");
    assert_eq!(program.program().origin().as_deref(), Some(origin.as_str()));
    assert_eq!(announced(&program), [origin.clone(), origin]);
    assert_eq!(released(&program), 0, "the PC is the program's still");

    let from = program.record.len();
    assert_eq!(program.close(), ExitCode::SUCCESS);
    released_before_closed(&program, from);
    assert_eq!(released(&program), 1);
}

/// Every station is shut down and started again, with what its StationRecord keeps.
// Proves: TC-005-004-P
// Factor: callsignKept=changed
#[test]
fn every_station_starts_again_with_its_record() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Flex(2));
    let mut program = TestProgram::start_active(&start);
    assert!(taken(&program.set_mode(B, OperatingMode::Ft4)));
    program.run_until("FT4 at B", |p| {
        p.operating_mode(B) == Some(OperatingMode::Ft4)
    });
    let from = program.record.len();
    program.callsign_changed(NEW_CALLSIGN);
    let closed = program.record.first_from(from, is_link_close);
    assert!(closed.is_some(), "the link closed at the end");
    started_again_as(&program, NEW_CALLSIGN, from);
    assert_eq!(program.stations(), [A, B]);
    assert_eq!(program.operating_mode(A), Some(OperatingMode::Ft8));
    assert_eq!(program.operating_mode(B), Some(OperatingMode::Ft4));
}

/// The callsign has changed only once the settings have kept it, and Auto is switched on before.
// Proves: TC-005-004-E
// Factor: callsignKept=changed, settingsSaving=true
#[test]
fn auto_switched_on_while_the_callsign_is_being_kept_is_off_after_the_new_start() {
    let folder = TestFolder::new();
    let mut program = active(&folder);
    // The shack's own saves are over: the keeping held is the callsign's, which the settings take
    // with Auto still off.
    program.run(2 * PERIOD_MS);
    program.wait_audio_drives_kept();
    let _ = program.record_kept("A");
    program.storage_hold.store(true, Ordering::SeqCst);
    let held = program.storage_ends_held.load(Ordering::SeqCst);
    let saved = program.save_later(vec![SettingChange::Callsign(NEW_CALLSIGN.into())]);
    program.run_until("the callsign being kept", |p| {
        if let Ok(answer) = saved.try_recv() {
            panic!("answered before it is kept: {answer:?}");
        }
        let written = kept_settings(&p.data_directory);
        p.storage_ends_held.load(Ordering::SeqCst) > held
            && written.is_some_and(|kept| kept.callsign == NEW_CALLSIGN)
    });
    assert!(taken(&program.set_auto(A, true)));
    program.run_until("Auto on", |p| p.auto_on(A));
    in_service(&program);
    let from = program.record.len();
    program.storage_hold.store(false, Ordering::SeqCst);
    program.runs_again();
    // A CQ that Auto would answer.
    program.wait_in_service();
    program.wait_stations_active();
    program.hears_cq(A);
    started_again_as(&program, NEW_CALLSIGN, from);
}

// Proves: TC-005-004-P
// Factor: callsignKept=changed
#[test]
fn a_callsign_entered_for_the_first_time_starts_the_shack_again() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.callsign = String::new();
    put_settings(&start.data_directory, settings);
    let mut program = TestProgram::start_active(&start);
    assert_eq!(program.callsign().as_deref(), Some(""));
    assert!(!log_file(&start.data_directory).exists());
    let from = program.record.len();
    program.callsign_changed(CALLSIGN);
    released_before_closed(&program, from);
    started_again_as(&program, CALLSIGN, from);
    assert!(log_file(&start.data_directory).is_file(), "its log file");
}

/// The operator's first start of all: no settings and no callsign.
// Proves: TC-005-004-P
// Factor: callsignKept=enteredAfterCreated, settingsAsked=created
#[test]
fn a_callsign_entered_after_new_settings_starts_the_shack_again_and_nothing_is_asked() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.first_callsign = String::new();
    let mut program = TestProgram::start_new(&start);
    assert_eq!(program.callsign().as_deref(), Some(""));
    program.run(2 * PERIOD_MS);
    assert!(!program.run_ended(), "the new settings alone start nothing");
    in_service(&program);
    assert_eq!(announced(&program).len(), 1);

    program.callsign_changed(NEW_CALLSIGN);
    program.wait_in_service();
    program.run(2 * PERIOD_MS);
    assert!(!program.run_ended(), "it starts again once");
    in_service(&program);
    assert_eq!(program.callsign().as_deref(), Some(NEW_CALLSIGN));
    let shown = program.shown();
    let asked = shown.iter().find(|change| match &***change {
        UiChange::ShackValue(ShackValue::SettingsQuestion(question)) => {
            *question != SettingsQuestion::None
        }
        _ => false,
    });
    assert!(asked.is_none(), "the new run asks: {asked:?}");
    assert_eq!(program.settings_question(), Some(SettingsQuestion::None));
    assert_eq!(announced(&program).len(), 2);
    let kept = kept_settings(&program.data_directory);
    assert_eq!(kept.expect("the settings").callsign, NEW_CALLSIGN);
}

/// The new start takes the settings of the directory named in the run before, their callsign and its
/// log; that this callsign is not the one just entered starts nothing again.
// Proves: TC-005-004-E
// Factor: callsignKept=changed; another settings directory named in the same run, from the requirement
#[test]
fn a_callsign_changed_after_another_directory_is_named_starts_once_with_that_directory() {
    const THERE: &str = "Q0SHK";
    let folder = TestFolder::new();
    let other = folder.join("other");
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.callsign = THERE.into();
    put_settings(&other, settings);
    let log = other.join(CALLSIGN_LOG);
    assert_eq!(log, log_file_of(&other, THERE));
    fs::write(&log, callsign_log()).expect("the log of the directory");
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    let named = other.to_str().expect("a path in Unicode").to_owned();
    let answer = program.save(vec![SettingChange::SettingsDirectory(Some(named))]);
    assert!(taken(&answer), "{answer:?}");
    program.run(PERIOD_MS);
    assert!(!program.run_ended(), "the directory alone starts nothing");
    assert_eq!(program.callsign().as_deref(), Some(CALLSIGN));

    program.callsign_changed(NEW_CALLSIGN);
    program.wait_in_service();
    program.run(2 * PERIOD_MS);
    assert!(!program.run_ended(), "it starts again once");
    in_service(&program);
    assert_eq!(announced(&program).len(), 2);
    assert_eq!(program.callsign().as_deref(), Some(THERE));
    assert_eq!(calls(&program), ["Q7ABC"], "the log of that directory");
    assert!(!log_file_of(&start.data_directory, THERE).exists());
    let kept = |directory| kept_settings(directory).expect("the settings").callsign;
    assert_eq!(kept(&start.data_directory), NEW_CALLSIGN);
    assert_eq!(kept(&other), THERE);
}

// Proves: TC-005-004-P
// Factor: callsignKept=changed
#[test]
fn an_emptied_callsign_starts_the_shack_again_without_one() {
    let folder = TestFolder::new();
    let mut program = active(&folder);
    let log = log_file(&program.data_directory);
    let before = fs::read(&log).expect("the log of the callsign");
    let from = program.record.len();
    program.callsign_changed("");
    released_before_closed(&program, from);
    started_again_as(&program, "", from);
    assert_eq!(fs::read(&log).expect("the log stays"), before);
}

// Proves: TC-005-004-N
// Factor: callsignKept=unchanged
#[test]
fn a_callsign_kept_with_the_value_it_has_changes_nothing() {
    let folder = TestFolder::new();
    let mut program = active(&folder);
    let answer = program.save(vec![
        SettingChange::Callsign(CALLSIGN.into()),
        SettingChange::CallFirst(false),
    ]);
    assert!(taken(&answer), "{answer:?}");
    program.run_until("the change kept", |p| !p.settings_kept().call_first);
    program.run(2 * PERIOD_MS);
    assert!(!program.run_ended(), "the same run goes on");
    in_service(&program);
    assert!(program.slice_live(A));
    assert_eq!(announced(&program).len(), 1);
    assert_eq!(program.close(), ExitCode::SUCCESS);
}

// Proves: TC-005-004-E
// Factor: callsignKept=changed
#[test]
fn a_callsign_changed_before_the_shack_is_in_service_starts_it_again_as_soon_as_it_is() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    start.hold_at_start = vec![ShackThread::Log];
    let mut program = TestProgram::start(&start);
    program.run_until("the revision shown", |p| p.revision().is_some());
    let answer = program.save(vec![SettingChange::Callsign(NEW_CALLSIGN.into())]);
    assert!(taken(&answer), "{answer:?}");
    program.run_until("the callsign kept", |p| {
        p.settings_kept().callsign == NEW_CALLSIGN
    });
    program.run(PERIOD_MS);
    assert_eq!(program.life(), ShackLife::Startup, "the start goes on");
    assert!(!program.run_ended());
    program.pace.release(ShackThread::Log);
    program.runs_again();
    program.wait_in_service();
    assert_eq!(program.callsign().as_deref(), Some(NEW_CALLSIGN));
    in_service(&program);
    assert_eq!(announced(&program).len(), 2);
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
}

/// The callsign is changed and the shack closes for it: the radio thread is held, so that the link
/// cannot close and the shack waits.
#[track_caller]
fn closing_for_a_changed_callsign(program: &TestProgram) {
    program.pace.hold(ShackThread::Radio);
    program.pace.wait_held(ShackThread::Radio);
    let answer = program.save(vec![SettingChange::Callsign(NEW_CALLSIGN.into())]);
    assert!(taken(&answer), "{answer:?}");
    program.run_until("the wait for the link", |p| {
        p.life() == ShackLife::Finishing
    });
}

/// The program ended without a new start of the shack, and the PC is released once.
#[track_caller]
fn ended_for_good(program: &TestProgram, from: usize) {
    released_before_closed(program, from);
    assert_eq!(announced(program).len(), 1, "no new start");
    let since = program.record.all().split_off(from);
    let opens = |h: &Happened| matches!(h, Happened::Exchange(HamlibExchange::Open { .. }));
    assert!(!since.iter().any(opens), "the radio not taken up again");
    assert_eq!(released(program), 1);
    let released = program.record.first(|h| *h == Happened::PcReleased);
    assert!(released > program.record.first_from(from, is_link_close));
}

// Proves: TC-005-004-P
// Factor: callsignKept=changedThenClosed
#[test]
fn a_closing_confirmed_while_the_shack_closes_for_its_callsign_takes_the_new_start_away() {
    let folder = TestFolder::new();
    let mut program = active(&folder);
    let from = program.record.len();
    closing_for_a_changed_callsign(&program);
    let _closing = program.confirm_closing();
    program.run(STEP_MS);
    program.pace.release(ShackThread::Radio);
    assert_eq!(program.run_to_end(), ExitCode::SUCCESS);
    ended_for_good(&program, from);
    // The change is kept for the next start of the program.
    let kept = kept_settings(&program.data_directory);
    assert_eq!(kept.expect("the settings").callsign, NEW_CALLSIGN);
}

/// By the product's own session window: the PC's call returns once the program has ended.
// Proves: TC-005-004-P
// Factor: callsignKept=changedThenClosed, closeAnswer=pcEnds
#[test]
fn the_pcs_end_while_the_shack_closes_for_its_callsign_takes_the_new_start_away() {
    let folder = TestFolder::new();
    let mut program = TestProgram::start_active(&with_session_window(&folder));
    let from = program.record.len();
    closing_for_a_changed_callsign(&program);
    let returned = program.session_ends();
    // Known to the shack before its link can close: the round begun after the first step is over at
    // the second.
    program.run(2 * STEP_MS);
    program.pace.release(ShackThread::Radio);
    assert_eq!(program.run_to_end(), ExitCode::SUCCESS);
    returned.recv_timeout(HANGS).expect("the PC's call returns");
    ended_for_good(&program, from);
}

/// The PC's session follows the shack over its restart: its end meets the new run before that run's
/// first round, by the window the first start made.
// Proves: TC-005-004-E
// Factor: callsignKept=changed, closeAnswer=pcEndsInStartup
#[test]
fn the_pcs_end_as_the_shack_starts_again_closes_the_new_run() {
    let folder = TestFolder::new();
    let mut program = TestProgram::start_active(&with_session_window(&folder));
    let window = program.session_window();
    // The shack's thread is the same in both runs: led round by round, it waits before the first
    // round of the new run, whose life is startup.
    program.pace.hold(ShackThread::Shack);
    program.pace.wait_held(ShackThread::Shack);
    let saved = program.save_later(vec![SettingChange::Callsign(NEW_CALLSIGN.into())]);
    program.run_until("the new run", |p| {
        p.pace.let_one_round(ShackThread::Shack);
        p.life() == ShackLife::Startup
    });
    let answer = saved.recv_timeout(HANGS).expect("the answer");
    assert!(taken(&answer), "{answer:?}");
    program.runs_again();
    assert_eq!(program.life(), ShackLife::Startup);
    assert_eq!(released(&program), 0, "not released between the runs");
    assert_eq!(program.session_window(), window, "the same window");
    let returned = program.session_ends();
    assert_eq!(program.life(), ShackLife::Startup);
    program.pace.release(ShackThread::Shack);
    assert_eq!(program.run_to_end(), ExitCode::SUCCESS);
    returned.recv_timeout(HANGS).expect("the PC's call returns");
    assert_eq!(released(&program), 1);
    assert_eq!(program.record.first(is_key), None, "nothing keyed");
}

/// The run before leaves a connection of its own on webBind.
// Proves: TC-005-004-E
// Factor: callsignKept=changed
#[test]
fn a_page_open_at_the_restart_keeps_the_new_start_from_nothing() {
    let folder = TestFolder::new();
    let mut program = active(&folder);
    let origin = program.program().origin();
    let open = page(&program);
    program.callsign_changed(NEW_CALLSIGN);
    program.wait_in_service();
    assert_eq!(program.start_refusal(), None);
    assert_eq!(program.program().origin(), origin);
    // A page opened anew is served by the new run.
    drop(page(&program));
    drop(open);
    in_service(&program);
}

/// The new start is refused like any other: here for the log file of the new callsign, whose path
/// is told.
// Proves: TC-005-004-N
// Factor: callsignKept=changed, shackStart=shackLogUnusable
#[test]
fn a_new_start_that_cannot_read_the_log_of_the_new_callsign_ends_and_names_its_path() {
    let folder = TestFolder::new();
    let mut program = active(&folder);
    let log = log_file_of(&program.data_directory, NEW_CALLSIGN);
    // A directory where the file should stand: it is there and cannot be read.
    fs::create_dir(&log).expect("the unreadable log file");
    let from = program.record.len();
    program.callsign_changed(NEW_CALLSIGN);
    program.run_until("the new start ended", |p| p.start_refusal().is_some());
    assert_eq!(
        program.start_refusal(),
        Some(ShackStartRefusal::ShackLogUnusable)
    );
    assert_eq!(program.run_to_end(), ExitCode::FAILURE);
    let text = format!("Log file read error \u{b7} {}", log.display());
    assert_eq!(program.texts(), [text.as_str()], "told once");
    let told = program.record.first(|h| *h == Happened::Told(text.clone()));
    let ended = program.record.first(|h| *h == Happened::PcReleased);
    let all = program.record.all();
    assert!(
        told.is_some() && told < ended,
        "told before the end: {all:?}"
    );
    assert_eq!(program.record.first_from(from, is_key), None);
}

/// The new start makes the dataDirectory ready again: it meets a record of a taking over that it
/// cannot read.
// Proves: TC-005-004-N
// Factor: callsignKept=changed, shackStart=dataDirectoryNotReady
#[test]
fn a_new_start_whose_data_directory_is_not_ready_ends_and_names_its_path() {
    let folder = TestFolder::new();
    let mut program = active(&folder);
    let unfinished = program.data_directory.join(TAKING_OVER);
    fs::create_dir(&unfinished).expect("a taking over");
    let files = unfinished.join("files.txt");
    fs::write(&files, "").expect("its record");
    let held = hold(&files);
    program.callsign_changed(NEW_CALLSIGN);
    program.run_until("the new start ended", |p| p.start_refusal().is_some());
    assert_eq!(
        program.start_refusal(),
        Some(ShackStartRefusal::DataDirectoryNotReady)
    );
    assert_eq!(program.run_to_end(), ExitCode::FAILURE);
    drop(held);
    let text = format!("Data folder not ready \u{b7} {}", files.display());
    assert_eq!(program.texts(), [text], "told once");
    assert_eq!(announced(&program).len(), 1, "it did not listen again");
}

/// Only the log file of the shack's callsign ends a start.
// Proves: TC-005-004-P
// Factor: shackStart=alone
#[test]
fn an_unreadable_log_of_another_callsign_ends_no_start_and_is_shown() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let log = log_file_of(&start.data_directory, NEW_CALLSIGN);
    fs::create_dir_all(&log).expect("the unreadable log file");
    let program = TestProgram::start(&start);
    program.wait_in_service();
    program.run_until("its path shown", |p| {
        let shown = p.shack_value(ShackValueName::UnreadableCallsignLogs);
        let path = log.to_string_lossy().into_owned();
        shown == Some(ShackValue::UnreadableCallsignLogs(vec![path]))
    });
    assert!(program.texts().is_empty(), "nothing told on the PC");
}
