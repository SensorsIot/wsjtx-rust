//! Tests of the fillers the PC stands behind. Nothing here ends a session, shows a window or starts
//! a browser.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, SendMessageW};

use super::*;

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
    log.write("abc".to_owned());
    log.write("def".to_owned());
    log.write("ghi".to_owned());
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
    log.write("abc".to_owned());
    drop(log);
    assert!(!folder.0.join("missing").exists());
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

#[test]
fn the_read_error_names_the_file() {
    assert_eq!(
        read_error_text(Path::new(r"C:\log\wsjt-rust_log.adi")),
        r"Log file read error · C:\log\wsjt-rust_log.adi"
    );
}

#[test]
fn a_data_folder_not_ready_is_told_with_its_path() {
    assert_eq!(
        not_ready_text(Path::new(r"C:\data\wanted_list.json")),
        r"Data folder not ready · C:\data\wanted_list.json"
    );
}
