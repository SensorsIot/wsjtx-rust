//! DebugAid of #452: a line for each event the parts already compute, in `events.log` in the
//! program's directory, beside its settings. It writes only once the program has opened it, so no
//! test writes one. It goes once the live run it was made for has answered its question.
//!
//! A line: the UTC time in ms, the station's letter (`-` where none), the event.

use std::cell::Cell;
use std::fmt::Arguments;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static FILE: Mutex<Option<File>> = Mutex::new(None);

thread_local! {
    static LETTER: Cell<char> = const { Cell::new('-') };
}

/// Opens the log, appending, in `directory`. A failure leaves it closed.
pub fn open(directory: &Path) {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(directory.join("events.log"));
    if let (Ok(file), Ok(mut kept)) = (file, FILE.lock()) {
        *kept = Some(file);
    }
}

/// The station whose part this thread runs from now on.
pub fn set_letter(letter: char) {
    LETTER.with(|l| l.set(letter));
}

/// Runs `call` with the events it logs counted for `letter`.
pub fn as_station<T>(letter: char, call: impl FnOnce() -> T) -> T {
    let before = LETTER.with(|l| l.replace(letter));
    let out = call();
    LETTER.with(|l| l.set(before));
    out
}

/// Writes one line, where the log is open.
pub fn event(what: Arguments) {
    let Ok(mut kept) = FILE.lock() else { return };
    let Some(file) = kept.as_mut() else { return };
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let letter = LETTER.with(Cell::get);
    let _ = writeln!(file, "{ms} {letter} {what}");
}

/// `event!("…", …)`: one line, formatted.
#[macro_export]
macro_rules! event {
    ($($arg:tt)*) => {
        $crate::event(format_args!($($arg)*))
    };
}
