//! The app windows of Edge on the desktop of the user who runs the program, and the file with the
//! place of the main window ('CL-103-01', 'CL-103-02').
//!
//! A window is known by its title alone, which the BrowserPage gives it (crates/ui/page/page.mjs,
//! `windowTitle`). Edge shows that title as it is only in a window without tabs: in one with tabs
//! its own name follows. So no title of a tab is taken for one of these.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::mpsc::{channel, Sender};
use std::thread::JoinHandle;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, HWND, LPARAM, RECT,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, OpenEventW, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_QUERY_LIMITED_INFORMATION, SYNCHRONIZATION_SYNCHRONIZE,
};
use windows_sys::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowPlacement, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowArranged, IsWindowVisible, PostMessageW,
    SetForegroundWindow, SetWindowPlacement, ShowWindow, SW_RESTORE, SW_SHOWMAXIMIZED,
    SW_SHOWMINIMIZED, SW_SHOWNORMAL, WINDOWPLACEMENT, WM_CLOSE, WPF_ASYNCWINDOWPLACEMENT,
    WPF_RESTORETOMAXIMIZED,
};

use crate::operator_link::{
    AppWindowId, AppWindowSeam, AppWindowsThere, MainWindow, PageOpening, StartProgramSeam,
    WindowPlace,
};

/// AppWindowSeam by the program `msedge` with the argument `--app=<origin>`, or the default browser
/// where that does not start, and by the windows of the desktop on which the program runs.
pub struct OperatingSystemAppWindow {
    start_program: Box<dyn StartProgramSeam>,
    /// Open while a main window is asked for: the event exists as long as a process has it open.
    asking: Option<OwnedHandle>,
    /// The main windows at the last look: one that loads its page again is one all the while.
    mains: Vec<AppWindowId>,
}

impl OperatingSystemAppWindow {
    /// Nothing is opened yet; in the product with OperatingSystemStartProgram. To be made on the
    /// thread that uses it.
    pub fn new(start_program: Box<dyn StartProgramSeam>) -> Self {
        // Without it Windows gives this thread the places as on a screen of 100 %, rounded.
        // SAFETY: the call takes any of the contexts Windows names and changes this thread alone.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        Self {
            start_program,
            asking: None,
            mains: Vec::new(),
        }
    }
}

impl AppWindowSeam for OperatingSystemAppWindow {
    fn look(&mut self, origin: &str) -> AppWindowsThere {
        // First: a window that comes to stand after this is then still asked for.
        let mut there = AppWindowsThere {
            asked_for: self.asking.is_some() || is_asked_for(origin),
            ..AppWindowsThere::default()
        };
        for (id, title) in windows_of_chromium() {
            let kind = match kind_of(&title, origin) {
                Some(Kind::Unloaded) if self.mains.contains(&id) => Some(Kind::Main(false)),
                None if title.is_empty() && self.mains.contains(&id) => Some(Kind::Main(false)),
                kind => kind,
            };
            let Some(kind) = kind.filter(|_| is_of_edge(id)) else {
                continue;
            };
            match kind {
                Kind::Main(connected) => there.main.push(MainWindow { id, connected }),
                Kind::Detached => there.detached.push(id),
                Kind::Unloaded => there.unloaded.push(id),
            }
        }
        self.mains = there.main.iter().map(|window| window.id).collect();
        there
    }

    fn ask(&mut self, origin: &str) -> bool {
        let name = asking_name(origin);
        // SAFETY: the name lives through the call, and null is allowed for the attributes. A handle
        // that is given is this process's own and closed once, by the OwnedHandle.
        let (event, error) = unsafe {
            let event = CreateEventW(null(), 1, 0, name.as_ptr());
            let error = GetLastError();
            let event = (!event.is_null()).then(|| OwnedHandle::from_raw_handle(event));
            (event, error)
        };
        let is_free = match event {
            Some(_) => error != ERROR_ALREADY_EXISTS,
            None => error != ERROR_ACCESS_DENIED,
        };
        if is_free {
            self.asking = event;
        }
        is_free
    }

    fn ask_over(&mut self) {
        self.asking = None;
    }

    fn open(&mut self, origin: &str) -> PageOpening {
        let app_window = [format!("--app={origin}")];
        let programs = &mut self.start_program;
        if programs.start("msedge", &app_window).is_ok() {
            PageOpening::AppWindow
        } else if programs.open_in_default_browser(origin).is_ok() {
            PageOpening::DefaultBrowser
        } else {
            PageOpening::NotOpened
        }
    }

    fn bring_to_front(&mut self, window: AppWindowId) {
        // SAFETY: the calls take any handle and fail where there is no such window. SW_RESTORE is
        // for a minimised window alone: it would take a maximised one out of that.
        unsafe {
            if IsIconic(handle(window)) != 0 {
                ShowWindow(handle(window), SW_RESTORE);
            }
            SetForegroundWindow(handle(window));
        }
    }

    fn close(&mut self, window: AppWindowId) {
        // SAFETY: PostMessageW takes any handle, and the message carries no pointer.
        unsafe { PostMessageW(handle(window), WM_CLOSE, 0, 0) };
    }

    fn place(&self, window: AppWindowId) -> Option<WindowPlace> {
        let mut placement = empty_placement();
        // SAFETY: the call takes any handle, and the structure lives through it.
        if unsafe { GetWindowPlacement(handle(window), &mut placement) } == 0 {
            return None;
        }
        let show = i32::try_from(placement.showCmd).unwrap_or(SW_SHOWNORMAL);
        let maximised = show == SW_SHOWMAXIMIZED
            || show == SW_SHOWMINIMIZED && placement.flags & WPF_RESTORETOMAXIMIZED != 0;
        let place = match show {
            SW_SHOWNORMAL => arranged_place(window),
            _ => None,
        };
        let place = place.unwrap_or(placement.rcNormalPosition);
        Some(WindowPlace {
            left: place.left,
            top: place.top,
            right: place.right,
            bottom: place.bottom,
            maximised,
        })
    }

    fn set_place(&mut self, window: AppWindowId, place: WindowPlace) {
        let show = if place.maximised {
            SW_SHOWMAXIMIZED
        } else {
            SW_SHOWNORMAL
        };
        let mut placement = empty_placement();
        // The shack's thread does not wait for Edge.
        placement.flags = WPF_ASYNCWINDOWPLACEMENT;
        placement.showCmd = show as u32;
        placement.rcNormalPosition = RECT {
            left: place.left,
            top: place.top,
            right: place.right,
            bottom: place.bottom,
        };
        // SAFETY: the call takes any handle, and the structure lives through it.
        unsafe { SetWindowPlacement(handle(window), &placement) };
    }
}

fn handle(window: AppWindowId) -> HWND {
    window.0 as HWND
}

fn empty_placement() -> WINDOWPLACEMENT {
    WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        // SAFETY: zero is a value of every field of WINDOWPLACEMENT.
        ..unsafe { std::mem::zeroed() }
    }
}

/// Where a window stands that Windows has fitted to a part of the screen; its placement names the
/// place it had before that. In the coordinates of a placement, which count from the work area.
fn arranged_place(window: AppWindowId) -> Option<RECT> {
    // SAFETY: the calls take any handle, zero is a value of every field of both structures, and
    // these live through the calls.
    unsafe {
        if IsWindowArranged(handle(window)) == 0 {
            return None;
        }
        let mut place: RECT = std::mem::zeroed();
        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..std::mem::zeroed()
        };
        let on = MonitorFromWindow(handle(window), MONITOR_DEFAULTTONEAREST);
        if GetWindowRect(handle(window), &mut place) == 0 || GetMonitorInfoW(on, &mut monitor) == 0
        {
            return None;
        }
        let across = monitor.rcWork.left - monitor.rcMonitor.left;
        let down = monitor.rcWork.top - monitor.rcMonitor.top;
        Some(RECT {
            left: place.left - across,
            top: place.top - down,
            right: place.right - across,
            bottom: place.bottom - down,
        })
    }
}

/// The name of the event by which the starts of one user's desktop know that a main window is asked
/// for: `Local\` is the session of the user alone.
fn asking_name(origin: &str) -> Vec<u16> {
    let name = format!(r"Local\wsjt-rust-main-window-asked-for {origin}");
    name.encode_utf16().chain([0]).collect()
}

fn is_asked_for(origin: &str) -> bool {
    let name = asking_name(origin);
    // SAFETY: the name lives through the call; a handle that is given is closed once, by the
    // OwnedHandle.
    unsafe {
        let event = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        (!event.is_null())
            .then(|| OwnedHandle::from_raw_handle(event))
            .is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Whether its page is connected.
    Main(bool),
    Detached,
    Unloaded,
}

/// What a window of this title is to the shack of the origin; none, where it is no app window of it.
fn kind_of(title: &str, origin: &str) -> Option<Kind> {
    let connected = format!("wsjt-rust \u{b7} {origin}");
    let not_connected = format!("wsjt-rust \u{b7} No link \u{b7} {origin}");
    // Edge writes the name of a page installed as an app before the title.
    let is = |main: &str| title == main || title.ends_with(&format!(" - {main}"));
    if is(&connected) {
        Some(Kind::Main(true))
    } else if is(&not_connected) {
        Some(Kind::Main(false))
    } else if title.ends_with(&format!(" \u{b7} {connected}")) {
        Some(Kind::Detached)
    } else if is_unloaded(title, origin) {
        Some(Kind::Unloaded)
    } else {
        None
    }
}

/// Whether it is what Edge writes over an app window before its page is there (`<host>_/`) or where
/// it cannot be had (`<host>`), or the title of index.html before its scripts run.
fn is_unloaded(title: &str, origin: &str) -> bool {
    let authority = origin.split_once("://").map_or(origin, |(_, rest)| rest);
    let host = match authority.rsplit_once(':') {
        // A colon inside the brackets of an IPv6 address begins no port.
        Some((host, port)) if !port.ends_with(']') => host,
        _ => authority,
    };
    title == "wsjt-rust" || title.strip_suffix("_/").unwrap_or(title) == host
}

/// The windows shown on the desktop of this thread that are Edge's or another Chromium's, with
/// their titles, the foremost first.
fn windows_of_chromium() -> Vec<(AppWindowId, String)> {
    unsafe extern "system" fn take(window: HWND, found: LPARAM) -> BOOL {
        let mut class = [0; 32];
        let mut title = [0; 1024];
        // SAFETY: the calls take any handle and write at most what the buffers hold. `found` is the
        // Vec of the call below, which alone uses it meanwhile.
        unsafe {
            let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
            if text_of(&class, length) == "Chrome_WidgetWin_1" && IsWindowVisible(window) != 0 {
                let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
                let found = &mut *(found as *mut Vec<(AppWindowId, String)>);
                found.push((AppWindowId(window as isize), text_of(&title, length)));
            }
        }
        1
    }
    let mut found: Vec<(AppWindowId, String)> = Vec::new();
    // SAFETY: `take` has the form Windows calls, and `found` lives through the call.
    unsafe { EnumWindows(Some(take), std::ptr::addr_of_mut!(found) as LPARAM) };
    found
}

/// The first characters of a buffer, as many as Windows says it wrote.
fn text_of(buffer: &[u16], length: i32) -> String {
    let length = usize::try_from(length).unwrap_or(0).min(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

fn is_of_edge(window: AppWindowId) -> bool {
    let mut process = 0;
    let mut path = [0; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the calls take any handle and process id and write into variables that live through
    // them; the handle of the process is closed once, by the OwnedHandle.
    let named = unsafe {
        GetWindowThreadProcessId(handle(window), &mut process);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if process.is_null() {
            return false;
        }
        let process = OwnedHandle::from_raw_handle(process);
        QueryFullProcessImageNameW(process.as_raw_handle(), 0, path.as_mut_ptr(), &mut length)
    };
    let path = text_of(&path, i32::try_from(length).unwrap_or(0));
    named != 0
        && Path::new(&path)
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("msedge.exe"))
}

/// The file with the place of the main window in the dataDirectory: `left top right bottom` and
/// `normal` or `maximised` on one line. It is written on a thread of its own, so that no slow disk
/// holds the shack.
pub(crate) struct PlaceFile {
    file: PathBuf,
    writer: Option<(Sender<WindowPlace>, JoinHandle<()>)>,
}

impl PlaceFile {
    const NAME: &str = "main_window_place.txt";
    /// More than the line has.
    const BYTES_MAX: u64 = 256;
    /// More pixels than any desktop has on one side of its origin.
    const PIXELS_MAX: i32 = 1_000_000;

    /// The file in the directory. Nothing is read or written yet.
    pub fn new(data_directory: &Path) -> Self {
        Self {
            file: data_directory.join(Self::NAME),
            writer: None,
        }
    }

    /// The place in it; none where there is no file or none that can be read.
    pub fn read(&self) -> Option<WindowPlace> {
        let mut text = String::new();
        let file = File::open(&self.file).ok()?;
        let read = file.take(Self::BYTES_MAX).read_to_string(&mut text);
        read.ok()?;
        place_in(&text)
    }

    /// Writes the place and returns at once; one that cannot be written is lost.
    pub fn write(&mut self, place: WindowPlace) {
        if self.writer.is_none() {
            let (places, waiting) = channel();
            let file = self.file.clone();
            let thread = std::thread::Builder::new()
                .name("main-window-place".to_owned())
                .spawn(move || {
                    for place in waiting {
                        let _ = write_place(&file, place);
                    }
                });
            self.writer = thread.ok().map(|thread| (places, thread));
        }
        if let Some((places, _)) = &self.writer {
            let _ = places.send(place);
        }
    }

    /// Returns once every place given is written or lost.
    pub fn settle(&mut self) {
        if let Some((places, thread)) = self.writer.take() {
            drop(places);
            let _ = thread.join();
        }
    }
}

impl Drop for PlaceFile {
    fn drop(&mut self) {
        self.settle();
    }
}

fn write_place(file: &Path, place: WindowPlace) -> io::Result<()> {
    let WindowPlace {
        left,
        top,
        right,
        bottom,
        maximised,
    } = place;
    let state = if maximised { "maximised" } else { "normal" };
    let waiting = file.with_extension("new.txt");
    let mut written = File::create(&waiting)?;
    writeln!(written, "{left} {top} {right} {bottom} {state}")?;
    written.sync_all()?;
    drop(written);
    fs::rename(waiting, file)
}

/// The place in the text of the file; none where it is no place a window can have.
fn place_in(text: &str) -> Option<WindowPlace> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let [left, top, right, bottom, state] = words[..] else {
        return None;
    };
    let pixels = |word: &str| {
        let pixels = word.parse::<i32>().ok()?;
        (-PlaceFile::PIXELS_MAX..=PlaceFile::PIXELS_MAX)
            .contains(&pixels)
            .then_some(pixels)
    };
    let place = WindowPlace {
        left: pixels(left)?,
        top: pixels(top)?,
        right: pixels(right)?,
        bottom: pixels(bottom)?,
        maximised: match state {
            "normal" => false,
            "maximised" => true,
            _ => return None,
        },
    };
    (place.left < place.right && place.top < place.bottom).then_some(place)
}

#[cfg(test)]
mod tests;
