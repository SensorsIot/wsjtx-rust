//! What the shack and the operator link need of the PC, as the product fills it.

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::null;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use windows_sys::core::{GUID, PWSTR};
use windows_sys::w;
use windows_sys::Win32::Foundation::{
    SetHandleInformation, ERROR_SHARING_VIOLATION, GENERIC_WRITE, HANDLE_FLAG_INHERIT, HWND,
    LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_DELETE, FILE_SHARE_READ,
};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Shutdown::ShutdownBlockReasonCreate;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_ProgramData, SHGetKnownFolderPath, ShellExecuteExW,
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostMessageW,
    PostQuitMessage, RegisterClassW, MSG, SW_SHOWNORMAL, WM_APP, WM_CLOSE, WM_DESTROY,
    WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW, WS_OVERLAPPED,
};

use wsjt_rust_radiocontroller::{radio_link_log, RadioLinkLine, RadioLinkLogSeam};

use crate::limits::link_traffic_log;
use crate::operator_link::{AppWindowSeam, StartProgramSeam, TrafficLine, TrafficLogSeam};
use crate::shack::{OtherShackSeam, PassedTimeMs, PassedTimeSeam, PcSessionSeam, StartErrorSeam};

/// OtherShackSeam by a file every user of the PC reaches, opened so that no other process opens
/// it: the operating system gives it back however the process ends.
///
/// The origin stands beside it, in a file of each shack's own, `<claim file>-<process>-<time>.origin`,
/// for `shack.lock` `shack-4711-17.origin`: the origin and a line feed. The shack holds it open for
/// writing while it listens, and Windows removes it when the shack closes it. One that no process
/// holds so was left by an earlier run and does not count.
pub struct OperatingSystemOtherShack {
    file: PathBuf,
    /// Open while the origin is given; dropped before the claim.
    given: Option<File>,
    /// Open while the PC is claimed.
    claimed: Option<File>,
}

impl OperatingSystemOtherShack {
    /// The product's file, the same for every user of the PC. Nothing is claimed yet.
    pub fn new() -> Self {
        let every_users =
            known_folder(&FOLDERID_ProgramData).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        Self::at(every_users.join(PROGRAM_FOLDER).join("shack.lock"))
    }

    /// Another file in its place, so that a claim meets only those on the same file. Nothing is
    /// claimed yet.
    pub fn at(file: PathBuf) -> Self {
        Self {
            file,
            given: None,
            claimed: None,
        }
    }

    /// What the names of the origin files begin with.
    fn origin_prefix(&self) -> String {
        let claim_file = self.file.file_stem().unwrap_or_default();
        format!("{}-", claim_file.to_string_lossy())
    }

    /// The origin files that are there, those of earlier runs among them.
    fn origin_files(&self) -> Vec<PathBuf> {
        let prefix = self.origin_prefix();
        let entries = self.file.parent().and_then(|folder| folder.read_dir().ok());
        let names = entries.into_iter().flatten().flatten().filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with(&prefix) && name.ends_with(ORIGIN_ENDING)
        });
        names.map(|entry| entry.path()).collect()
    }

    /// Makes the file of this shack's origin.
    fn write_origin(&self, origin: &str) -> io::Result<File> {
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        let name = format!(
            "{}{}-{}{ORIGIN_ENDING}",
            self.origin_prefix(),
            std::process::id(),
            time.unwrap_or_default().as_nanos()
        );
        let mut file = OpenOptions::new()
            .write(true)
            .access_mode(GENERIC_WRITE | DELETE)
            .create_new(true)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
            .open(self.file.with_file_name(name))?;
        file.write_all(format!("{origin}\n").as_bytes())?;
        Ok(file)
    }

    /// Opens the file for no one else. It is only read: a file another user made lets this one
    /// read it, not write.
    fn open_unshared(&self) -> io::Result<File> {
        let read = || OpenOptions::new().read(true).share_mode(0).open(&self.file);
        match read() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            opened => return opened,
        }
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&self.file)
        {
            // Another shack made it in between.
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => read(),
            created => created,
        }
    }
}

/// What the names of the origin files end with.
const ORIGIN_ENDING: &str = ".origin";

/// More than an origin has.
const ORIGIN_BYTES_MAX: u64 = 1024;

/// Whether a running shack holds the origin file: no one can open it without letting it write.
fn is_held(file: &Path) -> bool {
    let opened = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .open(file);
    opened.is_err_and(|error| is_sharing_violation(&error))
}

fn is_sharing_violation(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32)
}

/// The origin in the file; none where it is not written to its end. Every user of the PC can put a
/// file there, so only what is an http or https origin is one.
fn read_origin(file: &Path) -> Option<String> {
    let mut text = String::new();
    let file = File::open(file).ok()?;
    file.take(ORIGIN_BYTES_MAX).read_to_string(&mut text).ok()?;
    let origin = text.strip_suffix('\n')?;
    is_origin(origin).then(|| origin.to_owned())
}

fn is_origin(text: &str) -> bool {
    let place = text
        .strip_prefix("http://")
        .or_else(|| text.strip_prefix("https://"));
    place.is_some_and(|place| {
        let not_in_it = |c: char| c.is_whitespace() || c.is_control() || r#""'/\<>?#@"#.contains(c);
        !place.is_empty() && !place.contains(not_in_it)
    })
}

/// The program's folder in a folder of Windows.
const PROGRAM_FOLDER: &str = "wsjt-rust";

/// The dataDirectory ('CL-005-19'); absent where Windows names no folder of the local application
/// data. Nothing is created.
pub(crate) fn data_directory() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData).map(|folder| folder.join(PROGRAM_FOLDER))
}

/// A folder of the user who runs the program, or of every user, as Windows names it.
fn known_folder(id: &GUID) -> Option<PathBuf> {
    let mut path: PWSTR = std::ptr::null_mut();
    // SAFETY: the GUID lives through the call, and `path` receives a string the call
    // allocates, which is read up to its terminating zero and freed once, also on failure.
    unsafe {
        let result = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut path);
        let folder = (result >= 0 && !path.is_null()).then(|| {
            let length = (0..).take_while(|&at| *path.add(at) != 0).count();
            PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(
                path, length,
            )))
        });
        CoTaskMemFree(path as *const _);
        folder
    }
}

impl Default for OperatingSystemOtherShack {
    fn default() -> Self {
        Self::new()
    }
}

impl OtherShackSeam for OperatingSystemOtherShack {
    fn claim(&mut self) -> bool {
        if self.claimed.is_some() {
            return true;
        }
        match self.open_unshared() {
            Ok(file) => {
                self.claimed = Some(file);
                true
            }
            // Only a file that is held says that another shack runs; a PC on which the file cannot
            // be had at all still runs its shack.
            Err(error) => !is_sharing_violation(&error),
        }
    }

    fn origin(&self) -> Option<String> {
        let files = self.origin_files();
        let mut held = files.iter().filter(|file| is_held(file));
        held.find_map(|file| read_origin(file))
    }

    fn give_origin(&mut self, origin: Option<&str>) {
        self.given = None;
        let Some(origin) = origin else {
            return;
        };
        // One of another user may stay: it is in nobody's way.
        for left in self.origin_files() {
            if !is_held(&left) {
                let _ = fs::remove_file(left);
            }
        }
        // Without the file a second start tells that this shack gives no address ('CL-005-22').
        self.given = self.write_origin(origin).ok();
    }
}

/// What the window's thread and the shack's thread share of the session.
#[derive(Default)]
struct Session {
    state: Mutex<SessionState>,
    released: Condvar,
}

#[derive(Default)]
struct SessionState {
    ends: bool,
    released: bool,
}

impl Session {
    fn lock(&self) -> MutexGuard<'_, SessionState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn release(&self) {
        self.lock().released = true;
        self.released.notify_all();
    }
}

thread_local! {
    /// The session of the window this thread serves.
    static SESSION: RefCell<Option<Arc<Session>>> = const { RefCell::new(None) };
}

/// Ends the session window and its thread. Not WM_CLOSE, which any program may send the window.
const WM_SESSION_DROPPED: u32 = WM_APP;

/// PcSessionSeam by a window that is not shown, on a thread of its own.
pub struct OperatingSystemPcSession {
    session: Arc<Session>,
    /// The window as a number, since its handle is not Send; none where the PC gave no window.
    window: Option<isize>,
    thread: Option<JoinHandle<()>>,
}

impl OperatingSystemPcSession {
    /// Follows the session from now on.
    pub fn new() -> Self {
        let session = Arc::new(Session::default());
        let (made, window) = sync_channel(1);
        let shared = Arc::clone(&session);
        let thread = std::thread::Builder::new()
            .name("pc-session".to_owned())
            .spawn(move || {
                SESSION.set(Some(shared));
                let window = session_window();
                let _ = made.send((!window.is_null()).then_some(window as isize));
                if !window.is_null() {
                    serve_messages();
                }
            })
            .ok();
        Self {
            session,
            window: window.recv().ok().flatten(),
            thread,
        }
    }
}

impl Default for OperatingSystemPcSession {
    fn default() -> Self {
        Self::new()
    }
}

impl PcSessionSeam for OperatingSystemPcSession {
    fn ends(&self) -> bool {
        self.session.lock().ends
    }

    fn released(&mut self) {
        self.session.release();
    }
}

impl Drop for OperatingSystemPcSession {
    fn drop(&mut self) {
        self.session.release();
        if let Some(window) = self.window {
            // SAFETY: PostMessageW takes any handle: the window's, whose thread has not ended, since
            // only this message ends it.
            unsafe { PostMessageW(window as HWND, WM_SESSION_DROPPED, 0, 0) };
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A top-level window, never shown: Windows tells the end of its session to those alone.
fn session_window() -> HWND {
    let class = w!("WsjtRustShackSession");
    // SAFETY: every pointer is null where the function allows it, or of a string or structure that
    // lives through the call; `session_window_message` has the form Windows calls. Registering the
    // class a second time in the process fails and changes nothing.
    unsafe {
        let instance = GetModuleHandleW(null());
        let window_class = WNDCLASSW {
            lpfnWndProc: Some(session_window_message),
            hInstance: instance,
            lpszClassName: class,
            ..std::mem::zeroed()
        };
        RegisterClassW(&window_class);
        CreateWindowExW(
            0,
            class,
            w!("wsjt-rust"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            null(),
        )
    }
}

/// Serves the windows of this thread until WM_QUIT.
fn serve_messages() {
    // SAFETY: MSG is plain data, for which zero is a value, and it lives through both calls.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}

/// The window's procedure. At the end of the session it returns only once the shack has ended:
/// Windows may end the process as soon as it returns.
///
/// # Safety
///
/// Only Windows calls it, with a window of this thread.
unsafe extern "system" fn session_window_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION if wparam != 0 => {
            // SAFETY: the window is this thread's, and the text lives as long as the program.
            unsafe {
                ShutdownBlockReasonCreate(window, w!("wsjt-rust ends its stations and its log"))
            };
            if let Some(session) = SESSION.with_borrow(Clone::clone) {
                let mut state = session.lock();
                state.ends = true;
                while !state.released {
                    state = session
                        .released
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            }
            0
        }
        // DefWindowProcW would destroy the window, and the end of the session would go unseen
        // ('CL-005-09').
        WM_CLOSE => 0,
        WM_SESSION_DROPPED => {
            // SAFETY: the window is this thread's.
            unsafe { DestroyWindow(window) };
            0
        }
        WM_DESTROY => {
            // SAFETY: it only ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: the arguments are those Windows gave.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// PassedTimeSeam by the PC's monotonic clock.
pub struct OperatingSystemPassedTime {
    origin: Instant,
}

impl OperatingSystemPassedTime {
    /// The passed time counts from now.
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for OperatingSystemPassedTime {
    fn default() -> Self {
        Self::new()
    }
}

impl PassedTimeSeam for OperatingSystemPassedTime {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(i64::try_from(self.origin.elapsed().as_millis()).unwrap_or(i64::MAX))
    }
}

/// AppWindowSeam by the program `msedge` with the argument `--app=<origin>`; where that does not
/// start, by the default browser.
pub struct OperatingSystemAppWindow {
    start_program: Box<dyn StartProgramSeam>,
}

impl OperatingSystemAppWindow {
    /// Nothing is opened yet; in the product with OperatingSystemStartProgram.
    pub fn new(start_program: Box<dyn StartProgramSeam>) -> Self {
        Self { start_program }
    }
}

impl AppWindowSeam for OperatingSystemAppWindow {
    fn open(&mut self, origin: &str) -> bool {
        let app_window = [format!("--app={origin}")];
        let programs = &mut self.start_program;
        programs.start("msedge", &app_window).is_ok()
            || programs.open_in_default_browser(origin).is_ok()
    }
}

/// StartProgramSeam by the PC, which finds a program on its search path and among the programs
/// registered by their names (App Paths), where Edge stands.
pub struct OperatingSystemStartProgram;

impl StartProgramSeam for OperatingSystemStartProgram {
    fn start(&mut self, program: &str, arguments: &[String]) -> io::Result<()> {
        match start_detached(program.as_ref(), arguments) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let registered = registered_program(program).ok_or(error)?;
                start_detached(&registered, arguments)
            }
            started => started,
        }
    }

    fn open_in_default_browser(&mut self, origin: &str) -> io::Result<()> {
        open_by_windows(origin)
    }
}

/// Opens the target with the program Windows has for it; an error where Windows reports that it
/// cannot. It runs on a thread of its own, since what Windows calls for it may need COM.
fn open_by_windows(target: &str) -> io::Result<()> {
    let target: Vec<u16> = target.encode_utf16().chain([0]).collect();
    let thread = std::thread::Builder::new()
        .name("default-browser".to_owned())
        .spawn(move || {
            // SAFETY: zero is a value of every field of SHELLEXECUTEINFOW, and the strings it
            // names live through the call. COM is given back only where this thread got it.
            unsafe {
                let mode = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
                let com = CoInitializeEx(null(), mode as u32);
                let mut execute = SHELLEXECUTEINFOW {
                    cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                    fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                    lpVerb: w!("open"),
                    lpFile: target.as_ptr(),
                    nShow: SW_SHOWNORMAL,
                    ..std::mem::zeroed()
                };
                let opened = match ShellExecuteExW(&mut execute) {
                    0 => Err(io::Error::last_os_error()),
                    _ => Ok(()),
                };
                if com >= 0 {
                    CoUninitialize();
                }
                opened
            }
        })?;
    let ended = thread.join();
    ended.unwrap_or_else(|_| Err(io::Error::other("the call of Windows panicked")))
}

fn start_detached(program: &Path, arguments: &[String]) -> io::Result<()> {
    spawn_outliving(Command::new(program).args(arguments))
}

/// Starts a program that may outlive the shack, without the shack's standard input and output.
fn spawn_outliving(command: &mut Command) -> io::Result<()> {
    // Windows hands a program every handle that can be inherited, also beside those named for it:
    // whoever reads the shack's redirected output to its end would wait for that program's end.
    for handle in [
        io::stdin().as_raw_handle(),
        io::stdout().as_raw_handle(),
        io::stderr().as_raw_handle(),
    ] {
        // SAFETY: the call takes any handle; it fails where there is none, and nothing is lost.
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
}

/// The path App Paths gives for the program: the user's registration before the PC's, as Windows
/// looks for it.
fn registered_program(program: &str) -> Option<PathBuf> {
    ["HKCU", "HKLM"].into_iter().find_map(|root| {
        let key =
            format!(r"{root}\Software\Microsoft\Windows\CurrentVersion\App Paths\{program}.exe");
        let output = Command::new("reg")
            .args(["query", &key, "/ve"])
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        registered_path(&String::from_utf8_lossy(&output.stdout))
    })
}

/// The path in what `reg query <key> /ve` writes; the name of the value is in the PC's language.
fn registered_path(output: &str) -> Option<PathBuf> {
    let (_, path) = output.split_once("REG_SZ")?;
    let path = path.lines().next()?.trim().trim_matches('"');
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// StartErrorSeam by a message box on the PC, which stays until the operator closes it, also after
/// the shack has ended. The text goes to the standard error too.
pub(crate) struct OperatingSystemStartError;

impl StartErrorSeam for OperatingSystemStartError {
    fn tell(&mut self, text: &str) {
        // Without a reader the line is lost ('CL-005-23'), where eprintln! would panic.
        let _ = writeln!(io::stderr(), "{text}");
        // The text goes by the environment, so that no character of the path is taken as a command.
        let mut message_box = Command::new("powershell");
        message_box
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; \
                 [void][System.Windows.Forms.MessageBox]::Show($env:WSJT_RUST_MESSAGE, 'wsjt-rust', 'OK', 'Error')",
            ])
            .env("WSJT_RUST_MESSAGE", text);
        let _ = spawn_outliving(&mut message_box);
    }
}

/// The files of a log.
struct LogFiles {
    file_name: &'static str,
    /// What the file becomes at `rotate_bytes`, in the place of the older one.
    older_file_name: &'static str,
    rotate_bytes: u64,
}

const LINK_TRAFFIC_LOG: LogFiles = LogFiles {
    file_name: link_traffic_log::FILE_NAME,
    older_file_name: OLDER_FILE_NAME,
    rotate_bytes: link_traffic_log::ROTATE_BYTES,
};

const RADIO_LINK_LOG: LogFiles = LogFiles {
    file_name: radio_link_log::FILE_NAME,
    older_file_name: "radio-link.1.log",
    rotate_bytes: radio_link_log::ROTATE_BYTES,
};

/// TrafficLogSeam by the file LinkTrafficLog::fileName in a folder of the PC, in the product the
/// folder Logs of the dataDirectory ('CL-005-19'): each TrafficLine::text with a line feed. The
/// bytes of a file that is already there count towards LinkTrafficLog::rotateBytes. Dropping the
/// log writes the lines that still wait and returns once they are written or lost.
pub struct TrafficLogFolder(LogWriter);

impl TrafficLogFolder {
    /// The log in the folder, which it does not create.
    pub fn new(folder: PathBuf) -> Self {
        Self(LogWriter::new(folder, &LINK_TRAFFIC_LOG))
    }
}

impl TrafficLogSeam for TrafficLogFolder {
    fn line(&mut self, line: TrafficLine) {
        self.0.write(line.text());
    }
}

/// RadioLinkLogSeam by the file CatLink::radioLinkLog::fileName, as TrafficLogFolder: each
/// RadioLinkLine::text with a line feed.
pub struct RadioLinkLogFolder(LogWriter);

impl RadioLinkLogFolder {
    /// The log in the folder, which it does not create.
    pub fn new(folder: PathBuf) -> Self {
        Self(LogWriter::new(folder, &RADIO_LINK_LOG))
    }
}

impl RadioLinkLogSeam for RadioLinkLogFolder {
    fn line(&mut self, line: RadioLinkLine) {
        self.0.write(line.text());
    }
}

/// A log written on a thread of its own.
struct LogWriter {
    /// None only while it is dropped.
    lines: Option<Sender<String>>,
    thread: Option<JoinHandle<()>>,
}

impl LogWriter {
    fn new(folder: PathBuf, files: &'static LogFiles) -> Self {
        let (lines, waiting) = channel();
        let thread = std::thread::Builder::new()
            .name(files.file_name.to_owned())
            .spawn(move || write_lines(&folder, files, &waiting))
            .ok();
        Self {
            lines: Some(lines),
            thread,
        }
    }

    fn write(&self, text: String) {
        if let Some(lines) = &self.lines {
            let _ = lines.send(text);
        }
    }
}

impl Drop for LogWriter {
    fn drop(&mut self) {
        self.lines = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The name of the file that link-traffic.log becomes ('CL-003-05').
pub(crate) const OLDER_FILE_NAME: &str = "link-traffic.1.log";

fn write_lines(folder: &Path, files: &LogFiles, waiting: &Receiver<String>) {
    let mut open = None;
    for mut line in waiting {
        line.push('\n');
        if open.is_none() {
            open = open_log(folder, files).ok();
        }
        let Some((file, size)) = &mut open else {
            continue;
        };
        if file.write_all(line.as_bytes()).is_err() {
            open = None;
            continue;
        }
        *size += line.len() as u64;
        if *size >= files.rotate_bytes {
            open = None;
            let _ = move_log(folder, files);
        }
    }
}

/// The file moves in the place of the older one.
fn move_log(folder: &Path, files: &LogFiles) -> io::Result<()> {
    fs::rename(
        folder.join(files.file_name),
        folder.join(files.older_file_name),
    )
}

/// The file and the bytes it has; one that is full already moves first.
fn open_log(folder: &Path, files: &LogFiles) -> io::Result<(File, u64)> {
    let path = folder.join(files.file_name);
    if fs::metadata(&path).is_ok_and(|there| there.len() >= files.rotate_bytes) {
        let _ = move_log(folder, files);
    }
    let file = OpenOptions::new().append(true).create(true).open(path)?;
    let size = file.metadata()?.len();
    Ok((file, size))
}

#[cfg(test)]
mod tests;
