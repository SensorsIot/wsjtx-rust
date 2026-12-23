//! The PC's Edge without a window, worked over its DevTools protocol: one browser for each test,
//! reached by a WebSocket client of RFC 6455 written here, since the crate has no client of its own.
//!
//! The browser is found at WSJT_RUST_BROWSER, else where Edge stands on Windows. It keeps its
//! profile in a directory of the test's own, and its temporary files in a folder of that directory;
//! both go with the test. It runs in a Job Object that ends it with the test, also where the test
//! fails or panics, and with the test process, also where that ends without unwinding (a time
//! limit, a kill).
//!
//! At most AT_ONCE browsers run in the test process at once: a test waits for its turn before it
//! starts its browser, and gives the turn back once every process of its browser has ended and its
//! directory is gone.
//!
//! Each wait ends on the condition it waits for; its limit is a last resort. A failure that is not
//! the page's begins with HELPER.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{env, fs, mem, ptr, thread};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next,
    PROCESSENTRY32W, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{
    OpenThread, ResumeThread, CREATE_SUSPENDED, THREAD_SUSPEND_RESUME,
};
use wsjt_rust_settings::Json;

/// How long a test waits for the browser before it gives up: a guard against a hang, no promise,
/// and long enough for a busy PC.
pub const HANGS: Duration = Duration::from_secs(120);

/// How long a test waits for its turn while no other gives one back: longer than one test, with
/// the last resorts of its own waits, holds a turn.
const NO_TURN: Duration = Duration::from_secs(900);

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
/// error output itself, which a passing test shows too.
fn report(cleaned: Result<(), String>) {
    if let Err(message) = cleaned {
        let _ = writeln!(io::stderr(), "{message}");
    }
}

/// The places Edge stands on Windows.
const EDGE: [&str; 2] = [
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
];

/// The most browsers of tests that run at once in one test process, whatever its threads: each is
/// a dozen processes and some hundred MB.
pub const AT_ONCE: usize = 4;

/// The turns of this process.
struct Turns {
    /// The browsers that hold one.
    held: usize,
    /// How many were given back so far.
    given_back: u64,
}

/// The turns, and the signal that one was given back.
static TURNS: Mutex<Turns> = Mutex::new(Turns {
    held: 0,
    given_back: 0,
});
static FREED: Condvar = Condvar::new();

/// One of the AT_ONCE turns, given back when it is dropped.
struct Turn;

impl Turn {
    /// Waits until fewer than AT_ONCE browsers hold a turn, and takes one. Many tests may wait for
    /// few turns, so the wait gives up only where none is given back for NO_TURN.
    fn take() -> Self {
        let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
        while turns.held >= AT_ONCE {
            let seen = turns.given_back;
            let (now, waited) = FREED
                .wait_timeout(turns, NO_TURN)
                .unwrap_or_else(PoisonError::into_inner);
            turns = now;
            if waited.timed_out() && turns.given_back == seen && turns.held >= AT_ONCE {
                let last = format!("{} browsers hold a turn", turns.held);
                drop(turns);
                panic!("{}", gave_up("a turn for a browser", NO_TURN, &last));
            }
        }
        turns.held += 1;
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
        turns.held -= 1;
        turns.given_back += 1;
        FREED.notify_one();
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

/// A directory of the test's own, removed when it is dropped.
pub struct OwnDirectory(pub PathBuf);

impl OwnDirectory {
    pub fn new(name: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let count = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "wsjt-rust-ui-{name}-{}-{count}",
            std::process::id()
        ));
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

/// The browser, with one tab attached.
pub struct Browser {
    socket: Socket,
    session: String,
    next_id: u64,
    /// How long each wait for the browser lasts at the most: HANGS, unless a test sets it.
    pub limit: Duration,
    /// The events of the tab that no wait has taken, oldest first.
    pub events: Vec<Json>,
    /// Dropped before the profile: every process of the browser has ended before its directory goes.
    _job: Job,
    _profile: OwnDirectory,
    /// Dropped last: the turn is given back once the browser and its directory are gone.
    _turn: Turn,
}

/// A page the tab was sent to: its address and the browser's name of this one load.
pub struct Load {
    url: String,
    loader: String,
}

impl Browser {
    /// Starts the browser without a window, once fewer than AT_ONCE browsers run in this process,
    /// and opens one tab of this size at `url`; the page there has loaded.
    pub fn start(url: &str, width: u32, height: u32) -> Self {
        let mut browser = Browser::blank(width, height);
        let load = browser.navigate(url);
        browser.wait_loaded(&load);
        browser
    }

    /// The browser with its one tab still at `about:blank`, whose own load event may still come.
    pub fn blank(width: u32, height: u32) -> Self {
        // Dropped in the opposite order where the start fails: the job, the directory, the turn.
        let turn = Turn::take();
        let profile = OwnDirectory::new("browser");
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
                &format!("--window-size={width},{height}"),
                &format!("--user-data-dir={}", profile.0.display()),
                "about:blank",
            ])
            .env("TEMP", &temporary)
            .env("TMP", &temporary)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let started = job.spawn(&mut command);
        let (port, path) = active_port(&profile.0, &mut started.child);
        let socket = Socket::connect(port, &path)
            .unwrap_or_else(|error| panic!("{HELPER} the browser's DevTools socket: {error}"));
        let mut browser = Browser {
            socket,
            session: String::new(),
            next_id: 1,
            limit: HANGS,
            events: Vec::new(),
            _job: job,
            _profile: profile,
            _turn: turn,
        };
        let target = browser.command(
            "Target.createTarget",
            object(vec![("url", string("about:blank"))]),
        );
        let target = Json::String(text_of(&target, "targetId"));
        let attached = browser.command(
            "Target.attachToTarget",
            object(vec![("targetId", target), ("flatten", Json::Bool(true))]),
        );
        browser.session = text_of(&attached, "sessionId");
        for domain in ["Page.enable", "Runtime.enable"] {
            browser.page(domain, object(vec![]));
        }
        browser.page(
            "Page.setLifecycleEventsEnabled",
            object(vec![("enabled", Json::Bool(true))]),
        );
        browser.size(width, height);
        browser
    }

    /// Sends the tab to `url`. A browser that cannot go there fails the test at once with its reason.
    pub fn navigate(&mut self, url: &str) -> Load {
        let started = Instant::now();
        let what = format!("the page {url}");
        let session = self.session.clone();
        let params = object(vec![("url", string(url))]);
        let answer = self
            .send(&what, "Page.navigate", params, Some(&session))
            .unwrap_or_else(|message| panic!("{message}"));
        if let Some(Json::String(reason)) = member(&answer, "errorText") {
            panic!("{}", gave_up(&what, started.elapsed(), reason));
        }
        Load {
            url: url.to_owned(),
            loader: text_of(&answer, "loaderId"),
        }
    }

    /// Waits until this load is done. The load event of another document, such as the tab's first
    /// `about:blank`, does not end the wait.
    pub fn wait_loaded(&mut self, load: &Load) {
        self.wait_event(&format!("the load of {}", load.url), |event| {
            let Some(params) = member(event, "params") else {
                return false;
            };
            member(event, "method") == Some(&string("Page.lifecycleEvent"))
                && member(params, "name") == Some(&string("load"))
                && member(params, "loaderId") == Some(&string(&load.loader))
        });
    }

    /// The directory of the browser's profile, which every process of the browser names.
    pub fn profile(&self) -> &Path {
        &self._profile.0
    }

    /// Sets the size of the tab's window, in CSS pixels.
    pub fn size(&mut self, width: u32, height: u32) {
        let number = |n: u32| Json::Number(n.to_string());
        self.page(
            "Emulation.setDeviceMetricsOverride",
            object(vec![
                ("width", number(width)),
                ("height", number(height)),
                ("deviceScaleFactor", number(1)),
                ("mobile", Json::Bool(false)),
            ]),
        );
    }

    /// A command to the browser itself; its result.
    pub fn command(&mut self, method: &str, params: Json) -> Json {
        self.send(&format!("the answer to {method}"), method, params, None)
            .unwrap_or_else(|message| panic!("{message}"))
    }

    /// A command to the tab; its result.
    pub fn page(&mut self, method: &str, params: Json) -> Json {
        let session = self.session.clone();
        let what = format!("the answer to {method}");
        self.send(&what, method, params, Some(&session))
            .unwrap_or_else(|message| panic!("{message}"))
    }

    /// Sends a command and gives its result, else the message of the failure; `what` names what the
    /// test waits for by it.
    fn send(
        &mut self,
        what: &str,
        method: &str,
        params: Json,
        session: Option<&str>,
    ) -> Result<Json, String> {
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
            return Err(gave_up(what, started.elapsed(), &error.to_string()));
        }
        loop {
            let message = self.receive(what, started)?;
            if member(&message, "id") == Some(&id) {
                if let Some(error) = member(&message, "error") {
                    return Err(gave_up(what, started.elapsed(), &error.text()));
                }
                return Ok(member(&message, "result").cloned().unwrap_or(Json::Null));
            }
            self.keep(message);
        }
    }

    /// The next message of the browser, for a wait that began at `started`.
    fn receive(&mut self, what: &str, started: Instant) -> Result<Json, String> {
        let error = match self.socket.receive(started + self.limit) {
            Ok(text) => match Json::parse(&text) {
                Some(message) => return Ok(message),
                None => format!("no JSON: {text}"),
            },
            Err(error) => error.to_string(),
        };
        let event = match self.events.last() {
            Some(event) => event.text(),
            None => "none".into(),
        };
        let last = format!("{error}; the last event of the tab: {event}");
        Err(gave_up(what, started.elapsed(), &last))
    }

    /// Keeps an event; the answer to a command whose wait gave up is none.
    fn keep(&mut self, message: Json) {
        if member(&message, "method").is_some() {
            self.events.push(message);
        }
    }

    /// Waits for an event of the tab and takes it out of `events`.
    pub fn wait_event(&mut self, what: &str, is_it: impl Fn(&Json) -> bool) -> Json {
        let started = Instant::now();
        loop {
            if let Some(at) = self.events.iter().position(&is_it) {
                return self.events.remove(at);
            }
            let message = self
                .receive(what, started)
                .unwrap_or_else(|message| panic!("{message}"));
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

    /// The same, but a failure is given as its message, for a caller that must not panic.
    pub fn try_eval(&mut self, script: &str) -> Result<Json, String> {
        let session = self.session.clone();
        let what = format!("the answer to the script `{script}`");
        let params = object(vec![
            ("expression", string(script)),
            ("awaitPromise", Json::Bool(true)),
            ("returnByValue", Json::Bool(true)),
            ("userGesture", Json::Bool(true)),
        ]);
        let result = self.send(&what, "Runtime.evaluate", params, Some(&session))?;
        if let Some(thrown) = member(&result, "exceptionDetails") {
            return Err(format!("the script throws: {}\n{script}", thrown.text()));
        }
        Ok(member(&result, "result")
            .and_then(|value| member(value, "value"))
            .cloned()
            .unwrap_or(Json::Null))
    }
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
    started: Option<Started>,
}

/// The browser's first process, which starts all the others.
struct Started {
    /// Kept until all have ended: so long Windows gives its number to no other process.
    child: Child,
    /// The processes that name this number as their parent's from an earlier process that had it.
    strangers: Vec<u32>,
}

impl Started {
    /// How many processes of the browser still have a thread.
    fn running(&self) -> io::Result<usize> {
        let first = self.child.id();
        let is_ours =
            |p: &&Process| p.id == first || (p.parent == first && !self.strangers.contains(&p.id));
        let listed = processes()?;
        Ok(listed
            .iter()
            .filter(is_ours)
            .filter(|p| p.threads > 0)
            .count())
    }
}

// A handle of the kernel serves any thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    fn new() -> Self {
        // SAFETY: plain calls of the Win32 API with valid arguments; the handle is owned here.
        unsafe {
            let handle = CreateJobObjectW(ptr::null(), ptr::null());
            if handle.is_null() {
                os_failure("a Job Object");
            }
            let job = Job {
                handle,
                started: None,
            };
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(
                job.handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                mem::size_of_val(&limits) as u32,
            );
            if set == 0 {
                os_failure("a Job Object that ends its processes when closed");
            }
            job
        }
    }

    /// Starts the command suspended, puts it in the job and lets it run: every process it starts
    /// is in the job from its start.
    fn spawn(&mut self, command: &mut Command) -> &mut Started {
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
        // It is suspended and has started none yet.
        let strangers = processes()
            .unwrap_or_else(|error| panic!("{HELPER} the processes of the PC: {error}"))
            .iter()
            .filter(|p| p.parent == child.id())
            .map(|p| p.id)
            .collect();
        let started = self.started.insert(Started { child, strangers });
        resume(started.child.id());
        started
    }

    /// Ends every process in the job and waits until none is left. The job counts a process no
    /// more as soon as its end begins, on a busy PC many seconds before it has ended, so the list
    /// of the PC's processes decides.
    fn end(&self, limit: Duration) -> Result<(), String> {
        let what = "the end of the browser's processes";
        // SAFETY: the handle is open as long as the job is.
        if unsafe { TerminateJobObject(self.handle, 1) } == 0 {
            let error = io::Error::last_os_error();
            return Err(format!("{HELPER} {what}: {error}"));
        }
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
            let running = match self.started.as_ref().map_or(Ok(0), Started::running) {
                Ok(running) => running,
                Err(error) => {
                    return Err(Missing::Yet(format!("the processes of the PC: {error}")))
                }
            };
            match information.ActiveProcesses {
                0 if running == 0 => Ok(()),
                counted => Err(Missing::Yet(format!(
                    "the job counts {counted}, the PC lists {running}"
                ))),
            }
        })
    }
}

/// Ends the browser with the test, also while the test unwinds.
impl Drop for Job {
    fn drop(&mut self) {
        report(self.end(HANGS));
        // SAFETY: the handle is owned here and closed once.
        unsafe { CloseHandle(self.handle) };
    }
}

/// A process of the PC.
struct Process {
    id: u32,
    parent: u32,
    threads: u32,
}

/// The processes of the PC now.
fn processes() -> io::Result<Vec<Process>> {
    let mut listed = Vec::new();
    // SAFETY: plain calls of the Win32 API; the handle opened here is closed here.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut entry: PROCESSENTRY32W = mem::zeroed();
        entry.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        if !more {
            let error = io::Error::last_os_error();
            CloseHandle(snapshot);
            return Err(error);
        }
        while more {
            listed.push(Process {
                id: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                threads: entry.cntThreads,
            });
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    Ok(listed)
}

/// Lets the threads of a process started suspended run.
fn resume(process: u32) {
    let mut resumed = 0;
    // SAFETY: plain calls of the Win32 API; each handle opened here is closed here.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            os_failure("the threads of the PC");
        }
        let mut entry: THREADENTRY32 = mem::zeroed();
        entry.dwSize = mem::size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snapshot, &mut entry) != 0;
        while more {
            if entry.th32OwnerProcessID == process {
                let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                if !thread.is_null() {
                    if ResumeThread(thread) != u32::MAX {
                        resumed += 1;
                    }
                    CloseHandle(thread);
                }
            }
            more = Thread32Next(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    assert!(resumed > 0, "{HELPER} no thread of the browser runs");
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
        Err(Missing::Yet(match child.try_wait() {
            Ok(Some(status)) => format!("{seen}; the browser has ended, {status}"),
            _ => seen,
        }))
    })
    .unwrap_or_else(|message| panic!("{message}"))
}
