//! TC-005-017 'No console window' ('CL-005-23').
//!
//! The built program is read and never started: it would open the real serial ports, the claim file
//! and the data folder. What it starts and what it writes is tested in the host of `stand_in`, a
//! Windows program without a console as the product is, by the product's own fillers and by the
//! assembled program. There a console program started without care gets a console window of its own,
//! and the stand-in for it says so.
//!
//! The PowerShell that shows a text on the PC is tested in src/operating_system/tests.rs, as its
//! filler is not exported.

use std::fs;
use std::net::TcpListener;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use wsjt_rust_radiocontroller::{SerialPortsSeam, WindowsSerialPorts};
use wsjt_rust_settings::{
    CountryFileQuery, CountryFileQueryId, CountryFileSeam, HttpCountryFile, HttpMostWantedList,
    MostWantedListSeam, MostWantedQuery, MostWantedQueryId, OperatingSystemPcAudio, PcAudioSeam,
    ReadAudioEndpoints, ReadId,
};
use wsjt_rust_shack::{OperatingSystemStartProgram, StartProgramSeam};
use wsjt_rust_shacklog::{OperatingSystemTqsl, TqslCommand, TqslProgram, TqslSeam};

use crate::common::program::{Happened, RadioSetup, Start, TestProgram};
use crate::common::{wait_for, wait_until, TestFolder, HANGS};
use crate::stand_in::{self, Host};

/// What the host of this test program can do.
pub(super) const HOST_ROLES: &[stand_in::Role] = &[
    ("starts every program", starts_every_program),
    ("starts with a console", starts_with_a_console),
    ("listens", listens),
    ("is refused", is_refused),
    ("without handles", without_handles),
    ("starts a program", starts_a_program),
    ("hands its output on", hands_its_output_on),
];

// Proves: TC-005-017-P
#[test]
fn the_built_program_is_a_windows_program_without_a_console() {
    let built = Path::new(env!("CARGO_BIN_EXE_wsjt-rust"));
    assert_eq!(stand_in::subsystem(built), stand_in::WINDOWS_PROGRAM);
    // The reading tells the two apart: this test program is a console program.
    let me = std::env::current_exe().expect("this test program");
    assert_eq!(stand_in::subsystem(&me), stand_in::CONSOLE_PROGRAM);
}

// --- The programs it starts.

/// Runs the reading, which starts one PowerShell, until a further PowerShell has reported. The
/// product ends a PowerShell by force at the limit of its reading, on a busy PC also before the
/// stand-in reports; such a reading is run again. The reports are counted only after the reading's
/// end, when its PowerShell has ended, so none comes later. Every report stays and is judged.
fn read_until_reported(folder: &Path, mut read: impl FnMut()) {
    let reported = || {
        let reports = stand_in::reports(folder);
        reports.iter().filter(|r| r.program == "powershell").count()
    };
    let before = reported();
    wait_until("the report of the reading's PowerShell", || {
        read();
        reported() > before
    });
}

/// The download of both lists, the reads of the AudioEndpoints and of the serial ports, TQSL by its
/// path and by its name, a program as Edge is started, and the look for one that is not found.
fn starts_every_program(folder: &Path) {
    // Nothing listens there, should curl itself be started.
    let source_url = String::from("http://127.0.0.1:1/");
    let (given, download) = channel();
    HttpMostWantedList::new(given).most_wanted_query(MostWantedQuery {
        query: MostWantedQueryId(1),
        source_url: source_url.clone(),
        answer_max_seconds: 5,
    });
    download.recv_timeout(HANGS).expect("the download's end");
    let (given, download) = channel();
    HttpCountryFile::new(given).country_file_query(CountryFileQuery {
        query: CountryFileQueryId(1),
        source_url,
        answer_max_seconds: 5,
    });
    download.recv_timeout(HANGS).expect("the download's end");
    let (given, reading) = channel();
    let mut audio = OperatingSystemPcAudio::new(given);
    read_until_reported(folder, || {
        audio.read_audio_endpoints(ReadAudioEndpoints { read: ReadId(1) });
        reading.recv_timeout(HANGS).expect("the reading's end");
    });
    let mut ports = WindowsSerialPorts::new();
    read_until_reported(folder, || {
        ports.begin_reading();
        let _ = wait_for("the ports' reading", || ports.reading());
    });
    for program in [
        TqslProgram::SearchPath,
        TqslProgram::Path(folder.join("tqsl.exe")),
    ] {
        let arguments = vec!["file.adi".into()];
        let command = TqslCommand { program, arguments };
        let mut tqsl = OperatingSystemTqsl::new().start(&command).expect("TQSL");
        // Dropped, it would end the stand-in.
        wait_until("TQSL's end", || tqsl.exit_code().is_some());
    }
    let mut programs = OperatingSystemStartProgram;
    programs.start("program", &[]).expect("the program started");
    let missing = programs.start("wsjt-rust-no-such-program", &[]);
    assert!(missing.is_err());
}

// Proves: TC-005-017-E
#[test]
fn no_program_the_shack_starts_has_a_console_window() {
    let folder = TestFolder::new();
    let stand_ins = ["curl", "powershell", "tqsl", "program", "reg"];
    let mut host = Host::start(folder.path(), "starts every program", &stand_ins, "");
    host.end();
    let reports = stand_in::wait_reports(folder.path(), 9);
    let started: Vec<&str> = reports.iter().map(|r| r.program.as_str()).collect();
    assert_eq!(
        started,
        [
            "curl",
            "curl",
            "powershell",
            "powershell",
            "program",
            "reg",
            "reg",
            "tqsl",
            "tqsl"
        ]
    );
    let with_window: Vec<_> = reports.iter().filter(|r| r.console_window).collect();
    assert!(with_window.is_empty(), "{with_window:?}");
}

/// Starts the stand-in as a console program gets a window of its own, here a hidden one, so that
/// nothing shows on the desktop.
#[allow(
    unsafe_code,
    reason = "std starts no program with a hidden console window of its own"
)]
fn starts_with_a_console(folder: &Path) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, CREATE_NEW_CONSOLE, PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW,
    };
    let program = folder.join("program.exe");
    let mut command: Vec<u16> = format!("\"{}\"", program.display())
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: both structures are plain data, for which zero is a value (SW_HIDE is 0), and live
    // through the call as the command does; the two handles it gives are closed once.
    unsafe {
        let mut startup: STARTUPINFOW = std::mem::zeroed();
        startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        startup.dwFlags = STARTF_USESHOWWINDOW;
        let mut process: PROCESS_INFORMATION = std::mem::zeroed();
        let started = CreateProcessW(
            std::ptr::null(),
            command.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_NEW_CONSOLE,
            std::ptr::null(),
            std::ptr::null(),
            &startup,
            &mut process,
        );
        assert_ne!(started, 0, "the program started");
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
}

/// The self-test of the stand-in: it sees a console window where there is one.
#[test]
fn a_stand_in_reports_its_console_window() {
    let folder = TestFolder::new();
    let mut host = Host::start(folder.path(), "starts with a console", &["program"], "");
    host.end();
    let reports = stand_in::wait_reports(folder.path(), 1);
    assert!(reports[0].console_window, "{reports:?}");
    stand_in::wait("the stand-in's end", || stand_in::ended(folder.path()) == 1);
}

// --- The standard output and the standard error.

/// The host waits for this file before its program starts.
const GO: &str = "go";

/// The program on the host's own standard output and error, in service and closed.
fn listens(folder: &Path) {
    wait_until("the go", || folder.join(GO).exists());
    let mut start = Start::in_folder_at(&folder.join("listens"), RadioSetup::Cat).with_settings();
    start.process_output = true;
    let mut program = TestProgram::start(&start);
    program.wait_in_service();
    let origin = program.program().origin().expect("the origin");
    fs::write(folder.join("origin"), &origin).expect("a file of the test");
    assert!(program.texts().is_empty());
    let opened = Happened::AppWindow(origin);
    assert!(program.record.first(|h| *h == opened).is_some());
    assert_eq!(program.close(), ExitCode::SUCCESS);
}

/// The same with a port that is taken.
fn is_refused(folder: &Path) {
    wait_until("the go", || folder.join(GO).exists());
    let taken_port = TcpListener::bind("127.0.0.1:0").expect("a port");
    let mut start = Start::in_folder_at(&folder.join("refused"), RadioSetup::Cat);
    start.process_output = true;
    start.web_bind = Some(taken_port.local_addr().expect("its address").to_string());
    let mut program = TestProgram::start(&start);
    assert_eq!(program.run_to_end(), ExitCode::FAILURE);
    assert_eq!(program.texts().len(), 1, "told on the PC all the same");
}

fn without_handles(folder: &Path) {
    stand_in::without_standard_handles();
    listens(folder);
    is_refused(folder);
}

fn go(folder: &TestFolder) {
    fs::write(folder.join(GO), "").expect("a file of the test");
}

// Proves: TC-005-017-E
#[test]
fn the_redirected_standard_output_and_error_of_a_program_without_a_console_arrive() {
    let folder = TestFolder::new();
    go(&folder);
    let end = Host::start(folder.path(), "listens", &[], "").written();
    let origin = fs::read_to_string(folder.join("origin")).expect("the origin");
    let lines: Vec<&str> = end.standard_output.lines().collect();
    // Without a webOrigin the origin is the scheme, the address and the port.
    assert_eq!(
        lines,
        [
            format!("wsjt-rust address {origin}"),
            format!("wsjt-rust listening {origin}")
        ]
    );
    assert_eq!(end.standard_error, "");

    let end = Host::start(folder.path(), "is refused", &[], "").written();
    assert_eq!(end.standard_error.trim_end(), "endpointInUse");
    assert_eq!(end.standard_output, "");
}

/// A program started as Edge is, between two lines on each output.
fn starts_a_program(_: &Path) {
    println!("before");
    eprintln!("error before");
    let mut programs = OperatingSystemStartProgram;
    programs.start("program", &[]).expect("the program started");
    println!("after");
    eprintln!("error after");
}

/// Edge runs on when the shack has ended: whoever reads the redirected output to its end has it all
/// the same. A stand-in that held the output would have ended before the reading does.
// Proves: TC-005-017-E
#[test]
fn the_redirected_output_ends_with_the_program_while_one_it_started_still_runs() {
    let folder = TestFolder::new();
    stand_in::hold_stand_ins(folder.path());
    let mut host = Host::start(folder.path(), "starts a program", &["program"], "");
    host.end();
    stand_in::wait_reports(folder.path(), 1);
    let written = host.written();
    assert_eq!(stand_in::ended(folder.path()), 0, "it still runs");
    let output: Vec<&str> = written.standard_output.lines().collect();
    assert_eq!(output, ["before", "after"]);
    let error: Vec<&str> = written.standard_error.lines().collect();
    assert_eq!(error, ["error before", "error after"]);
    stand_in::release_stand_ins(folder.path());
    stand_in::wait("its end", || stand_in::ended(folder.path()) == 1);
}

/// Starts a program without care: Windows hands it the host's output, though none is named for it.
fn hands_its_output_on(folder: &Path) {
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
    Command::new(folder.join("program.exe"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
        .expect("the program started");
}

/// The self-test of the reading to the end: a stand-in that holds the output keeps it from its end.
#[test]
fn an_output_handed_on_to_a_stand_in_ends_only_with_the_stand_in() {
    let folder = TestFolder::new();
    stand_in::hold_stand_ins(folder.path());
    let role = "hands its output on";
    let mut host = Host::start(folder.path(), role, &["program"], "");
    host.end();
    stand_in::wait_reports(folder.path(), 1);
    thread::scope(|scope| {
        scope.spawn(|| {
            // Time for a reading that nothing holds to end first, which would fail below.
            thread::sleep(Duration::from_millis(500));
            stand_in::release_stand_ins(folder.path());
        });
        host.written();
        assert_eq!(stand_in::ended(folder.path()), 1);
    });
}

/// The readers are gone before the first line: the program is in service and ends as ever, and a
/// start that is refused still ends with its error and its text.
// Proves: TC-005-017-E
#[test]
fn without_a_reader_the_lines_are_lost_and_nothing_else_changes() {
    for role in ["listens", "is refused"] {
        println!("{role}");
        let folder = TestFolder::new();
        let mut host = Host::start(folder.path(), role, &[], "");
        host.without_reader();
        go(&folder);
        host.end();
    }
}

/// As from the desktop, where a Windows program has neither of them.
// Proves: TC-005-017-E
#[test]
fn without_a_standard_output_and_error_nothing_else_changes() {
    let folder = TestFolder::new();
    go(&folder);
    let end = Host::start(folder.path(), "without handles", &[], "").written();
    assert_eq!(
        (end.standard_output, end.standard_error),
        Default::default()
    );
}
