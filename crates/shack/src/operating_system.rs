//! What the shack and the operator link need of the PC, as the product fills it.

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::null;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Instant;

use windows_sys::core::{GUID, PWSTR};
use windows_sys::w;
use windows_sys::Win32::Foundation::{ERROR_SHARING_VIOLATION, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Shutdown::ShutdownBlockReasonCreate;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_ProgramData, SHGetKnownFolderPath,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostMessageW,
    PostQuitMessage, RegisterClassW, MSG, WM_APP, WM_CLOSE, WM_DESTROY, WM_ENDSESSION,
    WM_QUERYENDSESSION, WNDCLASSW, WS_OVERLAPPED,
};

use crate::limits::link_traffic_log;
use crate::operator_link::{AppWindowSeam, StartProgramSeam, TrafficLine, TrafficLogSeam};
use crate::shack::{OtherShackSeam, PassedTimeMs, PassedTimeSeam, PcSessionSeam, StartErrorSeam};

/// OtherShackSeam by a file every user of the PC reaches, opened so that no other process opens
/// it: the operating system gives it back however the process ends.
pub struct OperatingSystemOtherShack {
    file: PathBuf,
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
            claimed: None,
        }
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
            Err(error) => error.raw_os_error() != Some(ERROR_SHARING_VIOLATION as i32),
        }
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
/// start, by `explorer` with the argument `<origin>`, which opens it in the default browser.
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
    fn open(&mut self, origin: &str) {
        let app_window = [format!("--app={origin}")];
        if self.start_program.start("msedge", &app_window).is_err() {
            // Where the default browser does not open either, the operator opens the origin himself:
            // the standard output names it.
            let _ = self.start_program.start("explorer", &[origin.to_owned()]);
        }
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
}

/// Starts the program without the shack's standard input and output, so that it outlives it.
fn start_detached(program: &Path, arguments: &[String]) -> io::Result<()> {
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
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
/// the shack has ended.
pub(crate) struct OperatingSystemStartError;

/// The texts 'CL-005-09' gives.
fn read_error_text(log_file: &Path) -> String {
    format!("Log file read error \u{b7} {}", log_file.display())
}

fn not_ready_text(path: &Path) -> String {
    format!("Data folder not ready \u{b7} {}", path.display())
}

impl StartErrorSeam for OperatingSystemStartError {
    fn log_file_read_error(&mut self, log_file: &Path) {
        Self::tell(read_error_text(log_file));
    }

    fn data_folder_not_ready(&mut self, path: &Path) {
        Self::tell(not_ready_text(path));
    }
}

impl OperatingSystemStartError {
    fn tell(text: String) {
        eprintln!("{text}");
        // The text goes by the environment, so that no character of the path is taken as a command.
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; \
                 [void][System.Windows.Forms.MessageBox]::Show($env:WSJT_RUST_MESSAGE, 'wsjt-rust', 'OK', 'Error')",
            ])
            .env("WSJT_RUST_MESSAGE", text)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

/// TrafficLogSeam by the file LinkTrafficLog::fileName in a folder of the PC, in the product the
/// folder Logs of the dataDirectory ('CL-005-19'), written on a thread of its own: each TrafficLine::text with a line feed. The bytes of a file that is already
/// there count towards LinkTrafficLog::rotateBytes. Dropping the log writes the lines that still
/// wait and returns once they are written or lost.
pub struct TrafficLogFolder {
    /// None only while it is dropped.
    lines: Option<Sender<String>>,
    thread: Option<JoinHandle<()>>,
}

impl TrafficLogFolder {
    /// The log in the folder, which it does not create.
    pub fn new(folder: PathBuf) -> Self {
        let (lines, waiting) = channel();
        let thread = std::thread::Builder::new()
            .name("link-traffic-log".to_owned())
            .spawn(move || write_lines(&folder, &waiting))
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

impl TrafficLogSeam for TrafficLogFolder {
    fn line(&mut self, line: TrafficLine) {
        self.write(line.text());
    }
}

impl Drop for TrafficLogFolder {
    fn drop(&mut self) {
        self.lines = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The name of the file that link-traffic.log becomes ('CL-003-05').
pub(crate) const OLDER_FILE_NAME: &str = "link-traffic.1.log";

fn write_lines(folder: &Path, waiting: &Receiver<String>) {
    let mut open = None;
    for mut line in waiting {
        line.push('\n');
        if open.is_none() {
            open = open_log(folder).ok();
        }
        let Some((file, size)) = &mut open else {
            continue;
        };
        if file.write_all(line.as_bytes()).is_err() {
            open = None;
            continue;
        }
        *size += line.len() as u64;
        if *size >= link_traffic_log::ROTATE_BYTES {
            open = None;
            let _ = move_log(folder);
        }
    }
}

/// The file moves in the place of the older one.
fn move_log(folder: &Path) -> io::Result<()> {
    fs::rename(
        folder.join(link_traffic_log::FILE_NAME),
        folder.join(OLDER_FILE_NAME),
    )
}

/// The file and the bytes it has; one that is full already moves first.
fn open_log(folder: &Path) -> io::Result<(File, u64)> {
    let path = folder.join(link_traffic_log::FILE_NAME);
    if fs::metadata(&path).is_ok_and(|there| there.len() >= link_traffic_log::ROTATE_BYTES) {
        let _ = move_log(folder);
    }
    let file = OpenOptions::new().append(true).create(true).open(path)?;
    let size = file.metadata()?.len();
    Ok((file, size))
}

#[cfg(test)]
mod tests;
