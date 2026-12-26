//! The PC's Edge without a window, worked over its DevTools protocol: one Edge for all tests of the
//! test process, and for each test a browser context that no other test uses at the same time, reached
//! by a WebSocket client of RFC 6455 written here, since the crate has no client of its own.
//!
//! The browser is found at WSJT_RUST_BROWSER, else where Edge stands on Windows. The first test that
//! needs it starts it. It keeps its profile in a folder of the test process, and its temporary files
//! in a folder of that one. It runs in a Job Object, which ends it with the test process however that
//! ends. Where the test process ends by itself, passed or failed, the folder goes too; after a kill
//! the folder stays, and the next run removes it.
//!
//! A test's context, with its storage and every window its page opens, goes with the test, unless the
//! test lays it idle for the next one. At most AT_ONCE contexts are open in the test process at once,
//! idle ones included: a test waits for its turn before it makes its own, and gives the turn back once
//! that is removed; where no turn is left an idle context is closed for it. Where Edge ends
//! unexpectedly, or leaves a command or the opening of its socket without an answer until the time
//! limit, the tests that use it fail, its idle contexts go with it, and the next test starts a new Edge.
//! Where a tab's render process ends, its test fails at once; only while the context is still being
//! made, the way to its first page included, is all made once more, and an idle context whose tab ended
//! goes and fails no test.
//!
//! Each wait ends on the condition it waits for; its limit is a last resort. A failure that is not
//! the page's begins with HELPER.

use std::collections::HashMap;
use std::ffi::{c_void, OsStr};
use std::io::{self, Read, Write};
use std::mem::ManuallyDrop;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Once, OnceLock, PoisonError, TryLockError};
use std::time::{Duration, Instant};
use std::{env, fs, mem, ptr, thread};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, FILETIME, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next,
    PROCESSENTRY32W, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
    JobObjectBasicAccountingInformation, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_AFFINITY,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, GetThreadPriority, OpenProcess, OpenThread, ResumeThread, SetThreadPriority,
    SuspendThread, TerminateProcess, WaitForSingleObject, CREATE_SUSPENDED,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    THREAD_PRIORITY_NORMAL, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_LIMITED_INFORMATION,
    THREAD_SUSPEND_RESUME, THREAD_SYNCHRONIZE,
};
use wsjt_rust_settings::Json;

/// How long a test waits for the browser before it gives up: a guard against a hang, no promise,
/// and long enough for a busy PC.
pub const HANGS: Duration = Duration::from_secs(120);

/// How long a test waits for its turn while no other gives one back: longer than one test, with
/// the last resorts of its own waits, holds a turn.
const NO_TURN: Duration = Duration::from_secs(900);

/// How long Windows may take to tell that a process killed has ended, and to let go its files.
const ENDS: Duration = Duration::from_secs(10);

/// The start of every failure of the helper itself. A script that throws in the page and an
/// assertion of a test do not carry it.
pub const HELPER: &str = "THE PAGE TESTS' HELPER FAILS:";

/// The message of a wait that gave up: what it waited for, how long, and what it saw last.
fn gave_up(what: &str, waited: Duration, last: &str) -> String {
    format!(
        "{HELPER} {what}: not after {:.1} s; last seen: {last}",
        waited.as_secs_f64()
    )
}

/// What an attempt of a wait found instead of what it waits for.
pub enum Missing {
    /// It may still come; what was seen.
    Yet(String),
    /// It will not come; why.
    Ever(String),
}

/// Tries every `step` until it is there, at the most for `limit`; else the message of the failure.
pub fn wait_until<T>(
    what: &str,
    limit: Duration,
    step: Duration,
    mut attempt: impl FnMut() -> Result<T, Missing>,
) -> Result<T, String> {
    let started = Instant::now();
    loop {
        match attempt() {
            Ok(there) => return Ok(there),
            Err(Missing::Yet(_)) if started.elapsed() < limit => thread::sleep(step),
            Err(Missing::Yet(last) | Missing::Ever(last)) => {
                return Err(gave_up(what, started.elapsed(), &last));
            }
        }
    }
}

/// Fails the test for the helper: what did not work, and the last error of Windows.
fn os_failure(what: &str) -> ! {
    panic!("{HELPER} {what}: {}", io::Error::last_os_error());
}

/// Tells what a clean-up could not do and never panics, since a `Drop` calls it. It goes to the
/// error output itself, which a passing test shows too, and past the lock of `io::stderr`, which a
/// thread may have held that the end of the process ended.
#[allow(
    unsafe_code,
    reason = "std's own error output takes a lock that may be held"
)]
fn report(cleaned: Result<(), String>) {
    if let Err(message) = cleaned {
        let handle = io::stderr().as_raw_handle();
        if !handle.is_null() {
            // SAFETY: the process's own error output, which is not closed here.
            let mut output = ManuallyDrop::new(unsafe { fs::File::from_raw_handle(handle) });
            let _ = output.write_all(format!("{message}\n").as_bytes());
        }
    }
}

/// The places Edge stands on Windows.
const EDGE: [&str; 2] = [
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
];

/// The most contexts that are open at once in one test process, whatever its threads.
pub const AT_ONCE: usize = 4;

/// The variable that hands the turns out in the reversed order of the tests' names, where it is
/// `reversed` and all tests start at once.
pub const ORDER: &str = "WSJT_RUST_UI_PAGES";

/// How long no further test may have come, in the reversed order, before the first turn is given.
const ALL_CAME: Duration = Duration::from_secs(2);

/// The turns of this process. Whoever holds SHARED may lock them, never the other way round.
struct Turns {
    /// The contexts that hold one, the idle ones too.
    held: usize,
    /// How many were given back or laid idle so far.
    given_back: u64,
    /// The contexts no test uses, each with its turn.
    idle: Vec<Browser>,
    /// The names of the tests that wait.
    waiting: Vec<String>,
    /// When the last test came, until all have come. For the reversed order.
    last_came: Option<Instant>,
    all_came: bool,
}

impl Turns {
    fn lock() -> MutexGuard<'static, Turns> {
        TURNS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the test of this name gets one now.
    fn has_one_for(&self, name: &str) -> bool {
        let is_next = !is_reversed() || self.waiting.iter().all(|other| other.as_str() <= name);
        is_next && (self.held < AT_ONCE || !self.idle.is_empty())
    }

    fn stops_waiting(&mut self, name: &str) {
        if let Some(at) = self.waiting.iter().position(|other| other == name) {
            self.waiting.swap_remove(at);
        }
    }
}

/// The turns, and the signal that one was given back or another test is the next.
static TURNS: Mutex<Turns> = Mutex::new(Turns {
    held: 0,
    given_back: 0,
    idle: Vec::new(),
    waiting: Vec::new(),
    last_came: None,
    all_came: false,
});
static FREED: Condvar = Condvar::new();

fn is_reversed() -> bool {
    static REVERSED: OnceLock<bool> = OnceLock::new();
    *REVERSED.get_or_init(|| env::var_os(ORDER).is_some_and(|order| order == "reversed"))
}

/// The name of the test that runs in this thread.
pub fn test_name() -> String {
    thread::current().name().unwrap_or("a test").to_owned()
}

/// How many tests wait for a turn. For the self-tests.
pub fn waiting() -> usize {
    Turns::lock().waiting.len()
}

/// One of the AT_ONCE turns, given back when it is dropped.
struct Turn;

/// What a test that waited gets.
enum Free {
    Turn(Turn),
    Idle(Box<Browser>),
}

impl Turn {
    /// Waits for a turn and takes it, that of an idle context where no other is left.
    fn take() -> Self {
        match Turn::wait(false) {
            Free::Turn(turn) => turn,
            Free::Idle(mut idle) => {
                let turn = idle.turn.take();
                drop(idle);
                turn.expect("an idle context has its turn")
            }
        }
    }

    /// Waits until fewer than AT_ONCE contexts hold a turn or one is idle. A test that can use an
    /// idle context gets it first. Many tests may wait for few turns, so the wait gives up only where
    /// none is given back for NO_TURN.
    fn wait(uses_idle: bool) -> Free {
        let name = test_name();
        let mut turns = Turns::lock();
        turns.waiting.push(name.clone());
        turns.last_came = Some(Instant::now());
        while is_reversed() && !turns.all_came {
            if turns.last_came.is_some_and(|at| at.elapsed() >= ALL_CAME) {
                turns.all_came = true;
                FREED.notify_all();
                break;
            }
            turns = FREED
                .wait_timeout(turns, Duration::from_millis(100))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        while !turns.has_one_for(&name) {
            let seen = turns.given_back;
            let (now, waited) = FREED
                .wait_timeout(turns, NO_TURN)
                .unwrap_or_else(PoisonError::into_inner);
            turns = now;
            if waited.timed_out() && turns.given_back == seen && !turns.has_one_for(&name) {
                turns.stops_waiting(&name);
                let last = format!("{} contexts hold a turn", turns.held);
                drop(turns);
                panic!("{}", gave_up("a turn for a context", NO_TURN, &last));
            }
        }
        turns.stops_waiting(&name);
        // Another may be the next now, and more than one may be free.
        FREED.notify_all();
        if uses_idle || turns.held >= AT_ONCE {
            if let Some(idle) = turns.idle.pop() {
                return Free::Idle(Box::new(idle));
            }
        }
        turns.held += 1;
        Free::Turn(Turn)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut turns = Turns::lock();
        turns.held -= 1;
        turns.given_back += 1;
        FREED.notify_all();
    }
}

/// The browser's program.
fn program() -> PathBuf {
    if let Some(given) = env::var_os("WSJT_RUST_BROWSER") {
        return PathBuf::from(given);
    }
    EDGE.iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
        .unwrap_or_else(|| {
            panic!("{HELPER} no Edge on this PC, and WSJT_RUST_BROWSER names no browser")
        })
}

/// The start of the name of every folder of the helper; its use, the number of the test process and
/// a count follow.
const FOLDER: &str = "wsjt-rust-ui";

/// The use of a browser's folder in its name.
const BROWSER: &str = "browser";

/// A name no other folder of the helper has.
fn folder_name(purpose: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let count = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{FOLDER}-{purpose}-{}-{count}", std::process::id())
}

/// The number of the test process that made this folder of a browser; none for every other name.
fn maker_of(name: &OsStr) -> Option<u32> {
    let rest = name.to_str()?.strip_prefix(FOLDER)?.strip_prefix('-')?;
    let (maker, count) = rest
        .strip_prefix(BROWSER)?
        .strip_prefix('-')?
        .split_once('-')?;
    count.parse::<u64>().ok()?;
    maker.parse().ok()
}

/// Whether the test process that made a folder still runs. Windows gives its number to a later
/// process, which started after the folder was made. In doubt it runs.
#[allow(
    unsafe_code,
    reason = "std has nothing for the job, the threads and other processes"
)]
fn maker_runs(maker: u32, folder: &fs::Metadata) -> bool {
    // SAFETY: plain calls of the Win32 API; the handle opened here is closed here.
    unsafe {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        let process = OpenProcess(access, 0, maker);
        if process.is_null() {
            let error = io::Error::last_os_error().raw_os_error();
            return error != Some(ERROR_INVALID_PARAMETER as i32);
        }
        let ended = WaitForSingleObject(process, 0) == WAIT_OBJECT_0;
        let mut started: FILETIME = mem::zeroed();
        let mut others: [FILETIME; 3] = mem::zeroed();
        let [exit, kernel, user] = &mut others;
        let known = GetProcessTimes(process, &mut started, exit, kernel, user) != 0;
        CloseHandle(process);
        let started = (u64::from(started.dwHighDateTime) << 32) | u64::from(started.dwLowDateTime);
        !ended && !(known && started > folder.creation_time())
    }
}

/// A process as Windows lists it.
struct Listed {
    name: String,
    parent: u32,
    threads: u32,
}

/// Every process of the PC by its number; none where Windows gives no list.
#[allow(
    unsafe_code,
    reason = "std has nothing for the job, the threads and other processes"
)]
fn listed_processes() -> HashMap<u32, Listed> {
    let mut listed = HashMap::new();
    // SAFETY: plain calls of the Win32 API; the handle opened here is closed here.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return listed;
        }
        let mut entry: PROCESSENTRY32W = mem::zeroed();
        entry.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let name = entry.szExeFile.split(|&unit| unit == 0).next();
            let process = Listed {
                name: String::from_utf16_lossy(name.unwrap_or_default()),
                parent: entry.th32ParentProcessID,
                threads: entry.cntThreads,
            };
            listed.insert(entry.th32ProcessID, process);
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    listed
}

/// When the process started and whether it has ended, as far as Windows tells it.
#[allow(
    unsafe_code,
    reason = "std has nothing for the job, the threads and other processes"
)]
fn start_and_end(process: u32) -> String {
    // SAFETY: plain calls of the Win32 API; the handle opened here is closed here.
    let (started, ended) = unsafe {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        let opened = OpenProcess(access, 0, process);
        if opened.is_null() {
            return format!("not opened: {}", io::Error::last_os_error());
        }
        let ended = WaitForSingleObject(opened, 0) == WAIT_OBJECT_0;
        let mut started: FILETIME = mem::zeroed();
        let mut others: [FILETIME; 3] = mem::zeroed();
        let [exit, kernel, user] = &mut others;
        let known = GetProcessTimes(opened, &mut started, exit, kernel, user) != 0;
        CloseHandle(opened);
        (known.then_some(started), ended)
    };
    let started = started.map_or("at an unknown time".into(), |at| {
        // In steps of 100 ns from a midnight UTC on.
        let ms = ((u64::from(at.dwHighDateTime) << 32) | u64::from(at.dwLowDateTime)) / 10_000;
        let (s, ms) = (ms / 1000, ms % 1000);
        let (h, min, s) = (s / 3600 % 24, s / 60 % 60, s % 60);
        format!("{h:02}:{min:02}:{s:02}.{ms:03} UTC")
    });
    let state = if ended { "has exited" } else { "runs" };
    format!("started {started}, {state}")
}

/// Each of these processes for the message of a failure: its number, name, parent, start, whether it
/// has exited already, and its number of threads.
pub fn told_of(processes: &[u32]) -> String {
    let listed = listed_processes();
    let told = processes.iter().map(|process| {
        let state = start_and_end(*process);
        let Some(Listed {
            name,
            parent,
            threads,
        }) = listed.get(process)
        else {
            return format!("{process} (not listed, {state})");
        };
        let of = listed.get(parent).map_or("not listed", |of| &of.name);
        format!("{process} {name} (parent {parent} {of}, {state}, {threads} threads)")
    });
    told.collect::<Vec<_>>().join("; ")
}

/// Removes the browsers' folders that aborted runs left in `within`. One whose test process runs is
/// left alone. Of the others each is first renamed, which Windows refuses while a file in it is
/// open: so one that a browser still uses stays whole. Gives what it could not do.
pub fn remove_aborted(within: &Path, limit: Duration) -> Vec<String> {
    let entries = match fs::read_dir(within) {
        Ok(entries) => entries.flatten().collect::<Vec<_>>(),
        Err(error) => {
            let place = within.display();
            return vec![format!("{HELPER} the folders in {place}: {error}")];
        }
    };
    let mut failures = Vec::new();
    for entry in entries {
        let Some(maker) = maker_of(&entry.file_name()) else {
            continue;
        };
        let aborted = entry
            .metadata()
            .is_ok_and(|folder| folder.is_dir() && !maker_runs(maker, &folder));
        if !aborted {
            continue;
        }
        let folder = entry.path();
        let taken = within.join(folder_name(BROWSER));
        let what = format!("the end of the use of the folder {}", folder.display());
        let renamed = wait_until(&what, limit, Duration::from_millis(100), || {
            match fs::rename(&folder, &taken) {
                Ok(()) => Ok(true),
                // Another run took it.
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(error) => Err(Missing::Yet(error.to_string())),
            }
        });
        let removed = match renamed {
            Ok(true) => remove(&taken, HANGS),
            Ok(false) => Ok(()),
            Err(message) => Err(message),
        };
        failures.extend(removed.err());
    }
    failures
}

/// A directory of the test's own, removed when it is dropped.
pub struct OwnDirectory(pub PathBuf);

impl OwnDirectory {
    pub fn new(name: &str) -> Self {
        let path = env::temp_dir().join(folder_name(name));
        let _ = fs::remove_dir_all(&path);
        if let Err(error) = fs::create_dir_all(&path) {
            panic!("{HELPER} the directory {}: {error}", path.display());
        }
        OwnDirectory(path)
    }
}

impl Drop for OwnDirectory {
    fn drop(&mut self) {
        report(remove(&self.0, HANGS));
    }
}

/// Removes a folder with all in it, again and again while Windows refuses it.
pub fn remove(folder: &Path, limit: Duration) -> Result<(), String> {
    let what = format!("the removal of the folder {}", folder.display());
    wait_until(&what, limit, Duration::from_millis(100), || {
        let removed = fs::remove_dir_all(folder);
        match (folder.try_exists(), removed) {
            (Ok(false), _) => Ok(()),
            (_, Err(error)) => Err(Missing::Yet(error.to_string())),
            (Err(error), Ok(())) => Err(Missing::Yet(error.to_string())),
            (Ok(true), Ok(())) => Err(Missing::Yet("it is still there".into())),
        }
    })
}

/// One WebSocket of RFC 6455, as a client: text frames out, masked; frames in.
struct Socket {
    stream: TcpStream,
    /// What has come and is not read yet, so that a wait that gave up loses nothing.
    received: Vec<u8>,
    /// The frames of the message that is not whole yet.
    message: Vec<u8>,
}

impl Socket {
    /// Opens the socket at `ws://127.0.0.1:port/path`.
    fn connect(port: u16, path: &str) -> io::Result<Self> {
        let until = Instant::now() + HANGS;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let stream = TcpStream::connect_timeout(&address, HANGS)?;
        stream.set_write_timeout(Some(HANGS))?;
        let mut socket = Socket {
            stream,
            received: Vec::new(),
            message: Vec::new(),
        };
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
             Sec-WebSocket-Version: 13\r\n\r\n"
        );
        socket.stream.write_all(request.as_bytes())?;
        let end = loop {
            if let Some(at) = socket.received.windows(4).position(|w| w == b"\r\n\r\n") {
                break at + 4;
            }
            socket.read_more(until)?;
        };
        let head: Vec<u8> = socket.received.drain(..end).collect();
        let head = String::from_utf8_lossy(&head);
        if !head.starts_with("HTTP/1.1 101") {
            return Err(io::Error::other(format!("it does not open: {head}")));
        }
        Ok(socket)
    }

    /// Sends one text message.
    fn send(&mut self, text: &str) -> io::Result<()> {
        let payload = text.as_bytes();
        let mut frame = vec![0x81u8];
        match payload.len() {
            n if n < 126 => frame.push(0x80 | n as u8),
            n if n <= 0xFFFF => {
                frame.push(0x80 | 126);
                frame.extend_from_slice(&(n as u16).to_be_bytes());
            }
            n => {
                frame.push(0x80 | 127);
                frame.extend_from_slice(&(n as u64).to_be_bytes());
            }
        }
        let mask = [0x5au8, 0x17, 0xc3, 0x88];
        frame.extend_from_slice(&mask);
        frame.extend(payload.iter().enumerate().map(|(at, b)| b ^ mask[at % 4]));
        self.stream.write_all(&frame)
    }

    /// The next text message, at the latest at `until`; a ping is answered on the way.
    fn receive(&mut self, until: Instant) -> io::Result<String> {
        loop {
            let Some((head, payload)) = self.frame() else {
                self.read_more(until)?;
                continue;
            };
            match head & 0x0f {
                0x9 => {
                    let mut pong = vec![0x8a, 0x80 | payload.len() as u8, 0, 0, 0, 0];
                    pong.extend_from_slice(&payload);
                    self.stream.write_all(&pong)?;
                }
                0x8 => return Err(io::Error::other("the browser closed its socket")),
                0x0..=0x2 => {
                    self.message.extend_from_slice(&payload);
                    if head & 0x80 != 0 {
                        let message = mem::take(&mut self.message);
                        return String::from_utf8(message).map_err(io::Error::other);
                    }
                }
                _ => {}
            }
        }
    }

    /// The first byte and the payload of the next frame, where all of it has come.
    fn frame(&mut self) -> Option<(u8, Vec<u8>)> {
        let bytes = &self.received;
        let (length, start) = match bytes.get(1)? & 0x7f {
            126 => (
                u64::from(u16::from_be_bytes(bytes.get(2..4)?.try_into().ok()?)),
                4,
            ),
            127 => (u64::from_be_bytes(bytes.get(2..10)?.try_into().ok()?), 10),
            short => (u64::from(short), 2),
        };
        let end = start + length as usize;
        let payload = bytes.get(start..end)?.to_vec();
        let head = bytes[0];
        self.received.drain(..end);
        Some((head, payload))
    }

    /// Waits for more bytes of the browser, at the latest until `until`.
    fn read_more(&mut self, until: Instant) -> io::Result<()> {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "no answer"));
        }
        self.stream.set_read_timeout(Some(left))?;
        let mut bytes = [0u8; 16 * 1024];
        match self.stream.read(&mut bytes)? {
            0 => Err(io::Error::other("the browser closed its connection")),
            count => {
                self.received.extend_from_slice(&bytes[..count]);
                Ok(())
            }
        }
    }
}

/// A member of a JSON object.
pub fn member<'a>(json: &'a Json, name: &str) -> Option<&'a Json> {
    match json {
        Json::Object(members) => members.iter().find(|(n, _)| n == name).map(|(_, v)| v),
        _ => None,
    }
}

/// A JSON string.
pub fn string(text: &str) -> Json {
    Json::String(text.to_owned())
}

/// A JSON object of these members.
pub fn object(members: Vec<(&str, Json)>) -> Json {
    Json::Object(
        members
            .into_iter()
            .map(|(n, v)| (n.to_owned(), v))
            .collect(),
    )
}

/// The Edge that the tests of this process share.
pub struct Edge {
    port: u16,
    path: String,
    /// Dropped before the profile: the end of every process of the browser has begun before its
    /// folder goes.
    job: Job,
    profile: OwnDirectory,
}

/// The Edge new contexts are made in. Each test that uses it holds it too, so that one that ended
/// goes with the last of them.
static SHARED: Mutex<Option<Arc<Edge>>> = Mutex::new(None);

impl Edge {
    /// The Edge of this process: the one that runs, else a new one.
    fn shared() -> Arc<Edge> {
        static CLEARED: Once = Once::new();
        // Dropped after the lock is given back, since its clean-up may take long.
        let _ended;
        let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(edge) = shared.as_ref().filter(|edge| !edge.ended()) {
            return edge.clone();
        }
        let ended = shared.take();
        _ended = (ended.as_ref().map(Edge::take_idle), ended);
        CLEARED.call_once(|| {
            for failure in remove_aborted(&env::temp_dir(), ENDS) {
                report(Err(failure));
            }
        });
        let edge = Arc::new(Edge::start());
        *shared = Some(edge.clone());
        edge
    }

    fn start() -> Self {
        // Dropped in the opposite order where the start fails: the job, the folder.
        let profile = OwnDirectory::new(BROWSER);
        // The browser's temporary folders (msedge_url_fetcher*, scoped_dir*, ...) go with its profile.
        let temporary = profile.0.join("Temp");
        if let Err(error) = fs::create_dir_all(&temporary) {
            panic!("{HELPER} the browser's temporary folder: {error}");
        }
        let mut job = Job::new();
        let mut command = Command::new(program());
        command
            .args([
                "--headless=new",
                "--disable-gpu",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--disable-background-timer-throttling",
                "--disable-renderer-backgrounding",
                "--remote-debugging-port=0",
                // Each tab is given its own size.
                "--window-size=1280,800",
                &format!("--user-data-dir={}", profile.0.display()),
                "about:blank",
            ])
            .env("TEMP", &temporary)
            .env("TMP", &temporary)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let first = job.spawn(&mut command);
        let (port, path) = active_port(&profile.0, first);
        Edge {
            port,
            path,
            job,
            profile,
        }
    }

    /// Whether Windows tells that its first process has ended.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    fn ended(&self) -> bool {
        self.job.first.as_ref().is_some_and(|first| {
            // SAFETY: the handle is open as long as the child is.
            unsafe { WaitForSingleObject(first.as_raw_handle(), 0) == WAIT_OBJECT_0 }
        })
    }

    /// Whether it is gone, asked after a failure. Just after a kill its process still counts as
    /// running, and its port, which then refuses, tells it first.
    fn gone(&self) -> bool {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        wait_until("its end", ENDS, Duration::from_millis(50), || {
            if self.ended() || TcpStream::connect_timeout(&address, ENDS).is_err() {
                Ok(())
            } else {
                Err(Missing::Yet("it runs".into()))
            }
        })
        .is_ok()
    }

    /// No new context is made in this one, and its idle ones go.
    fn retire(self: &Arc<Self>) {
        // Dropped after the lock is given back.
        let _idle;
        let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
        if shared.as_ref().is_some_and(|edge| Arc::ptr_eq(edge, self)) {
            *shared = None;
        }
        _idle = self.take_idle();
    }

    /// The idle contexts of this Edge, which ended or hangs. Each goes with its socket, without a
    /// command that nobody would answer.
    fn take_idle(self: &Arc<Self>) -> Vec<Browser> {
        let mut turns = Turns::lock();
        let (mut own, others): (Vec<_>, Vec<_>) = mem::take(&mut turns.idle)
            .into_iter()
            .partition(|idle| Arc::ptr_eq(&idle.edge, self));
        turns.idle = others;
        for idle in &mut own {
            idle.context.clear();
        }
        own
    }

    /// Ends its first process alone, as a crash does. For the self-tests.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    pub fn crash(&self) {
        let first = self.job.first.as_ref().expect("an Edge has started");
        // SAFETY: the handle is open as long as the child is.
        if unsafe { TerminateProcess(first.as_raw_handle(), 1) } == 0 {
            os_failure("the kill of the browser");
        }
    }

    /// The processes of it, as the report of a job that does not end tells them. For the self-tests.
    pub fn told(&self) -> String {
        self.job.told()
    }

    /// Stops its first process, which runs on without an answer. For the self-tests.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    pub fn hang(&self) {
        let first = self.job.first.as_ref().expect("an Edge has started");
        // SAFETY: the handle is one of a thread, open for the call.
        change_threads(first.id(), |thread| unsafe { SuspendThread(thread) });
    }

    /// Lets its processes run on these processors alone, each thread at this priority within the class
    /// of its process. For the self-tests.
    pub fn confine(&self, processors: usize, priority: i32) {
        self.job.limit(Some(processors));
        self.job
            .prioritize(priority)
            .unwrap_or_else(|error| panic!("{HELPER} the priority of the browser: {error}"));
    }

    /// The priority of each of its threads that has not ended, within the class of its process. For
    /// the self-tests.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    pub fn priorities(&self) -> Vec<i32> {
        let mut found = Vec::new();
        each_thread(
            |process| self.job.holds(process),
            THREAD_QUERY_LIMITED_INFORMATION | THREAD_SYNCHRONIZE,
            |thread| {
                // SAFETY: the handle is one of a thread, open for both calls.
                let (priority, ended) = unsafe {
                    let priority = GetThreadPriority(thread);
                    (priority, WaitForSingleObject(thread, 0) == WAIT_OBJECT_0)
                };
                if !ended {
                    found.push(priority);
                }
                !ended
            },
        )
        .unwrap_or_else(|error| panic!("{HELPER} the threads of the browser: {error}"));
        found
    }

    /// Ends its processes, as its last user does. For the self-tests.
    pub fn end(&self) -> Result<(), String> {
        self.job.end(HANGS)
    }
}

/// Ends the shared Edge and removes its folder at the end of the test process. The other threads
/// have ended by then, wherever they were, so that no lock may be waited for.
fn end_shared() {
    let shared = match SHARED.try_lock() {
        Ok(mut shared) => shared.take(),
        Err(TryLockError::Poisoned(shared)) => shared.into_inner().take(),
        Err(TryLockError::WouldBlock) => {
            let what = "the test process ends while a browser starts, whose folder stays";
            return report(Err(format!("{HELPER} {what}")));
        }
    };
    if let Some(edge) = shared {
        report(edge.job.end(HANGS));
        report(remove(&edge.profile.0, HANGS));
        mem::forget(edge);
    }
}

/// Windows calls it at the start and the end of the process and of each thread. The end of a test
/// process with a failed test runs neither the `Drop` of a static nor a handler of `atexit`.
#[allow(
    unsafe_code,
    reason = "only the loader of Windows tells the end of a test process that failed"
)]
unsafe extern "system" fn at_loader(_: *mut c_void, reason: u32, _: *mut c_void) {
    const DLL_PROCESS_DETACH: u32 = 0;
    if reason == DLL_PROCESS_DETACH {
        // A panic may not leave a call of Windows.
        let _ = std::panic::catch_unwind(end_shared);
    }
}

/// The list of the program's callbacks that the loader of Windows calls.
#[allow(
    unsafe_code,
    reason = "only the loader of Windows tells the end of a test process that failed"
)]
#[used]
#[link_section = ".CRT$XLB"]
static AT_LOADER: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) = at_loader;

/// What a test gets for a page that tests use one after another.
pub enum Place {
    /// An idle context, with what it was laid idle with.
    Idle(Browser),
    /// A new context, the page in its tab loaded.
    New(Browser),
}

/// What the test did with the pointer, the keys and the touches of the tab and has not undone.
#[derive(Default)]
struct Input {
    /// What is held: its name, and the command that lets it go.
    held: Vec<(String, &'static str, Json)>,
    /// Whether the pointer is in the window.
    has_pointer: bool,
}

impl Input {
    /// Takes note of a command to the tab.
    fn note(&mut self, method: &str, params: &Json) {
        let text = |name| match member(params, name) {
            Some(Json::String(text)) => text.as_str(),
            _ => "",
        };
        let kind = text("type");
        let (method, thing, release) = match method {
            "Input.dispatchMouseEvent" => {
                self.has_pointer = true;
                let thing = format!("the {} mouse button", text("button"));
                ("Input.dispatchMouseEvent", thing, "mouseReleased")
            }
            "Input.dispatchKeyEvent" => {
                let thing = format!("the key {:?}", text("key"));
                ("Input.dispatchKeyEvent", thing, "keyUp")
            }
            "Input.dispatchTouchEvent" => {
                ("Input.dispatchTouchEvent", "a touch".into(), "touchCancel")
            }
            _ => return,
        };
        match kind {
            "mousePressed" | "keyDown" | "rawKeyDown" | "touchStart" => {
                let Json::Object(members) = params else {
                    return;
                };
                let undone = members
                    .iter()
                    .filter(|(name, _)| name != "text")
                    .map(|(name, value)| match name.as_str() {
                        "type" => (name.clone(), string(release)),
                        "buttons" => (name.clone(), Json::Number("0".into())),
                        "touchPoints" => (name.clone(), Json::Array(Vec::new())),
                        _ => (name.clone(), value.clone()),
                    })
                    .collect();
                self.held.retain(|(held, _, _)| *held != thing);
                self.held.push((thing, method, Json::Object(undone)));
            }
            "mouseReleased" | "keyUp" | "touchEnd" | "touchCancel" => {
                self.held.retain(|(held, _, _)| *held != thing);
            }
            _ => {}
        }
    }
}

/// A browser context in the shared Edge, with one tab attached: a test's own, or one that tests use
/// one after another.
pub struct Browser {
    socket: Socket,
    session: String,
    /// The browser's name of the tab.
    target: String,
    /// The browser's name of the context; empty until it is made.
    context: String,
    next_id: u64,
    /// How long each wait for the browser lasts at the most: HANGS, unless a test sets it.
    pub limit: Duration,
    /// The events of the tab that no wait has taken, oldest first.
    pub events: Vec<Json>,
    /// How the tab ended, once the browser has told it: no wait for the tab goes on from then.
    tab_gone: Option<String>,
    /// Whether the last command got no answer within its limit.
    unanswered: bool,
    /// The size of the tab at its opening, in CSS pixels.
    size: (u32, u32),
    input: Input,
    /// Whether every question of the browser, such as the one before leaving, is answered with yes.
    says_yes: bool,
    /// The state at the first opening of a page that tests use one after another.
    pub first: Option<Json>,
    edge: Arc<Edge>,
    /// Dropped last: the turn is given back once the context is removed.
    turn: Option<Turn>,
}

/// Removes the context and every window in it with the test, also while the test unwinds.
impl Drop for Browser {
    fn drop(&mut self) {
        if self.context.is_empty() {
            return;
        }
        // Where Edge gives no answer the context goes with the socket, so its removal is only tried.
        let tried = self.unanswered;
        self.limit = if tried { ENDS } else { HANGS };
        let context = object(vec![("browserContextId", string(&self.context))]);
        let what = "the removal of the test's context";
        if let Err(failure) = self.send(what, "Target.disposeBrowserContext", context, None) {
            // An Edge that is gone has no context left.
            if !tried && (failure.cause == Cause::TimedOut || !self.edge.gone()) {
                report(Err(failure.message));
            }
        }
    }
}

/// A moment while a context is made, at which a self-test can do harm.
pub enum Making<'a> {
    /// The context has no tab yet.
    Context(&'a Edge),
    /// Its tab is attached and has had no command yet.
    Tab(&'a mut Browser),
}

/// How a self-test ends the render process of a tab.
#[derive(Debug, Clone, Copy)]
pub enum TabEnd {
    /// It crashes.
    Crash,
    /// Windows ends it with the exit code 0: the browser tells no crash and detaches the tab.
    Exit,
}

/// Why the browser gave no result.
pub struct Failure {
    pub message: String,
    cause: Cause,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Cause {
    /// Edge may hang: `Edge::gone` cannot be asked, since the port of one that hangs refuses too once
    /// its queue is full.
    TimedOut,
    /// The tab's render process has ended, while Edge may run on.
    TabGone,
    /// The page the command was for went before its answer, as at a load.
    PageLeft,
    Other,
}

impl Cause {
    fn of(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::TimedOut => Cause::TimedOut,
            _ => Cause::Other,
        }
    }
}

/// What this message of the browser tells of the end of the tab, after which the tab answers no
/// command and gives no event.
fn end_of_tab(message: &Json) -> Option<String> {
    let method = member(message, "method")?;
    if *method == string("Inspector.targetCrashed") {
        return Some("the tab's render process has crashed".into());
    }
    if *method != string("Inspector.detached") {
        return None;
    }
    let reason = member(message, "params").and_then(|params| member(params, "reason"));
    Some(match reason {
        Some(Json::String(reason)) => format!("the tab is detached: {reason}"),
        _ => "the tab is detached".into(),
    })
}

/// Edge's reason for a page it gave up on the way, also where the tab's render process ended.
const ABORTED: &str = "net::ERR_ABORTED";

/// Edge's error to a command whose page goes before the answer.
const PAGE_LEFT: &str = "Inspected target navigated or closed";

/// A page the tab was sent to: its address and the browser's name of this one load.
pub struct Load {
    url: String,
    loader: String,
}

impl Browser {
    /// Makes a context in the shared Edge, once fewer than AT_ONCE are open in this process, and
    /// opens one tab of this size at `url`; the page there has loaded.
    pub fn start(url: &str, width: u32, height: u32) -> Self {
        Browser::start_with(url, width, height, None)
    }

    /// The same; the script, if one is given, runs in every page of the tab before the page's own.
    pub fn start_with(url: &str, width: u32, height: u32, script: Option<&str>) -> Self {
        Browser::opened(Turn::take(), url, width, height, script)
    }

    /// Until the page at `url` is in the tab, none has been there: its making goes until then.
    fn opened(turn: Turn, url: &str, width: u32, height: u32, script: Option<&str>) -> Self {
        let (mut browser, load) = Browser::made_with(turn, |edge, turn| {
            let mut browser = Browser::set_up(edge, turn, width, height, &mut |_| ())?;
            if let Some(script) = script {
                let session = browser.session.clone();
                let source = object(vec![("source", string(script))]);
                let method = "Page.addScriptToEvaluateOnNewDocument";
                browser.ask(method, source, Some(&session))?;
            }
            let load = browser.go(url)?;
            Ok((browser, load))
        });
        browser.wait_loaded(&load);
        browser
    }

    /// The context with its one tab still at `about:blank`, whose own load event may still come.
    pub fn blank(width: u32, height: u32) -> Self {
        Browser::made(width, height, |_| ())
    }

    /// The same; `during` is called at each moment of Making.
    pub fn made(width: u32, height: u32, mut during: impl FnMut(Making)) -> Self {
        Browser::made_with(Turn::take(), |edge, turn| {
            Browser::set_up(edge, turn, width, height, &mut during)
        })
    }

    /// What `make` makes in the shared Edge. No page has been in the tab yet, so what ends here is no
    /// page's doing: all is made once more where Edge goes, in a new one, and once more where the
    /// tab's render process ends. Neither uses up the other's attempt. The turn goes with an attempt
    /// that fails, and the next attempt waits for another.
    fn made_with<T>(turn: Turn, mut make: impl FnMut(&Arc<Edge>, Turn) -> Result<T, Failure>) -> T {
        let mut turn = Some(turn);
        let (mut edge_went, mut tab_went) = (false, false);
        loop {
            let turn = turn.take().unwrap_or_else(Turn::take);
            let edge = Edge::shared();
            let failure = match make(&edge, turn) {
                Ok(made) => return made,
                Err(failure) => failure,
            };
            let went_before = match failure.cause {
                Cause::TabGone => mem::replace(&mut tab_went, true),
                Cause::PageLeft | Cause::Other if edge.gone() => {
                    edge.retire();
                    mem::replace(&mut edge_went, true)
                }
                Cause::TimedOut | Cause::PageLeft | Cause::Other => true,
            };
            if went_before {
                panic!("{}", failure.message);
            }
            // At the end of the round the test holds this Edge no more: the folder of one that is
            // gone goes before the new one starts, where no other test uses it.
        }
    }

    /// An idle context, set to this size, else a new one of this size with the page at `url`.
    pub fn idle_or_new(url: &str, width: u32, height: u32) -> Place {
        loop {
            let turn = match Turn::wait(true) {
                Free::Turn(turn) => turn,
                Free::Idle(mut idle) => match idle.show_size(width, height) {
                    Ok(()) => return Place::Idle(*idle),
                    // Its tab ended while it was idle, which is no doing of this test: it goes.
                    Err(failure) if failure.cause == Cause::TabGone => continue,
                    // Its Edge ended while it was idle.
                    Err(failure) if idle.is_gone_after(&failure) => {
                        idle.edge.retire();
                        continue;
                    }
                    Err(failure) => panic!("{}", failure.message),
                },
            };
            return Place::New(Browser::opened(turn, url, width, height, None));
        }
    }

    /// Lays the context idle for the next test. One whose Edge is given to no further test goes.
    pub fn lay_idle(self) {
        // Locked until it is idle, so that the end of its Edge does not miss it.
        let shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
        let is_shared = shared
            .as_ref()
            .is_some_and(|edge| Arc::ptr_eq(edge, &self.edge) && !edge.ended());
        if is_shared {
            let mut turns = Turns::lock();
            turns.idle.push(self);
            turns.given_back += 1;
            FREED.notify_all();
        } else {
            drop(shared);
            drop(self);
        }
    }

    /// Whether this failure came from the end of the Edge.
    pub fn is_gone_after(&self, failure: &Failure) -> bool {
        failure.cause != Cause::TimedOut && self.edge.gone()
    }

    /// Gives the window of the tab this size, in CSS pixels, and waits until the page has it.
    fn show_size(&mut self, width: u32, height: u32) -> Result<(), Failure> {
        let session = self.session.clone();
        let params = metrics(width, height);
        self.ask("Emulation.setDeviceMetricsOverride", params, Some(&session))?;
        let shown = "new Promise((done) => { const look = () => \
                     innerWidth === WIDTH && innerHeight === HEIGHT ? done(true) : setTimeout(look, 5); look(); })";
        let shown = shown
            .replace("WIDTH", &width.to_string())
            .replace("HEIGHT", &height.to_string());
        self.evaluate(&shown, false).map(|_| ())
    }

    /// Puts the tab back to what it was at its opening and loads the page at `url` anew. A test may
    /// have left a question of the browser open, and the page may ask before it is left: both are
    /// answered with yes.
    pub fn restore(&mut self, url: &str) -> Result<(), Failure> {
        self.limit = HANGS;
        self.says_yes = true;
        let restored = self.restore_tab(url);
        self.says_yes = false;
        restored
    }

    fn restore_tab(&mut self, url: &str) -> Result<(), Failure> {
        // Where none is open the browser refuses it, which nobody reads.
        self.say_yes();
        let session = self.session.clone();
        let session = Some(session.as_str());
        for (_, method, release) in mem::take(&mut self.input.held) {
            self.ask(method, release, session)?;
        }
        let outside = object(vec![
            ("type", string("mouseMoved")),
            ("x", Json::Number("-100".into())),
            ("y", Json::Number("-100".into())),
        ]);
        self.ask("Input.dispatchMouseEvent", outside, session)?;
        self.input.has_pointer = false;
        let off = object(vec![("enabled", Json::Bool(false))]);
        self.ask("Emulation.setTouchEmulationEnabled", off, session)?;
        self.close_other_windows()?;
        let (width, height) = self.size;
        let size = metrics(width, height);
        self.ask("Emulation.setDeviceMetricsOverride", size, session)?;
        let load = self.go(url)?;
        self.loaded(&load)?;
        // Of the page that is there now, since the one before could write until it went.
        let clear = "localStorage.clear(); sessionStorage.clear(); window.name = ''";
        self.evaluate(clear, false)?;
        let context = object(vec![("browserContextId", string(&self.context))]);
        self.ask("Storage.clearCookies", context, None)?;
        self.forget_history()?;
        self.events.clear();
        Ok(())
    }

    /// The tab's history holds the page it shows alone.
    pub fn forget_history(&mut self) -> Result<(), Failure> {
        let session = self.session.clone();
        self.ask(
            "Page.resetNavigationHistory",
            object(vec![]),
            Some(&session),
        )?;
        Ok(())
    }

    /// Closes every window of the context but the tab.
    fn close_other_windows(&mut self) -> Result<(), Failure> {
        let started = Instant::now();
        loop {
            let others = self.other_windows()?;
            if others.is_empty() {
                return Ok(());
            }
            if started.elapsed() > self.limit {
                let last = format!("{} windows", others.len());
                return Err(Failure {
                    message: gave_up("the end of the page's windows", started.elapsed(), &last),
                    cause: Cause::Other,
                });
            }
            for other in others {
                // One that closes already is not found.
                let closed = object(vec![("targetId", string(&other))]);
                if let Err(failure) = self.ask("Target.closeTarget", closed, None) {
                    if failure.cause == Cause::TimedOut {
                        return Err(failure);
                    }
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// The windows of the context that show a page, without the tab.
    fn other_windows(&mut self) -> Result<Vec<String>, Failure> {
        let targets = self.ask("Target.getTargets", object(vec![]), None)?;
        let own = [string(&self.context), string(&self.target)];
        let Some(Json::Array(infos)) = member(&targets, "targetInfos") else {
            panic!("{HELPER} the browser's targets: {}", targets.text());
        };
        Ok(infos
            .iter()
            .filter(|info| {
                member(info, "type") == Some(&string("page"))
                    && member(info, "browserContextId") == Some(&own[0])
                    && member(info, "targetId") != Some(&own[1])
            })
            .map(|info| text_of(info, "targetId"))
            .collect())
    }

    /// Whether a question of the browser is open, as its events told so far.
    pub fn has_question(&self) -> bool {
        let told = self.events.iter().rev().find_map(|event| {
            let method = member(event, "method")?;
            if *method == string("Page.javascriptDialogOpening") {
                Some(true)
            } else if *method == string("Page.javascriptDialogClosed") {
                Some(false)
            } else {
                None
            }
        });
        told == Some(true)
    }

    /// Answers the question of the browser that is open. No wait takes the result; where the socket
    /// is broken, the next command says so.
    fn say_yes(&mut self) {
        let command = object(vec![
            ("id", Json::Number(self.next_id.to_string())),
            ("method", string("Page.handleJavaScriptDialog")),
            ("params", object(vec![("accept", Json::Bool(true))])),
            ("sessionId", string(&self.session)),
        ]);
        self.next_id += 1;
        let _ = self.socket.send(&command.text());
    }

    /// The part of the state a test can leave that the page itself cannot tell: what is held, the
    /// pointer, the other windows, every cookie of the context, the errors not caught and the limit.
    pub fn state(&mut self) -> Result<Vec<(String, Json)>, Failure> {
        let limit = self.limit;
        let context = object(vec![("browserContextId", string(&self.context))]);
        let cookies = self.ask("Storage.getCookies", context, None)?;
        let windows = self.other_windows()?.len();
        let held = self.input.held.iter().map(|(name, _, _)| string(name));
        Ok(vec![
            ("held".into(), Json::Array(held.collect())),
            ("pointer".into(), Json::Bool(self.input.has_pointer)),
            ("windows".into(), Json::Number(windows.to_string())),
            (
                "cookies".into(),
                member(&cookies, "cookies").cloned().unwrap_or(Json::Null),
            ),
            ("uncaught".into(), Json::Array(self.uncaught())),
            ("limit".into(), string(&format!("{limit:?}"))),
        ])
    }

    /// The events of the errors nothing in the page caught, as the browser told them so far.
    pub fn uncaught(&self) -> Vec<Json> {
        let thrown = string("Runtime.exceptionThrown");
        self.events
            .iter()
            .filter(|event| member(event, "method") == Some(&thrown))
            .cloned()
            .collect()
    }

    /// Makes the context and its tab in this Edge.
    fn set_up(
        edge: &Arc<Edge>,
        turn: Turn,
        width: u32,
        height: u32,
        during: &mut impl FnMut(Making),
    ) -> Result<Self, Failure> {
        let socket = Socket::connect(edge.port, &edge.path).map_err(|error| {
            let cause = Cause::of(&error);
            if cause == Cause::TimedOut {
                // While this test holds its turn: the one that waits for it asks for an Edge at once.
                edge.retire();
            }
            Failure {
                message: format!("{HELPER} the browser's DevTools socket: {error}"),
                cause,
            }
        })?;
        let mut browser = Browser {
            socket,
            session: String::new(),
            target: String::new(),
            context: String::new(),
            next_id: 1,
            limit: HANGS,
            events: Vec::new(),
            tab_gone: None,
            unanswered: false,
            size: (width, height),
            input: Input::default(),
            says_yes: false,
            first: None,
            edge: edge.clone(),
            turn: Some(turn),
        };
        // Where the test cannot remove it, it goes with the socket.
        let detached = object(vec![("disposeOnDetach", Json::Bool(true))]);
        let context = browser.ask("Target.createBrowserContext", detached, None)?;
        browser.context = text_of(&context, "browserContextId");
        during(Making::Context(edge));
        let tab = object(vec![
            ("url", string("about:blank")),
            ("browserContextId", string(&browser.context)),
        ]);
        let target = browser.ask("Target.createTarget", tab, None)?;
        browser.target = text_of(&target, "targetId");
        let target = string(&browser.target);
        let attached = browser.ask(
            "Target.attachToTarget",
            object(vec![("targetId", target), ("flatten", Json::Bool(true))]),
            None,
        )?;
        let session = text_of(&attached, "sessionId");
        browser.session = session.clone();
        during(Making::Tab(&mut browser));
        for (method, params) in [
            ("Page.enable", object(vec![])),
            ("Runtime.enable", object(vec![])),
            (
                "Page.setLifecycleEventsEnabled",
                object(vec![("enabled", Json::Bool(true))]),
            ),
            ("Emulation.setDeviceMetricsOverride", metrics(width, height)),
        ] {
            browser.ask(method, params, Some(&session))?;
        }
        Ok(browser)
    }

    /// Sends the tab to `url`. A browser that cannot go there fails the test at once with its reason.
    pub fn navigate(&mut self, url: &str) -> Load {
        self.go(url)
            .unwrap_or_else(|failure| panic!("{}", failure.message))
    }

    fn go(&mut self, url: &str) -> Result<Load, Failure> {
        let started = Instant::now();
        let what = format!("the page {url}");
        let session = self.session.clone();
        let params = object(vec![("url", string(url))]);
        let answer = self.send(&what, "Page.navigate", params, Some(&session))?;
        if let Some(Json::String(reason)) = member(&answer, "errorText") {
            let mut cause = Cause::Other;
            let mut last = self.with_last_event(reason);
            // The browser tells the end of the tab only after this answer: a script finds it out.
            if reason == ABORTED {
                match self.evaluate("true", false) {
                    Err(failure) if failure.cause == Cause::TabGone => {
                        let gone = self.tab_gone.as_deref().unwrap_or_default();
                        last = format!("{reason}; {gone}");
                        cause = Cause::TabGone;
                    }
                    _ => {}
                }
            }
            return Err(Failure {
                message: gave_up(&what, started.elapsed(), &last),
                cause,
            });
        }
        Ok(Load {
            url: url.to_owned(),
            loader: text_of(&answer, "loaderId"),
        })
    }

    /// Waits until this load is done. The load event of another document, such as the tab's first
    /// `about:blank`, does not end the wait.
    pub fn wait_loaded(&mut self, load: &Load) {
        self.loaded(load)
            .unwrap_or_else(|failure| panic!("{}", failure.message));
    }

    fn loaded(&mut self, load: &Load) -> Result<(), Failure> {
        self.next_event(&format!("the load of {}", load.url), |event| {
            let Some(params) = member(event, "params") else {
                return false;
            };
            member(event, "method") == Some(&string("Page.lifecycleEvent"))
                && member(params, "name") == Some(&string("load"))
                && member(params, "loaderId") == Some(&string(&load.loader))
        })
        .map(|_| ())
    }

    /// The folder of the shared Edge's profile, which every process of that Edge names.
    pub fn profile(&self) -> &Path {
        &self.edge.profile.0
    }

    /// The Edge the context is in. For the self-tests.
    pub fn edge(&self) -> Arc<Edge> {
        self.edge.clone()
    }

    /// Ends the render process of the tab. A crash is not waited for. The exit is that of every render
    /// process of this Edge, since the browser does not tell which one is the tab's, and is repeated
    /// until the browser tells the tab's end: the ones listed first can be ending already, or be
    /// those of other tabs. For the self-tests.
    pub fn end_tab(&mut self, how: TabEnd) {
        match how {
            TabEnd::Crash => {
                let command = object(vec![
                    ("id", Json::Number(self.next_id.to_string())),
                    ("method", string("Page.crash")),
                    ("sessionId", string(&self.session)),
                ]);
                self.next_id += 1;
                self.socket
                    .send(&command.text())
                    .unwrap_or_else(|error| panic!("{HELPER} the crash of the tab: {error}"));
            }
            TabEnd::Exit => {
                let started = Instant::now();
                while self.tab_gone.is_none() {
                    assert!(
                        started.elapsed() < HANGS,
                        "{HELPER} the tab's render process does not end"
                    );
                    self.renderers().into_iter().for_each(exit);
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }

    /// The numbers of the render processes of this Edge. For the self-tests.
    pub fn renderers(&mut self) -> Vec<u32> {
        let told = self.command("SystemInfo.getProcessInfo", object(vec![]));
        let Some(Json::Array(listed)) = member(&told, "processInfo") else {
            panic!("{HELPER} the browser's processes: {}", told.text());
        };
        listed
            .iter()
            .filter(|p| member(p, "type") == Some(&string("renderer")))
            .map(|renderer| match member(renderer, "id") {
                Some(Json::Number(id)) => id.parse().expect("a process's number"),
                _ => panic!("{HELPER} a process's number: {}", renderer.text()),
            })
            .collect()
    }

    /// The browser's name of the test's own context.
    pub fn context(&self) -> &str {
        &self.context
    }

    /// The contexts open in the shared Edge, those of the other tests too.
    pub fn contexts(&mut self) -> Vec<String> {
        let open = self.command("Target.getBrowserContexts", object(vec![]));
        let Some(Json::Array(contexts)) = member(&open, "browserContextIds") else {
            panic!("{HELPER} the browser's contexts: {}", open.text());
        };
        let name = |context: &Json| match context {
            Json::String(name) => name.clone(),
            other => panic!("{HELPER} the name of a context: {}", other.text()),
        };
        contexts.iter().map(name).collect()
    }

    /// How many windows of this context show a page.
    pub fn page_windows(&mut self, context: &str) -> usize {
        let targets = self.command("Target.getTargets", object(vec![]));
        let Some(Json::Array(infos)) = member(&targets, "targetInfos") else {
            panic!("{HELPER} the browser's targets: {}", targets.text());
        };
        infos
            .iter()
            .filter(|info| {
                member(info, "type") == Some(&string("page"))
                    && member(info, "browserContextId") == Some(&string(context))
            })
            .count()
    }

    /// A command to the browser itself; its result.
    pub fn command(&mut self, method: &str, params: Json) -> Json {
        self.ask(method, params, None)
            .unwrap_or_else(|failure| panic!("{}", failure.message))
    }

    /// A command to the tab; its result.
    pub fn page(&mut self, method: &str, params: Json) -> Json {
        let session = self.session.clone();
        self.ask(method, params, Some(&session))
            .unwrap_or_else(|failure| panic!("{}", failure.message))
    }

    /// A command to the browser, or to the tab of the session; its result.
    fn ask(&mut self, method: &str, params: Json, session: Option<&str>) -> Result<Json, Failure> {
        self.send(&format!("the answer to {method}"), method, params, session)
    }

    /// Sends a command and gives its result; `what` names what the test waits for by it. An Edge that
    /// does not answer within the limit is given to no further test.
    fn send(
        &mut self,
        what: &str,
        method: &str,
        params: Json,
        session: Option<&str>,
    ) -> Result<Json, Failure> {
        self.input.note(method, &params);
        let result = self.exchange(what, method, params, session);
        self.unanswered = result
            .as_ref()
            .is_err_and(|failure| failure.cause == Cause::TimedOut);
        if self.unanswered {
            self.edge.retire();
        }
        result
    }

    /// Sends a command and waits for its answer.
    fn exchange(
        &mut self,
        what: &str,
        method: &str,
        params: Json,
        session: Option<&str>,
    ) -> Result<Json, Failure> {
        let started = Instant::now();
        let id = Json::Number(self.next_id.to_string());
        self.next_id += 1;
        let mut members = vec![
            ("id", id.clone()),
            ("method", string(method)),
            ("params", params),
        ];
        if let Some(session) = session {
            members.push(("sessionId", string(session)));
        }
        if let Err(error) = self.socket.send(&object(members).text()) {
            return Err(Failure {
                message: gave_up(what, started.elapsed(), &self.told(&error)),
                cause: Cause::of(&error),
            });
        }
        loop {
            if session.is_some() {
                self.tab_there(what, started)?;
            }
            let message = self.receive(what, started)?;
            if member(&message, "id") == Some(&id) {
                if let Some(error) = member(&message, "error") {
                    let page_left = member(error, "message") == Some(&string(PAGE_LEFT));
                    return Err(Failure {
                        message: gave_up(what, started.elapsed(), &error.text()),
                        cause: if page_left {
                            Cause::PageLeft
                        } else {
                            Cause::Other
                        },
                    });
                }
                return Ok(member(&message, "result").cloned().unwrap_or(Json::Null));
            }
            self.keep(message);
        }
    }

    /// Ends a wait for the tab, begun at `started`, where the tab is gone.
    fn tab_there(&self, what: &str, started: Instant) -> Result<(), Failure> {
        match &self.tab_gone {
            None => Ok(()),
            Some(gone) => Err(Failure {
                message: gave_up(what, started.elapsed(), gone),
                cause: Cause::TabGone,
            }),
        }
    }

    /// The next message of the browser, for a wait that began at `started`.
    fn receive(&mut self, what: &str, started: Instant) -> Result<Json, Failure> {
        let (error, cause) = match self.socket.receive(started + self.limit) {
            Ok(text) => match Json::parse(&text) {
                Some(message) => return Ok(message),
                None => (format!("no JSON: {text}"), Cause::Other),
            },
            Err(error) => (self.told(&error), Cause::of(&error)),
        };
        let last = self.with_last_event(&error);
        Err(Failure {
            message: gave_up(what, started.elapsed(), &last),
            cause,
        })
    }

    /// This error, and the last event of the tab that no wait has taken.
    fn with_last_event(&self, error: &str) -> String {
        let event = match self.events.last() {
            Some(event) => event.text(),
            None => "none".into(),
        };
        format!("{error}; the last event of the tab: {event}")
    }

    /// The error of the socket, and whether Edge is gone where that broke it.
    fn told(&self, error: &io::Error) -> String {
        if error.kind() != io::ErrorKind::TimedOut && self.edge.gone() {
            format!("{error}; the browser has ended")
        } else {
            error.to_string()
        }
    }

    /// Keeps an event; the answer to a command whose wait gave up is none.
    fn keep(&mut self, message: Json) {
        if let Some(gone) = end_of_tab(&message) {
            // The first one names the cause.
            self.tab_gone.get_or_insert(gone);
        }
        let Some(method) = member(&message, "method") else {
            return;
        };
        let asks = *method == string("Page.javascriptDialogOpening");
        self.events.push(message);
        if asks && self.says_yes {
            self.say_yes();
        }
    }

    /// Waits for an event of the tab and takes it out of `events`.
    pub fn wait_event(&mut self, what: &str, is_it: impl Fn(&Json) -> bool) -> Json {
        self.next_event(what, is_it)
            .unwrap_or_else(|failure| panic!("{}", failure.message))
    }

    fn next_event(&mut self, what: &str, is_it: impl Fn(&Json) -> bool) -> Result<Json, Failure> {
        let started = Instant::now();
        loop {
            if let Some(at) = self.events.iter().position(&is_it) {
                return Ok(self.events.remove(at));
            }
            self.tab_there(what, started)?;
            let message = self.receive(what, started)?;
            self.keep(message);
        }
    }

    /// Evaluates a script in the tab and gives its value, awaited where it is a promise; a thrown
    /// error fails the test with its text. A script without an answer is named, since the page as
    /// well as the helper can be the cause.
    pub fn eval(&mut self, script: &str) -> Json {
        self.try_eval(script)
            .unwrap_or_else(|message| panic!("{message}"))
    }

    /// The value of a script that only reads. Where the page loads itself again before the answer, the
    /// new page is asked.
    pub fn read(&mut self, script: &str) -> Json {
        let started = Instant::now();
        loop {
            match self.evaluate(script, false) {
                Ok(value) => return value,
                Err(failure)
                    if failure.cause == Cause::PageLeft && started.elapsed() < self.limit => {}
                Err(failure) => panic!("{}", failure.message),
            }
        }
    }

    /// As `eval`, but a failure is given as its message, for a caller that must not panic.
    pub fn try_eval(&mut self, script: &str) -> Result<Json, String> {
        self.evaluate(script, false)
            .map_err(|failure| failure.message)
    }

    /// The same with the whole failure; `has_tools` gives the script the functions of the DevTools'
    /// command line, such as `getEventListeners`.
    pub fn evaluate(&mut self, script: &str, has_tools: bool) -> Result<Json, Failure> {
        let session = self.session.clone();
        let what = format!("the answer to the script `{script}`");
        let params = object(vec![
            ("expression", string(script)),
            ("awaitPromise", Json::Bool(true)),
            ("returnByValue", Json::Bool(true)),
            ("userGesture", Json::Bool(true)),
            ("includeCommandLineAPI", Json::Bool(has_tools)),
        ]);
        let result = self.send(&what, "Runtime.evaluate", params, Some(&session))?;
        if let Some(thrown) = member(&result, "exceptionDetails") {
            return Err(Failure {
                message: format!("the script throws: {}\n{script}", thrown.text()),
                cause: Cause::Other,
            });
        }
        Ok(member(&result, "result")
            .and_then(|value| member(value, "value"))
            .cloned()
            .unwrap_or(Json::Null))
    }
}

/// The size of a tab, in CSS pixels, as a command takes it.
fn metrics(width: u32, height: u32) -> Json {
    let number = |n: u32| Json::Number(n.to_string());
    object(vec![
        ("width", number(width)),
        ("height", number(height)),
        ("deviceScaleFactor", number(1)),
        ("mobile", Json::Bool(false)),
    ])
}

/// A text the browser's answer must hold.
fn text_of(answer: &Json, name: &str) -> String {
    match member(answer, name) {
        Some(Json::String(text)) => text.clone(),
        _ => panic!("{HELPER} no {name} in the answer {}", answer.text()),
    }
}

/// A Job Object that ends every process in it when its last handle closes: when it is dropped, or
/// when the test process ends, however it ends.
struct Job {
    handle: HANDLE,
    /// The browser's first process, which starts all the others.
    first: Option<Child>,
}

#[allow(
    unsafe_code,
    reason = "a raw handle is neither Send nor Sync by itself"
)]
// SAFETY: a handle of the kernel serves any thread, and the other field is Send.
unsafe impl Send for Job {}
#[allow(
    unsafe_code,
    reason = "a raw handle is neither Send nor Sync by itself"
)]
// SAFETY: a handle of the kernel serves several threads at once, and the other field is Sync.
unsafe impl Sync for Job {}

impl Job {
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    fn new() -> Self {
        // SAFETY: plain calls of the Win32 API with valid arguments; the handle is owned here.
        unsafe {
            let handle = CreateJobObjectW(ptr::null(), ptr::null());
            if handle.is_null() {
                os_failure("a Job Object");
            }
            let job = Job {
                handle,
                first: None,
            };
            job.limit(None);
            job
        }
    }

    /// Ends its processes with the job, and lets them run on these processors alone where some are
    /// given.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    fn limit(&self, processors: Option<usize>) {
        // SAFETY: the limits are of the type and size told, and the handle is open.
        unsafe {
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
            let basic = &mut limits.BasicLimitInformation;
            basic.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if let Some(processors) = processors {
                basic.LimitFlags |= JOB_OBJECT_LIMIT_AFFINITY;
                basic.Affinity = processors;
            }
            let set = SetInformationJobObject(
                self.handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                mem::size_of_val(&limits) as u32,
            );
            if set == 0 {
                os_failure("the limits of a Job Object");
            }
        }
    }

    /// Whether the process belongs to the job, also while it ends.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    fn holds(&self, process: u32) -> bool {
        // SAFETY: plain calls of the Win32 API; the handle opened here is closed here.
        unsafe {
            let opened = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
            if opened.is_null() {
                return false;
            }
            let mut held = 0;
            let told = IsProcessInJob(opened, self.handle, &mut held) != 0;
            CloseHandle(opened);
            told && held != 0
        }
    }

    /// Gives each thread of the job this priority within the class of its process.
    fn prioritize(&self, priority: i32) -> io::Result<()> {
        prioritize(|process| self.holds(process), priority)
    }

    /// Starts the command suspended, puts it in the job and lets it run: every process it starts
    /// is in the job from its start.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    fn spawn(&mut self, command: &mut Command) -> &mut Child {
        let mut child = command
            .creation_flags(CREATE_SUSPENDED)
            .spawn()
            .unwrap_or_else(|error| panic!("{HELPER} the browser's start: {error}"));
        // SAFETY: both handles are open for the call.
        let assigned = unsafe { AssignProcessToJobObject(self.handle, child.as_raw_handle()) };
        if assigned == 0 {
            let error = io::Error::last_os_error();
            let _ = child.kill();
            panic!("{HELPER} the browser is not put in its Job Object: {error}");
        }
        let first = self.first.insert(child);
        resume(first.id());
        first
    }

    /// Ends every process in the job and waits until the job counts none. It counts a process no
    /// more as soon as its end begins, before it has ended and let go its files: who removes its
    /// folder tries again until then. A thread needs the processor to end, and one of a low priority
    /// gets none while the PC is busy, for minutes: so each gets the normal one of its class.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    fn end(&self, limit: Duration) -> Result<(), String> {
        let what = "the end of the browser's processes";
        // SAFETY: the handle is open as long as the job is.
        if unsafe { TerminateJobObject(self.handle, 1) } == 0 {
            let error = io::Error::last_os_error();
            return Err(format!("{HELPER} {what}: {error}"));
        }
        self.prioritize(THREAD_PRIORITY_NORMAL)
            .map_err(|error| format!("{HELPER} {what}, their priority: {error}"))?;
        wait_until(what, limit, Duration::from_millis(50), || {
            // SAFETY: the information is written into a value of its own type and size.
            let (read, information) = unsafe {
                let mut information: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = mem::zeroed();
                let read = QueryInformationJobObject(
                    self.handle,
                    JobObjectBasicAccountingInformation,
                    (&mut information as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                    mem::size_of_val(&information) as u32,
                    ptr::null_mut(),
                );
                (read, information)
            };
            if read == 0 {
                let error = io::Error::last_os_error();
                return Err(Missing::Ever(format!("the job's count: {error}")));
            }
            match information.ActiveProcesses {
                0 => Ok(()),
                counted => Err(Missing::Yet(format!("the job counts {counted}"))),
            }
        })
        .map_err(|message| format!("{message}; {}", self.told()))
    }

    /// The processes the job counts now.
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    fn told(&self) -> String {
        /// JOBOBJECT_BASIC_PROCESS_ID_LIST with room for more than a browser has.
        #[repr(C)]
        struct Counted {
            assigned: u32,
            listed: u32,
            processes: [usize; 256],
        }
        let mut counted = Counted {
            assigned: 0,
            listed: 0,
            processes: [0; 256],
        };
        // SAFETY: the handle is open as long as the job is, and the list is written into a value of
        // its form, whose size is given.
        let read = unsafe {
            QueryInformationJobObject(
                self.handle,
                JobObjectBasicProcessIdList,
                (&mut counted as *mut Counted).cast(),
                mem::size_of_val(&counted) as u32,
                ptr::null_mut(),
            )
        };
        if read == 0 {
            return format!("the job's processes: {}", io::Error::last_os_error());
        }
        let processes: Vec<u32> = counted
            .processes
            .iter()
            .take(counted.listed as usize)
            .map(|&process| process as u32)
            .collect();
        format!("in the job now: [{}]", told_of(&processes))
    }
}

/// Ends the browser, also while a test unwinds.
impl Drop for Job {
    #[allow(
        unsafe_code,
        reason = "std has nothing for the job, the threads and other processes"
    )]
    fn drop(&mut self) {
        report(self.end(HANGS));
        // SAFETY: the handle is owned here and closed once.
        unsafe { CloseHandle(self.handle) };
    }
}

/// Ends a process of the browser with the exit code 0. Windows refuses it for one that is ending
/// already, which is no failure.
#[allow(
    unsafe_code,
    reason = "std has nothing for the job, the threads and other processes"
)]
pub fn exit(process: u32) {
    // SAFETY: plain calls of the Win32 API; the handle opened here is closed here.
    unsafe {
        let opened = OpenProcess(PROCESS_TERMINATE, 0, process);
        if !opened.is_null() {
            TerminateProcess(opened, 0);
            CloseHandle(opened);
        }
    }
}

/// Lets the threads of a process started suspended run.
#[allow(
    unsafe_code,
    reason = "std has nothing for the job, the threads and other processes"
)]
fn resume(process: u32) {
    // SAFETY: the handle is one of a thread, open for the call.
    change_threads(process, |thread| unsafe { ResumeThread(thread) });
}

/// Calls `change` with each thread of the process; it gives u32::MAX where Windows refuses it.
fn change_threads(process: u32, change: impl Fn(HANDLE) -> u32) {
    let changed = each_thread(
        |other| other == process,
        THREAD_SUSPEND_RESUME,
        |thread| change(thread) != u32::MAX,
    )
    .unwrap_or_else(|error| panic!("{HELPER} the threads of the PC: {error}"));
    assert!(changed > 0, "{HELPER} no thread of the browser is found");
}

/// Gives each thread of these processes this priority within the class of its process, also while the
/// process ends. One that has ended meanwhile takes none.
#[allow(
    unsafe_code,
    reason = "std has nothing for the job, the threads and other processes"
)]
pub fn prioritize(is_meant: impl Fn(u32) -> bool, priority: i32) -> io::Result<()> {
    each_thread(is_meant, THREAD_SET_LIMITED_INFORMATION, |thread| {
        // SAFETY: the handle is one of a thread, open for the call.
        unsafe { SetThreadPriority(thread, priority) != 0 }
    })
    .map(|_| ())
}

/// Calls `change` with each thread of the processes meant, opened for this access, and gives how many
/// times it told true.
#[allow(
    unsafe_code,
    reason = "std has nothing for the job, the threads and other processes"
)]
fn each_thread(
    is_meant: impl Fn(u32) -> bool,
    access: u32,
    mut change: impl FnMut(HANDLE) -> bool,
) -> io::Result<usize> {
    let mut changed = 0;
    // The last process asked: a list of threads names it once for each of its own.
    let mut asked = None;
    // SAFETY: plain calls of the Win32 API; each handle opened here is closed here.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut entry: THREADENTRY32 = mem::zeroed();
        entry.dwSize = mem::size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snapshot, &mut entry) != 0;
        while more {
            let process = entry.th32OwnerProcessID;
            let meant = match asked {
                Some((last, meant)) if last == process => meant,
                _ => is_meant(process),
            };
            asked = Some((process, meant));
            if meant {
                let thread = OpenThread(access, 0, entry.th32ThreadID);
                if !thread.is_null() {
                    changed += usize::from(change(thread));
                    CloseHandle(thread);
                }
            }
            more = Thread32Next(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    Ok(changed)
}

/// The port and the path of the browser's DevTools socket, once it has written them.
fn active_port(profile: &Path, child: &mut Child) -> (u16, String) {
    let file = profile.join("DevToolsActivePort");
    let what = "the browser's DevTools port";
    wait_until(what, HANGS, Duration::from_millis(50), || {
        let seen = match fs::read_to_string(&file) {
            Ok(text) => {
                let mut lines = text.lines().map(str::trim);
                if let (Some(Ok(port)), Some(path)) = (lines.next().map(str::parse), lines.next()) {
                    return Ok((port, path.to_owned()));
                }
                format!("its file holds {text:?}")
            }
            Err(error) => format!("its file: {error}"),
        };
        Err(match child.try_wait() {
            Ok(Some(status)) => Missing::Ever(format!("{seen}; the browser has ended, {status}")),
            _ => Missing::Yet(seen),
        })
    })
    .unwrap_or_else(|message| panic!("{message}"))
}
