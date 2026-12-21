//! The CPU time of each thread of the program, at each period end.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, FILETIME, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThread, GetProcessTimes,
    GetThreadDescription, GetThreadTimes, OpenThread, SetThreadDescription,
    THREAD_QUERY_LIMITED_INFORMATION,
};

/// The units of 100 ns in a ms.
const PER_MS: u64 = 10_000;

/// The way to the thread of the period lines: each period start on the shack time.
static PERIODS: Mutex<Option<Sender<i64>>> = Mutex::new(None);

/// Names the calling thread as the PC shows it.
pub(crate) fn name_this_thread(name: &str) {
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: the name ends with a nul and lives for the call.
    unsafe {
        SetThreadDescription(GetCurrentThread(), wide.as_ptr());
    }
}

/// Starts the thread that writes the line at each period end.
pub(crate) fn start() {
    let (periods, ended) = channel();
    let started = std::thread::Builder::new()
        .name("eventlog-cpu".to_owned())
        .spawn(move || run(&ended));
    if let (Ok(_), Ok(mut kept)) = (started, PERIODS.lock()) {
        *kept = Some(periods);
    }
}

/// The period before the one that starts at `period_start_ms` has ended.
pub(crate) fn period_ended(period_start_ms: i64) {
    if let Ok(kept) = PERIODS.lock() {
        if let Some(periods) = kept.as_ref() {
            let _ = periods.send(period_start_ms);
        }
    }
}

/// The CPU time of the calling thread, in 100 ns.
pub(crate) fn this_thread_time() -> Option<u64> {
    let (mut created, mut exited, mut kernel, mut user) = (NO_TIME, NO_TIME, NO_TIME, NO_TIME);
    // SAFETY: the pseudo handle of the calling thread and four FILETIMEs to fill.
    let ok = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    (ok != 0).then(|| filetime(kernel) + filetime(user))
}

/// A thread's id, name and CPU time in 100 ns.
struct Used {
    id: u32,
    name: String,
    time: u64,
}

fn run(ended: &Receiver<i64>) {
    let mut threads_before: HashMap<u32, u64> = HashMap::new();
    let mut process_before = process_time();
    let mut line_before = super::utc_ms();
    for period_start_ms in ended {
        let process = process_time();
        let threads = threads();
        let now = super::utc_ms();
        let mut used: Vec<(u64, &Used)> = threads
            .iter()
            .map(|used| {
                let before = threads_before.get(&used.id).copied().unwrap_or(0);
                (used.time.saturating_sub(before) / PER_MS, used)
            })
            .collect();
        used.sort_by_key(|(ms, _)| std::cmp::Reverse(*ms));
        let gap = super::take_round_gap_ms().map_or("-".to_owned(), |ms| ms.to_string());
        let mut line = format!(
            "cpu of the period ending {period_start_ms} ({} ms since the line before): \
             process {} ms, radio loop largest gap {gap} ms, threads",
            now - line_before,
            process.saturating_sub(process_before) / PER_MS
        );
        for (ms, used) in used {
            line.push_str(&format!("; {} {} {ms} ms", used.id, used.name));
        }
        super::event(format_args!("{line}"));
        threads_before = threads.iter().map(|used| (used.id, used.time)).collect();
        process_before = process;
        line_before = now;
    }
}

fn filetime(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

const NO_TIME: FILETIME = FILETIME {
    dwLowDateTime: 0,
    dwHighDateTime: 0,
};

/// The kernel and user time of the process, in 100 ns.
fn process_time() -> u64 {
    let (mut created, mut exited, mut kernel, mut user) = (NO_TIME, NO_TIME, NO_TIME, NO_TIME);
    // SAFETY: the pseudo handle of the own process and four FILETIMEs to fill.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return 0;
    }
    filetime(kernel) + filetime(user)
}

/// Every thread of the process with its name, `-` where it has none, and its CPU time.
fn threads() -> Vec<Used> {
    let mut found = Vec::new();
    // SAFETY: the snapshot is closed below; the entry is sized as the call requires.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return found;
        }
        let process = GetCurrentProcessId();
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snapshot, &mut entry) != 0;
        while more {
            if entry.th32OwnerProcessID == process {
                if let Some(used) = thread(entry.th32ThreadID) {
                    found.push(used);
                }
            }
            more = Thread32Next(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    found
}

/// # Safety
/// Calls the PC with a handle it closes itself.
unsafe fn thread(id: u32) -> Option<Used> {
    let handle = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, id);
    if handle.is_null() {
        return None;
    }
    let (mut created, mut exited, mut kernel, mut user) = (NO_TIME, NO_TIME, NO_TIME, NO_TIME);
    let timed = GetThreadTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) != 0;
    let mut name = String::from("-");
    let mut wide: *mut u16 = std::ptr::null_mut();
    if GetThreadDescription(handle, &mut wide) >= 0 && !wide.is_null() {
        let mut length = 0;
        while *wide.add(length) != 0 {
            length += 1;
        }
        let described = String::from_utf16_lossy(std::slice::from_raw_parts(wide, length));
        if !described.is_empty() {
            name = described;
        }
        LocalFree(wide.cast());
    }
    CloseHandle(handle);
    timed.then(|| Used {
        id,
        name,
        time: filetime(kernel) + filetime(user),
    })
}
