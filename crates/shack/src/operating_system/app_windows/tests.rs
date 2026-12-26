//! DetailTests of the titles, the asking and the file of the place. None opens or touches a window;
//! the tests of TC-103-002 with a real Edge are in tests/program.

use std::sync::atomic::{AtomicU32, Ordering};

use super::super::OperatingSystemStartProgram;
use super::*;

const ORIGIN: &str = "http://127.0.0.1:8080";

#[test]
fn a_title_tells_the_windows_of_the_origin_apart() {
    for (title, kind) in [
        (
            "wsjt-rust \u{b7} http://127.0.0.1:8080",
            Some(Kind::Main(true)),
        ),
        (
            "wsjt-rust \u{b7} No link \u{b7} http://127.0.0.1:8080",
            Some(Kind::Main(false)),
        ),
        (
            "wsjt-rust shack - wsjt-rust \u{b7} http://127.0.0.1:8080",
            Some(Kind::Main(true)),
        ),
        (
            "A \u{b7} 20m \u{b7} CQ K1ABC FN42 \u{b7} wsjt-rust \u{b7} http://127.0.0.1:8080",
            Some(Kind::Detached),
        ),
        ("127.0.0.1_/", Some(Kind::Unloaded)),
        ("127.0.0.1", Some(Kind::Unloaded)),
        ("wsjt-rust", Some(Kind::Unloaded)),
        ("wsjt-rust \u{b7} http://127.0.0.1:80", None),
        ("wsjt-rust \u{b7} http://127.0.0.1:80801", None),
        ("wsjt-rust \u{b7} https://127.0.0.1:8080", None),
        (
            "wsjt-rust \u{b7} http://127.0.0.1:8080 - Profile 1 - Microsoft\u{200b} Edge",
            None,
        ),
        (
            "A \u{b7} 20m \u{b7} Rx \u{b7} wsjt-rust \u{b7} http://127.0.0.1:8080 - Microsoft\u{200b} Edge",
            None,
        ),
        ("localhost", None),
        ("", None),
    ] {
        assert_eq!(kind_of(title, ORIGIN), kind, "{title:?}");
    }
}

#[test]
fn an_unloaded_window_is_known_by_the_host_of_any_origin() {
    for (title, origin) in [
        ("[::1]_/", "http://[::1]:8080"),
        ("[::1]", "http://[::1]"),
        ("shack.example", "https://shack.example"),
        ("shack.example_/", "https://shack.example:8443"),
    ] {
        assert_eq!(kind_of(title, origin), Some(Kind::Unloaded), "{title:?}");
    }
}

/// An origin of this test alone, so that it meets no shack that runs.
#[test]
fn one_start_at_a_time_asks_for_a_window_of_an_origin() {
    let origin = format!("http://test-{}.invalid", std::process::id());
    let windows = || OperatingSystemAppWindow::new(Box::new(OperatingSystemStartProgram));
    let (mut first, mut second) = (windows(), windows());
    assert!(!first.look(&origin).asked_for);
    assert!(first.ask(&origin));
    assert!(first.look(&origin).asked_for && second.look(&origin).asked_for);
    assert!(!second.ask(&origin));
    assert!(!second.look("http://another.invalid").asked_for);
    first.ask_over();
    assert!(!first.look(&origin).asked_for);
    assert!(second.ask(&origin));
    drop(second);
    assert!(first.ask(&origin), "the end of the other gives it back");
}

#[test]
fn a_window_that_is_gone_has_no_place_and_takes_no_call() {
    let mut windows = OperatingSystemAppWindow::new(Box::new(OperatingSystemStartProgram));
    let gone = AppWindowId(0);
    assert_eq!(windows.place(gone), None);
    windows.close(gone);
    windows.set_place(gone, PLACE);
    assert!(!is_of_edge(gone));
}

const PLACE: WindowPlace = WindowPlace {
    left: -1920,
    top: 0,
    right: -620,
    bottom: 800,
    maximised: true,
};

/// A folder of the test alone, removed at its end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "wsjt-rust-shack-windows-{}-{}",
            std::process::id(),
            NUMBER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_last_place_written_is_read_again() {
    let folder = Folder::new();
    let mut file = PlaceFile::new(&folder.0);
    assert_eq!(file.read(), None);
    let normal = WindowPlace {
        maximised: false,
        ..PLACE
    };
    for place in [normal, PLACE] {
        file.write(normal);
        file.write(place);
        file.settle();
        assert_eq!(PlaceFile::new(&folder.0).read(), Some(place));
    }
    assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1, "one file");
}

#[test]
fn a_place_that_cannot_be_written_is_lost_and_nothing_else() {
    let folder = Folder::new();
    let mut file = PlaceFile::new(&folder.0.join("missing"));
    file.write(PLACE);
    file.settle();
    assert_eq!(file.read(), None);
}

#[test]
fn only_a_place_a_window_can_have_is_read() {
    let folder = Folder::new();
    let file = PlaceFile::new(&folder.0);
    for text in [
        "",
        "0 0 100 100",
        "0 0 100 100 normal more",
        "0 0 100 100 large",
        "100 0 100 100 normal",
        "0 100 100 0 normal",
        "0 0 1000001 100 normal",
        "0 0 99999999999 100 normal",
        "a b c d normal",
    ] {
        fs::write(&file.file, text).unwrap();
        assert_eq!(file.read(), None, "{text:?}");
    }
    fs::write(&file.file, [0xff; 9]).unwrap();
    assert_eq!(file.read(), None);
    fs::write(&file.file, "0 0 1 1 normal\r\n").unwrap();
    assert!(file.read().is_some());
}
