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
//! starts its browser, and gives the turn back once every process of its browser has ended.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{env, fs, mem, ptr, thread};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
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

/// How long a test waits for the browser before it gives up: a guard against a hang, no promise.
pub const HANGS: Duration = Duration::from_secs(20);

/// The places Edge stands on Windows.
const EDGE: [&str; 2] = [
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
];

/// The most browsers of tests that run at once in one test process, whatever its threads: each is
/// a dozen processes and some hundred MB.
pub const AT_ONCE: usize = 4;

/// The browsers of this process that hold a turn, and the signal that one gave its turn back.
static RUNNING: Mutex<usize> = Mutex::new(0);
static FREED: Condvar = Condvar::new();

/// One of the AT_ONCE turns, given back when it is dropped.
struct Turn;

impl Turn {
    /// Waits until fewer than AT_ONCE browsers hold a turn, and takes one.
    fn take() -> Self {
        let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        while *running >= AT_ONCE {
            running = FREED.wait(running).unwrap_or_else(PoisonError::into_inner);
        }
        *running += 1;
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        *running -= 1;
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
        .expect("Edge, or the browser WSJT_RUST_BROWSER names, on this PC")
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
        fs::create_dir_all(&path).expect("a directory of the test's own");
        OwnDirectory(path)
    }
}

impl Drop for OwnDirectory {
    fn drop(&mut self) {
        for _ in 0..20 {
            if fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// One WebSocket of RFC 6455, as a client: text frames out, masked; frames in.
pub struct Socket {
    stream: TcpStream,
}

impl Socket {
    /// Opens the socket at `ws://host:port/path`.
    pub fn connect(port: u16, path: &str) -> Self {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the browser's port");
        stream.set_read_timeout(Some(HANGS)).expect("a read limit");
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
             Sec-WebSocket-Version: 13\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).expect("the opening");
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            stream
                .read_exact(&mut byte)
                .expect("the answer to the opening");
            head.push(byte[0]);
        }
        let head = String::from_utf8_lossy(&head);
        assert!(head.starts_with("HTTP/1.1 101"), "the socket opens: {head}");
        Socket { stream }
    }

    /// Sends one text message.
    pub fn send(&mut self, text: &str) {
        self.try_send(text).expect("a message to the browser");
    }

    /// Sends one text message; a browser that has gone is no failure here.
    fn try_send(&mut self, text: &str) -> std::io::Result<()> {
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

    /// The next text message; a ping is answered on the way.
    pub fn receive(&mut self) -> String {
        let mut message = Vec::new();
        loop {
            let mut head = [0u8; 2];
            self.stream
                .read_exact(&mut head)
                .expect("a frame of the browser");
            let opcode = head[0] & 0x0f;
            let mut length = u64::from(head[1] & 0x7f);
            if length == 126 {
                let mut bytes = [0u8; 2];
                self.stream.read_exact(&mut bytes).expect("its length");
                length = u64::from(u16::from_be_bytes(bytes));
            } else if length == 127 {
                let mut bytes = [0u8; 8];
                self.stream.read_exact(&mut bytes).expect("its length");
                length = u64::from_be_bytes(bytes);
            }
            let mut payload = vec![0u8; length as usize];
            self.stream.read_exact(&mut payload).expect("its payload");
            match opcode {
                0x9 => {
                    let mut pong = vec![0x8a, 0x80 | payload.len() as u8, 0, 0, 0, 0];
                    pong.extend_from_slice(&payload);
                    self.stream.write_all(&pong).expect("a pong");
                }
                0x8 => panic!("the browser closed its socket"),
                0x0..=0x2 => {
                    message.extend_from_slice(&payload);
                    if head[0] & 0x80 != 0 {
                        return String::from_utf8(message).expect("a text message");
                    }
                }
                _ => {}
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
    child: Child,
    socket: Socket,
    session: String,
    next_id: u64,
    /// The events of the tab that came while a command waited, oldest first.
    pub events: Vec<Json>,
    /// Dropped before the profile: every process of the browser has ended before its directory goes.
    _job: Job,
    _profile: OwnDirectory,
    /// Dropped last: the turn is given back once the browser and its directory are gone.
    _turn: Turn,
}

impl Browser {
    /// Starts the browser without a window and opens one tab at `url`, in a window of this size,
    /// once fewer than AT_ONCE browsers run in this process.
    pub fn start(url: &str, width: u32, height: u32) -> Self {
        // Dropped in the opposite order where the start fails: the job, the directory, the turn.
        let turn = Turn::take();
        let profile = OwnDirectory::new("browser");
        // The browser's temporary folders (msedge_url_fetcher*, scoped_dir*, ...) go with its profile.
        let temporary = profile.0.join("Temp");
        fs::create_dir_all(&temporary).expect("the browser's temporary folder");
        let job = Job::new();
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
        let child = job.spawn(&mut command);
        let (port, path) = active_port(&profile.0);
        let mut browser = Browser {
            child,
            socket: Socket::connect(port, &path),
            session: String::new(),
            next_id: 1,
            events: Vec::new(),
            _job: job,
            _profile: profile,
            _turn: turn,
        };
        let target = browser.command(
            "Target.createTarget",
            object(vec![("url", string("about:blank"))]),
        );
        let target = member(&target, "targetId").cloned().expect("a tab");
        let attached = browser.command(
            "Target.attachToTarget",
            object(vec![("targetId", target), ("flatten", Json::Bool(true))]),
        );
        let Some(Json::String(session)) = member(&attached, "sessionId") else {
            panic!("a session of the tab");
        };
        browser.session = session.clone();
        for domain in ["Page.enable", "Runtime.enable"] {
            browser.page(domain, object(vec![]));
        }
        browser.size(width, height);
        browser.page("Page.navigate", object(vec![("url", string(url))]));
        browser.wait_event("Page.loadEventFired");
        browser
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
        self.send(method, params, None)
    }

    /// A command to the tab; its result.
    pub fn page(&mut self, method: &str, params: Json) -> Json {
        let session = self.session.clone();
        self.send(method, params, Some(&session))
    }

    fn send(&mut self, method: &str, params: Json, session: Option<&str>) -> Json {
        let id = self.next_id;
        self.next_id += 1;
        let mut members = vec![
            ("id", Json::Number(id.to_string())),
            ("method", string(method)),
            ("params", params),
        ];
        if let Some(session) = session {
            members.push(("sessionId", string(session)));
        }
        self.socket.send(&object(members).text());
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < HANGS, "{method} is answered");
            let message = Json::parse(&self.socket.receive()).expect("JSON from the browser");
            if member(&message, "id") == Some(&Json::Number(id.to_string())) {
                if let Some(error) = member(&message, "error") {
                    panic!("{method} fails: {}", error.text());
                }
                return member(&message, "result").cloned().unwrap_or(Json::Null);
            }
            if member(&message, "method").is_some() {
                self.events.push(message);
            }
        }
    }

    /// Waits for an event of the tab by its method, taking it out of `events`.
    pub fn wait_event(&mut self, method: &str) -> Json {
        let started = Instant::now();
        loop {
            let at = self
                .events
                .iter()
                .position(|event| member(event, "method") == Some(&string(method)));
            if let Some(at) = at {
                let event = self.events.remove(at);
                return member(&event, "params").cloned().unwrap_or(Json::Null);
            }
            assert!(started.elapsed() < HANGS, "the event {method}");
            let message = Json::parse(&self.socket.receive()).expect("JSON from the browser");
            if member(&message, "method").is_some() {
                self.events.push(message);
            }
        }
    }

    /// Evaluates a script in the tab and gives its value, awaited where it is a promise; a thrown
    /// error fails the test with its text.
    pub fn eval(&mut self, script: &str) -> Json {
        let result = self.page(
            "Runtime.evaluate",
            object(vec![
                ("expression", string(script)),
                ("awaitPromise", Json::Bool(true)),
                ("returnByValue", Json::Bool(true)),
                ("userGesture", Json::Bool(true)),
            ]),
        );
        if let Some(thrown) = member(&result, "exceptionDetails") {
            panic!("the script throws: {}\n{script}", thrown.text());
        }
        let value = member(&result, "result").expect("a result");
        member(value, "value").cloned().unwrap_or(Json::Null)
    }
}

/// Never panics, also not while the test unwinds: the browser closes, else it is killed; what is
/// left of it the job ends when it is dropped.
impl Drop for Browser {
    fn drop(&mut self) {
        let id = self.next_id;
        let close = object(vec![
            ("id", Json::Number(id.to_string())),
            ("method", string("Browser.close")),
            ("params", object(vec![])),
        ]);
        if self.socket.try_send(&close.text()).is_ok() {
            for _ in 0..30 {
                if let Ok(Some(_)) = self.child.try_wait() {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A Job Object that ends every process in it when its last handle closes: when it is dropped, or
/// when the test process ends, however it ends.
struct Job(HANDLE);

// A handle of the kernel serves any thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    fn new() -> Self {
        // SAFETY: plain calls of the Win32 API with valid arguments; the handle is owned here.
        unsafe {
            let handle = CreateJobObjectW(ptr::null(), ptr::null());
            assert!(!handle.is_null(), "a Job Object");
            let job = Job(handle);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                mem::size_of_val(&limits) as u32,
            );
            assert!(set != 0, "the Job Object ends its processes when closed");
            job
        }
    }

    /// Starts the command suspended, puts it in the job and lets it run: every process it starts
    /// is in the job from its start.
    fn spawn(&self, command: &mut Command) -> Child {
        let mut child = command
            .creation_flags(CREATE_SUSPENDED)
            .spawn()
            .expect("the browser starts");
        // SAFETY: both handles are open for the call.
        let assigned = unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) };
        if assigned == 0 {
            let _ = child.kill();
            panic!("the browser is put in its Job Object");
        }
        resume(child.id());
        child
    }
}

/// Ends every process in the job and waits, up to HANGS, until none is left.
impl Drop for Job {
    fn drop(&mut self) {
        let started = Instant::now();
        // SAFETY: the handle is owned here and closed once; the information is written into a
        // value of its own type and size.
        unsafe {
            TerminateJobObject(self.0, 1);
            loop {
                let mut information: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = mem::zeroed();
                let read = QueryInformationJobObject(
                    self.0,
                    JobObjectBasicAccountingInformation,
                    (&mut information as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                    mem::size_of_val(&information) as u32,
                    ptr::null_mut(),
                );
                if read == 0 || information.ActiveProcesses == 0 || started.elapsed() > HANGS {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
            CloseHandle(self.0);
        }
    }
}

/// Lets the threads of a process started suspended run.
fn resume(process: u32) {
    let mut resumed = 0;
    // SAFETY: plain calls of the Win32 API; each handle opened here is closed here.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        assert!(snapshot != INVALID_HANDLE_VALUE, "the threads of the PC");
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
    assert!(resumed > 0, "the browser runs");
}

/// The port and the path of the browser's DevTools socket, once it has written them.
fn active_port(profile: &Path) -> (u16, String) {
    let file = profile.join("DevToolsActivePort");
    let started = Instant::now();
    loop {
        if let Ok(opened) = fs::File::open(&file) {
            let lines: Vec<String> = BufReader::new(opened)
                .lines()
                .map_while(Result::ok)
                .collect();
            if lines.len() >= 2 {
                return (
                    lines[0].trim().parse().expect("a port"),
                    lines[1].trim().to_owned(),
                );
            }
        }
        assert!(
            started.elapsed() < HANGS,
            "the browser opens its DevTools port"
        );
        thread::sleep(Duration::from_millis(50));
    }
}
