//! Tests of the fillers the PC stands behind. Nothing here ends a session, shows a window or starts
//! a browser.
//!
//! The tests of VerificationCases stand here where the filler is not exported or the PC's own place
//! is asked.

use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

/// This test program as another one, for the text on the PC: a stand-in takes PowerShell's place, so
/// that no message box shows.
mod stand_in;

/// What the host of this test program can do.
const HOST_ROLES: &[stand_in::Role] = &[("tells", tells)];

/// A text with what a command line or a script would take for its own.
const TEXT: &str = "Data folder not ready \u{b7} C:\\a b\\$(x)'\"; `& %PATH%";

fn tells(folder: &Path) {
    OperatingSystemStartError.tell(TEXT);
    fs::write(folder.join("told"), "").unwrap();
}

/// The host has told the text in this role and has ended, while the stand-in is held.
fn told_by(folder: &Folder, role: &str) -> stand_in::Host {
    stand_in::hold_stand_ins(&folder.0);
    let mut host = stand_in::Host::start(&folder.0, role, &["powershell"]);
    host.end();
    assert!(folder.0.join("told").exists());
    host
}

/// Lets the stand-in end, which holds its file in the folder.
fn let_it_end(folder: &Folder) {
    stand_in::release_stand_ins(&folder.0);
    stand_in::wait("its end", || stand_in::ended(&folder.0) == 1);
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
