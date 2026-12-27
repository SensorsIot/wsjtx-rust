//! This test program as another one, by a copy of its file under another name:
//!
//! - `host.exe`, a Windows program without a console, as the product is one: it runs one of the
//!   HOST_ROLES of the module above, so that the code of the product meets there what it meets in
//!   the product.
//! - any other name, a stand-in for a program of the PC, found before that one since it stands in the
//!   host's own folder, where Command looks first. It is a console program, as PowerShell is to the
//!   host: it reports that it has started, and does nothing.
//!
//! Both begin before the `main` of the test program, whose arguments are those of the program it
//! stands for, and only where the variable REPORTS names the folder of a test.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::HOST_ROLES;

/// What a host does, by the name of its role; it is given the folder of the test.
pub type Role = (&'static str, fn(&Path));

const REPORTS: &str = "WSJT_RUST_TEST_REPORTS";
const ROLE: &str = "WSJT_RUST_TEST_HOST_ROLE";
/// While this file is in the folder, no stand-in ends.
const HOLD: &str = "hold";
const HANGS: Duration = Duration::from_secs(60);

/// IMAGE_SUBSYSTEM_WINDOWS_GUI of a program's file.
const WINDOWS_PROGRAM: u16 = 2;

/// Windows calls it before `main`, as the initialiser of a static of C.
#[allow(
    unsafe_code,
    reason = "only the start of the C runtime calls a function before main"
)]
#[used]
#[link_section = ".CRT$XCU"]
static BEFORE_MAIN: extern "C" fn() = before_main;

extern "C" fn before_main() {
    let Some(folder) = std::env::var_os(REPORTS).map(PathBuf::from) else {
        return;
    };
    // No panic may leave this function.
    let ran = std::panic::catch_unwind(|| {
        let me = std::env::current_exe().expect("this program");
        let name = me.file_stem().expect("a name").to_string_lossy();
        match &*name {
            "host" => play_host(&folder),
            name => stand_in(name, &folder),
        }
    });
    if let Err(panic) = &ran {
        let text = panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()));
        let text = text.unwrap_or_else(|| "a panic without a text".into());
        let _ = fs::write(folder.join("failed"), text);
    }
    std::process::exit(if ran.is_ok() { 0 } else { 101 });
}

fn play_host(folder: &Path) {
    let role = std::env::var(ROLE).expect("a role");
    let found = HOST_ROLES.iter().find(|(name, _)| *name == role);
    (found.expect("a role of this program").1)(folder);
}

fn stand_in(name: &str, folder: &Path) {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    let report = format!(
        "{name}-{}-{}",
        std::process::id(),
        time.expect("the time").as_nanos()
    );
    fs::write(folder.join(format!("{report}.report")), "").expect("the report");
    let begun = Instant::now();
    while folder.join(HOLD).exists() && begun.elapsed() < HANGS {
        std::thread::sleep(Duration::from_millis(20));
    }
    fs::write(folder.join(format!("{report}.ended")), "").expect("the sign of its end");
}

fn files_ending(folder: &Path, ending: &str) -> Vec<String> {
    let entries = fs::read_dir(folder).expect("the test's folder");
    let names = entries.map(|entry| entry.expect("an entry").file_name());
    let names = names.map(|name| name.to_string_lossy().into_owned());
    names.filter(|name| name.ends_with(ending)).collect()
}

/// Waits for the reports of this many stand-ins.
#[track_caller]
pub fn wait_reports(folder: &Path, count: usize) {
    let there = || files_ending(folder, ".report").len() >= count;
    wait("the reports of the programs started", there);
}

/// How many stand-ins have ended.
pub fn ended(folder: &Path) -> usize {
    files_ending(folder, ".ended").len()
}

#[track_caller]
pub fn wait(what: &str, holds: impl Fn() -> bool) {
    let begun = Instant::now();
    while !holds() {
        assert!(begun.elapsed() < HANGS, "{what} did not come");
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn hold_stand_ins(folder: &Path) {
    fs::write(folder.join(HOLD), "").expect("a file of the test");
}

pub fn release_stand_ins(folder: &Path) {
    let _ = fs::remove_file(folder.join(HOLD));
}

/// Where the file of a program (PE format) holds its subsystem.
fn subsystem_at(program: &[u8]) -> usize {
    let at = program[0x3C..0x40].try_into().expect("4 bytes");
    let header = u32::from_le_bytes(at) as usize;
    assert_eq!(&program[header..header + 4], b"PE\0\0", "a program's file");
    // The signature, the file header of 20 bytes, and 68 bytes of the optional header.
    header + 24 + 68
}

/// The host, and beside it the stand-ins; ended by force when dropped, also where the test fails.
pub struct Host {
    child: Child,
    folder: PathBuf,
}

impl Host {
    /// Starts the host in the role, its standard output and error redirected.
    #[track_caller]
    pub fn start(folder: &Path, role: &str, stand_ins: &[&str]) -> Host {
        let me = std::env::current_exe().expect("this test program");
        let mut program = fs::read(me).expect("its file");
        for name in stand_ins {
            fs::write(folder.join(format!("{name}.exe")), &program).expect("a stand-in");
        }
        let at = subsystem_at(&program);
        program[at..at + 2].copy_from_slice(&WINDOWS_PROGRAM.to_le_bytes());
        let host = folder.join("host.exe");
        fs::write(&host, &program).expect("the host");
        let child = Command::new(host)
            .env(REPORTS, folder)
            .env(ROLE, role)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the host started");
        Host {
            child,
            folder: folder.to_owned(),
        }
    }

    /// Waits until the host has ended; fails where its role failed. It reads nothing of its output.
    #[track_caller]
    pub fn end(&mut self) {
        let begun = Instant::now();
        let exit = loop {
            if let Some(exit) = self.child.try_wait().expect("the host") {
                break exit;
            }
            assert!(begun.elapsed() < 2 * HANGS, "the host ends");
            std::thread::sleep(Duration::from_millis(10));
        };
        let failed = fs::read_to_string(self.folder.join("failed")).unwrap_or_default();
        assert!(exit.success(), "{exit}: {failed}");
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        release_stand_ins(&self.folder);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
