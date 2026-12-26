//! Tests of the fillers the PC stands behind. Nothing here ends a session, shows a window or starts
//! a browser.
//!
//! The tests of VerificationCases stand here where the filler is not exported or the PC's own place
//! is asked.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, SendMessageW};

use super::*;

/// This test program as another one, for the text on the PC: a stand-in takes PowerShell's place, so
/// that no message box shows.
#[path = "../../tests/program/stand_in.rs"]
mod stand_in;

/// What the host of this test program can do.
const HOST_ROLES: &[stand_in::Role] = &[("tells", tells), ("tells nobody", tells_nobody)];

/// A text with what a command line or a script would take for its own.
const TEXT: &str = "Data folder not ready \u{b7} C:\\a b\\$(x)'\"; `& %PATH%";

fn tells(folder: &Path) {
    OperatingSystemStartError.tell(TEXT);
    fs::write(folder.join("told"), "").unwrap();
}

fn tells_nobody(folder: &Path) {
    stand_in::without_standard_handles();
    tells(folder);
}

/// The host has told the text in this role and has ended, while the stand-in is held.
fn told_by(folder: &Folder, role: &str) -> stand_in::Host {
    stand_in::hold_stand_ins(&folder.0);
    let mut host = stand_in::Host::start(&folder.0, role, &["powershell"], TEXT);
    host.end();
    assert!(folder.0.join("told").exists());
    host
}

/// Lets the stand-in end, which holds its file in the folder.
fn let_it_end(folder: &Folder) {
    stand_in::release_stand_ins(&folder.0);
    stand_in::wait("its end", || stand_in::ended(&folder.0) == 1);
}

// Proves: TC-005-017-E
#[test]
fn the_powershell_that_shows_a_text_has_no_console_window_and_is_given_the_text() {
    let folder = Folder::new();
    let _host = told_by(&folder, "tells");
    let reports = stand_in::wait_reports(&folder.0, 1);
    let shown = stand_in::Report {
        program: "powershell".into(),
        console_window: false,
        given_text: true,
    };
    assert_eq!(reports, [shown]);
    let_it_end(&folder);
}

/// Whoever reads the redirected output to its end has it while the text still stands on the PC. A
/// stand-in that held the output would have ended before the reading does.
// Proves: TC-005-017-E
#[test]
fn the_redirected_output_of_a_program_that_told_a_text_ends_while_the_text_still_stands() {
    let folder = Folder::new();
    let mut host = told_by(&folder, "tells");
    stand_in::wait_reports(&folder.0, 1);
    let written = host.written();
    assert_eq!(stand_in::ended(&folder.0), 0, "the text still stands");
    assert_eq!(written.standard_error.trim_end(), TEXT);
    assert_eq!(written.standard_output, "");
    let_it_end(&folder);
}

/// The text still stands on the PC when the program has ended.
// Proves: TC-005-004-E
// Factor: shackStart=dataDirectoryNotReady
#[test]
fn a_program_that_tells_a_text_ends_without_waiting_for_the_operator() {
    let folder = Folder::new();
    // The host has ended when this returns; dropped, it would let the stand-in go.
    let _host = told_by(&folder, "tells");
    stand_in::wait_reports(&folder.0, 1);
    assert_eq!(stand_in::ended(&folder.0), 0, "the text still stands");
    let_it_end(&folder);
}

// Proves: TC-005-017-E
#[test]
fn a_text_is_shown_on_the_pc_also_without_a_standard_error() {
    let folder = Folder::new();
    let _host = told_by(&folder, "tells nobody");
    assert!(stand_in::wait_reports(&folder.0, 1)[0].given_text);
    let_it_end(&folder);
}

/// Every user's folder of Windows, as the environment names it.
fn every_users() -> PathBuf {
    std::env::var_os("ProgramData").expect("ProgramData").into()
}

/// The group Users (S-1-5-32-545) may read the file of the origin, beside a claim file in the same
/// place of Windows as the product's, which is not touched.
// Proves: TC-005-016-E
#[test]
fn every_user_of_windows_can_read_the_address_of_the_shack_that_runs() {
    let product = OperatingSystemOtherShack::new().file;
    assert!(product.starts_with(every_users()), "{}", product.display());

    let name = format!("wsjt-rust-shack-test-{}", std::process::id());
    let folder = Folder(every_users().join(name));
    let mut shack = OperatingSystemOtherShack::at(folder.0.join("shack.lock"));
    assert!(shack.claim());
    shack.give_origin(Some("http://127.0.0.1:1"));
    let files = shack.origin_files();
    assert_eq!(files.len(), 1);
    // FILE_READ_DATA is 1.
    let script = "$sid = [Security.Principal.SecurityIdentifier]; \
         (Get-Acl -LiteralPath $env:WSJT_RUST_TEST_FILE).GetAccessRules($true, $true, $sid) | \
         Where-Object { $_.IdentityReference.Value -eq 'S-1-5-32-545' -and \
         ([int]$_.FileSystemRights -band 1) } | ForEach-Object { [string]$_.AccessControlType }";
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("WSJT_RUST_TEST_FILE", &files[0])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap();
    let rules = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    let rules: Vec<&str> = rules.lines().collect();
    assert!(!rules.is_empty(), "{errors}");
    assert!(rules.iter().all(|rule| *rule == "Allow"), "{rules:?}");
    drop(shack);
}

/// A folder of the test alone, removed at its end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "wsjt-rust-shack-{}-{}",
            std::process::id(),
            NUMBER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_claim_holds_until_it_is_dropped_and_makes_its_folder() {
    let folder = Folder::new();
    let file = folder.0.join("made").join("shack.lock");
    let mut first = OperatingSystemOtherShack::at(file.clone());
    let mut second = OperatingSystemOtherShack::at(file);
    assert!(first.claim());
    assert!(first.claim());
    assert!(!second.claim());
    drop(first);
    assert!(second.claim());
}

/// A shack that has the PC by the claim file of the folder, and a second start beside it.
fn two_starts(folder: &Folder) -> (OperatingSystemOtherShack, OperatingSystemOtherShack) {
    let at = || OperatingSystemOtherShack::at(folder.0.join("shack.lock"));
    let (mut first, mut second) = (at(), at());
    assert!(first.claim());
    assert!(!second.claim());
    (first, second)
}

#[test]
fn an_origin_counts_from_its_giving_to_its_end_and_leaves_no_file() {
    let folder = Folder::new();
    let (mut first, second) = two_starts(&folder);
    assert_eq!(second.origin(), None);
    first.give_origin(Some("http://127.0.0.1:1"));
    assert_eq!(second.origin().as_deref(), Some("http://127.0.0.1:1"));
    first.give_origin(Some("https://shack.example:8443"));
    assert_eq!(
        second.origin().as_deref(),
        Some("https://shack.example:8443")
    );
    first.give_origin(None);
    assert_eq!(second.origin(), None);
    first.give_origin(Some("http://[::1]:1"));
    assert_eq!(second.origin().as_deref(), Some("http://[::1]:1"));
    drop(first);
    assert_eq!(second.origin(), None);
    assert!(second.origin_files().is_empty());
}

#[test]
fn an_origin_left_by_an_earlier_run_does_not_count_and_keeps_none_from_giving_its_own() {
    let folder = Folder::new();
    let (mut first, second) = two_starts(&folder);
    let left = folder.0.join("shack-1-1.origin");
    let kept = folder.0.join("shack-2-2.origin");
    fs::write(&left, "http://127.0.0.1:1\n").unwrap();
    fs::write(&kept, "http://127.0.0.1:2\n").unwrap();
    // Held against its removal, as one of another user is.
    let holds = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&kept)
        .unwrap();
    assert_eq!(second.origin(), None);
    first.give_origin(Some("http://127.0.0.1:3"));
    assert_eq!(second.origin().as_deref(), Some("http://127.0.0.1:3"));
    assert!(!left.exists());
    drop(holds);
}

#[test]
fn only_a_whole_http_origin_is_taken_from_a_file() {
    let folder = Folder::new();
    let file = folder.0.join("shack-1-1.origin");
    for (text, origin) in [
        ("http://a:1\n", Some("http://a:1")),
        ("http://a:1", None),
        ("", None),
        ("http://\n", None),
        ("file:///C:/a.exe\n", None),
        ("C:\\a.exe\n", None),
        ("http://a/b\n", None),
        ("http://a b\n", None),
        ("http://a\" --b\n", None),
        ("http://a\nhttp://b\n", None),
    ] {
        fs::write(&file, text).unwrap();
        assert_eq!(read_origin(&file).as_deref(), origin, "{text:?}");
    }
    fs::write(&file, [0xff, b'\n']).unwrap();
    assert_eq!(read_origin(&file), None);
}

/// A file that is not there: Windows opens nothing and shows nothing.
#[test]
fn what_windows_cannot_open_is_an_error() {
    let folder = Folder::new();
    let missing = folder.0.join("missing.txt");
    let opened = open_by_windows(missing.to_str().unwrap());
    assert_eq!(
        opened.map_err(|error| error.kind()),
        Err(io::ErrorKind::NotFound)
    );
}

#[test]
fn the_end_of_the_session_waits_for_the_shack() {
    let mut pc_session = OperatingSystemPcSession::new();
    let window = pc_session.window.expect("the PC gives a window");
    // SAFETY: the window lives until `pc_session` is dropped, and neither message carries a pointer.
    let query = unsafe { SendMessageW(window as HWND, WM_QUERYENDSESSION, 0, 0) };
    assert_eq!(query, 1);
    // A session that goes on after all.
    // SAFETY: as above.
    unsafe { SendMessageW(window as HWND, WM_ENDSESSION, 0, 0) };
    assert!(!pc_session.ends());

    let (returned, returns) = channel();
    let sender = std::thread::spawn(move || {
        // SAFETY: as above; the test joins this thread before it drops `pc_session`.
        unsafe { SendMessageW(window as HWND, WM_ENDSESSION, 1, 0) };
        returned.send(()).unwrap();
    });
    while !pc_session.ends() {
        std::thread::yield_now();
    }
    assert!(returns.recv_timeout(Duration::from_millis(50)).is_err());
    pc_session.released();
    returns.recv().unwrap();
    sender.join().unwrap();
}

#[test]
fn a_close_request_leaves_the_window_which_goes_only_with_its_session() {
    let pc_session = OperatingSystemPcSession::new();
    let window = pc_session.window.expect("the PC gives a window");
    // SAFETY: IsWindow takes any handle.
    let is_there = || unsafe { IsWindow(window as HWND) } != 0;
    // SAFETY: the window lives until `pc_session` is dropped, and the message carries no pointer.
    unsafe { SendMessageW(window as HWND, WM_CLOSE, 0, 0) };
    assert!(is_there());
    assert!(!pc_session.ends());
    drop(pc_session);
    assert!(!is_there());
}

#[test]
fn a_session_dropped_ends_its_thread_also_twice_in_one_process() {
    drop(OperatingSystemPcSession::new());
    let again = OperatingSystemPcSession::new();
    assert!(again.window.is_some());
}

#[test]
fn the_traffic_log_counts_the_bytes_that_are_there_and_moves_at_its_size() {
    let folder = Folder::new();
    let file = folder.0.join(link_traffic_log::FILE_NAME);
    let older = folder.0.join(OLDER_FILE_NAME);
    fs::write(&older, "older").unwrap();
    let there = usize::try_from(link_traffic_log::ROTATE_BYTES).unwrap() - 8;
    fs::write(&file, vec![b'x'; there]).unwrap();

    let log = TrafficLogFolder::new(folder.0.clone());
    log.0.write("abc".to_owned());
    log.0.write("def".to_owned());
    log.0.write("ghi".to_owned());
    drop(log);

    let moved = fs::read(&older).unwrap();
    assert_eq!(moved.len() as u64, link_traffic_log::ROTATE_BYTES);
    assert!(moved.ends_with(b"xabc\ndef\n"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "ghi\n");
}

#[test]
fn a_traffic_log_without_its_folder_loses_its_lines_only() {
    let folder = Folder::new();
    let log = TrafficLogFolder::new(folder.0.join("missing"));
    log.0.write("abc".to_owned());
    drop(log);
    assert!(!folder.0.join("missing").exists());
}

#[test]
fn the_radio_link_log_stands_in_files_of_its_own() {
    let folder = Folder::new();
    let there = usize::try_from(radio_link_log::ROTATE_BYTES).unwrap() - 4;
    let file = folder.0.join(radio_link_log::FILE_NAME);
    fs::write(&file, vec![b'x'; there]).unwrap();
    let log = RadioLinkLogFolder::new(folder.0.clone());
    log.0.write("abc".to_owned());
    log.0.write("def".to_owned());
    drop(log);
    assert_eq!(fs::read_to_string(&file).unwrap(), "def\n");
    let moved = fs::read(folder.0.join("radio-link.1.log")).unwrap();
    assert_eq!(moved.len() as u64, radio_link_log::ROTATE_BYTES);
}

#[test]
fn a_registered_path_is_read_in_any_language() {
    let german = "\r\nHKEY_LOCAL_MACHINE\\Software\\App Paths\\msedge.exe\r\n    (Standard)    \
                  REG_SZ    C:\\Program Files (x86)\\Edge\\msedge.exe\r\n\r\n";
    assert_eq!(
        registered_path(german),
        Some(PathBuf::from("C:\\Program Files (x86)\\Edge\\msedge.exe"))
    );
    assert_eq!(registered_path("ERROR: not found"), None);
}

#[test]
fn a_program_the_pc_has_not_is_an_error() {
    let started = OperatingSystemStartProgram.start("wsjt-rust-no-such-program", &[]);
    assert_eq!(
        started.map_err(|error| error.kind()),
        Err(io::ErrorKind::NotFound)
    );
}
