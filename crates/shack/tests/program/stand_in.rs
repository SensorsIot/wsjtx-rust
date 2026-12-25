//! This test program as another one, by a copy of its file under another name:
//!
//! - `host.exe`, a Windows program without a console, as the product is one: it runs one of the
//!   HOST_ROLES of the module above, so that the code of the product meets there what it meets in
//!   the product.
//! - any other name, a stand-in for a program of the PC, found before that one since it stands in the
//!   host's own folder, where Command looks first. It is a console program, as curl, PowerShell, reg
//!   and TQSL are to the host: it reports whether it has a console window, and does nothing.
//!
//! Both begin before the `main` of the test program, whose arguments are those of the program it
//! stands for, and only where the variable REPORTS names the folder of a test.

#![allow(
    dead_code,
    reason = "each test program compiles this module for itself and uses a part of it"
)]

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::HOST_ROLES;

/// What a host does, by the name of its role; it is given the folder of the test.
pub type Role = (&'static str, fn(&Path));

const REPORTS: &str = "WSJT_RUST_TEST_REPORTS";
const ROLE: &str = "WSJT_RUST_TEST_HOST_ROLE";
const LOOKS_FOR: &str = "WSJT_RUST_TEST_LOOKS_FOR";
/// While this file is in the folder, no stand-in ends.
const HOLD: &str = "hold";
const HANGS: Duration = Duration::from_secs(60);

/// IMAGE_SUBSYSTEM_WINDOWS_GUI and IMAGE_SUBSYSTEM_WINDOWS_CUI of a program's file.
pub const WINDOWS_PROGRAM: u16 = 2;
pub const CONSOLE_PROGRAM: u16 = 3;

#[link(name = "kernel32")]
extern "system" {
    fn GetConsoleWindow() -> *mut core::ffi::c_void;
    fn SetStdHandle(which: u32, handle: *mut core::ffi::c_void) -> i32;
}

/// This process loses its standard input, output and error, as a program started from the desktop has
/// none.
#[allow(
    unsafe_code,
    reason = "std has nothing for the console and the standard handles of a process"
)]
pub fn without_standard_handles() {
    for which in [-10_i32, -11, -12] {
        // SAFETY: the call takes these three numbers and a null handle; the ones left stay open.
        let set = unsafe { SetStdHandle(which as u32, std::ptr::null_mut()) };
        assert_ne!(set, 0, "the handle {which} gone");
    }
}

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

#[allow(
    unsafe_code,
    reason = "std has nothing for the console and the standard handles of a process"
)]
fn stand_in(name: &str, folder: &Path) {
    // SAFETY: the call takes nothing and gives a handle that is only compared.
    let window = !unsafe { GetConsoleWindow() }.is_null();
    let looked_for = std::env::var_os(LOOKS_FOR);
    let text = looked_for.is_some_and(|text| {
        let others = std::env::vars_os().filter(|(name, _)| name != LOOKS_FOR);
        let mut given = others.map(|(_, value)| value).chain(std::env::args_os());
        given.any(|value| value == text)
    });
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    let report = format!(
        "{name}-{}-{}",
        std::process::id(),
        time.expect("the time").as_nanos()
    );
    // Whole or not there: it gets its name once it is written.
    let writing = folder.join(format!("{report}.writing"));
    fs::write(&writing, format!("{window} {text}")).expect("the report");
    fs::rename(&writing, folder.join(format!("{report}.report"))).expect("its name");
    let begun = Instant::now();
    while folder.join(HOLD).exists() && begun.elapsed() < HANGS {
        std::thread::sleep(Duration::from_millis(20));
    }
    fs::write(folder.join(format!("{report}.ended")), "").expect("the sign of its end");
}

/// What a stand-in reported.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Report {
    /// The name of the program it stands for.
    pub program: String,
    pub console_window: bool,
    /// The text looked for is one of its arguments or a value of its environment.
    pub given_text: bool,
}

fn files_ending(folder: &Path, ending: &str) -> Vec<String> {
    let entries = fs::read_dir(folder).expect("the test's folder");
    let names = entries.map(|entry| entry.expect("an entry").file_name());
    let names = names.map(|name| name.to_string_lossy().into_owned());
    names.filter(|name| name.ends_with(ending)).collect()
}

/// The reports so far, in the order of the programs.
pub fn reports(folder: &Path) -> Vec<Report> {
    let files = files_ending(folder, ".report").into_iter();
    let mut reports: Vec<Report> = files
        .map(|file| {
            let text = fs::read_to_string(folder.join(&file)).expect("a report");
            let (window, given) = text.split_once(' ').expect("two values");
            let mut parts = file.rsplitn(3, '-');
            Report {
                program: parts.nth(2).expect("the program").to_owned(),
                console_window: window == "true",
                given_text: given == "true",
            }
        })
        .collect();
    reports.sort();
    reports
}

/// Waits for this many reports and gives them.
#[track_caller]
pub fn wait_reports(folder: &Path, count: usize) -> Vec<Report> {
    let there = || reports(folder).len() >= count;
    wait("the reports of the programs started", there);
    reports(folder)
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

/// The subsystem of the program in the file.
pub fn subsystem(file: &Path) -> u16 {
    let program = fs::read(file).expect("the program's file");
    let at = subsystem_at(&program);
    u16::from_le_bytes([program[at], program[at + 1]])
}

/// The host, and beside it the stand-ins; ended by force when dropped, also where the test fails.
pub struct Host {
    child: Child,
    folder: PathBuf,
}

/// What a host wrote that did what its role says.
pub struct Written {
    pub standard_output: String,
    pub standard_error: String,
}

impl Host {
    /// Starts the host in the role, its standard output and error redirected. The stand-ins look for
    /// `looks_for` in what they are given.
    #[track_caller]
    pub fn start(folder: &Path, role: &str, stand_ins: &[&str], looks_for: &str) -> Host {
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
            .env(LOOKS_FOR, OsString::from(looks_for))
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

    /// From here on nobody reads its standard output and error.
    pub fn without_reader(&mut self) {
        self.child.stdout = None;
        self.child.stderr = None;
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

    /// `end`, and what it wrote, read to its end as by whoever redirected it: this returns only once
    /// no program holds that output, a stand-in the host handed it on to among them.
    #[track_caller]
    pub fn written(&mut self) -> Written {
        self.end();
        Written {
            standard_output: text_of(self.child.stdout.take()),
            standard_error: text_of(self.child.stderr.take()),
        }
    }
}

fn text_of(pipe: Option<impl Read>) -> String {
    let mut text = String::new();
    if let Some(mut pipe) = pipe {
        pipe.read_to_string(&mut text).expect("the host's text");
    }
    text
}

impl Drop for Host {
    fn drop(&mut self) {
        release_stand_ins(&self.folder);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
