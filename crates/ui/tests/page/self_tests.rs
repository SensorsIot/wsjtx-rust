//! The self-tests of the helpers and the TestFakes of the page's tests; no VerificationCase.

use std::time::{Duration, Instant};

use wsjt_rust_ranking::band_picture::{MessageFamily, PayloadFields};
use wsjt_rust_ranking::qso::QSOExchangeKind;
use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::{ShackValue, StationValue};

use crate::browser::{member, remove, string, OwnDirectory, HANGS, HELPER};
use crate::give::{shack_base, station_base, utc, with_station, T0};
use crate::page::{layout, model_integer, page_constant, values_message, Opening, Page};
use crate::server::test_index;

#[test]
fn utc_writes_hours_minutes_and_seconds() {
    assert_eq!(utc(T0), "12:00:00");
    assert_eq!(utc(T0 + 7_500), "12:00:07");
    assert_eq!(utc(T0 - 1_000), "11:59:59");
}

/// The sender and the receiver of the fields the fixture gives a content.
fn from_and_to(content: &str) -> Option<(String, String, QSOExchangeKind)> {
    match crate::give::decoded(1, content, T0).fields? {
        PayloadFields::Standard(f) => Some((
            f.from_callsign.text?,
            f.to_callsign.text?,
            f.exchange.exchange_kind,
        )),
        _ => None,
    }
}

#[test]
fn a_decoded_standard_message_carries_its_sender_and_exchange() {
    use QSOExchangeKind::*;
    let s = |a: &str, b: &str, k| Some((a.to_string(), b.to_string(), k));
    assert_eq!(from_and_to("CQ K1ABC FN42"), s("K1ABC", "CQ", Grid));
    assert_eq!(from_and_to("CQ K1ABC"), s("K1ABC", "CQ", Blank));
    assert_eq!(from_and_to("CQ NA W1AW FN31"), s("W1AW", "CQ NA", Grid));
    assert_eq!(
        from_and_to("K1ABC DL1XYZ -05"),
        s("DL1XYZ", "K1ABC", Report)
    );
    assert_eq!(
        from_and_to("K1ABC DL1XYZ R+03"),
        s("DL1XYZ", "K1ABC", Report)
    );
    assert_eq!(
        from_and_to("K1ABC DL1XYZ 73"),
        s("DL1XYZ", "K1ABC", RogerOr73)
    );
    assert_eq!(
        from_and_to("CQ <PJ4/K1ABC> FK52"),
        s("PJ4/K1ABC", "CQ", Grid)
    );
    assert_eq!(
        from_and_to("KH7Z.920749"),
        None,
        "other content has no fields"
    );
    assert_eq!(from_and_to("TNX BOB 73 GL"), None);
    let cq = crate::give::decoded(1, "CQ K1ABC FN42", T0);
    assert_eq!(cq.family, Some(MessageFamily::Standard));
}

#[test]
fn the_page_constants_are_read_from_words_mjs() {
    assert!(layout::min_width_px() > layout::phone_width_px());
    assert!(layout::min_height_px() > 0);
    assert!(page_constant("MESSAGE_LINES", "LOGGED_SECONDS") > 0.0);
}

#[test]
fn an_integer_of_the_sysml_model_is_read_from_its_attribute_def() {
    assert!(model_integer("ui/UI.sysml", "ScreenLayout", "minWidthPx") > 0);
    let read = std::panic::catch_unwind(|| model_integer("ui/UI.sysml", "ScreenLayout", "none"));
    assert!(read.is_err(), "a name that is not there fails");
}

#[test]
fn the_test_index_starts_nothing_and_carries_the_build() {
    let index = test_index();
    assert!(!index.contains("main.mjs\"></script>"));
    assert!(index.contains("/test_fakes.js"));
    assert!(index.contains(crate::server::PAGE_BUILD));
}

#[test]
fn a_value_replaced_keeps_one_of_its_name() {
    let values = with_station(station_base(StationLetter::A), StationValue::RxOffset(800));
    let offsets: Vec<_> = values
        .iter()
        .filter(|v| matches!(v, StationValue::RxOffset(_)))
        .collect();
    assert_eq!(offsets, vec![&StationValue::RxOffset(800)]);
}

#[test]
fn the_values_message_names_its_station_or_none() {
    let message = values_message(Some(StationLetter::B), vec![("band", string("20m"))]);
    assert_eq!(member(&message, "station"), Some(&string("B")));
    assert_eq!(member(&message, "type"), Some(&string("values")));
    let shack = values_message(None, Vec::new());
    assert_eq!(member(&shack, "station"), None);
}

/// The browser answers, the fakes record and the clock runs only when stepped. The page itself is
/// not started: its modules may not be built yet.
#[test]
fn the_browser_and_the_fakes_work() {
    let server = crate::server::Server::start();
    let mut browser = crate::browser::Browser::start(&server.url(), 800, 600);
    assert_eq!(browser.eval("1 + 1"), Json::Number("2".into()));
    let order = browser.eval(
        "(() => { const seen = []; const w = __wsjtRust.window; \
         w.setTimeout(() => seen.push('b'), 20); w.setTimeout(() => seen.push('a'), 10); \
         const every = w.setInterval(() => seen.push('i'), 15); \
         __wsjtRust.clock.advance(9); seen.push('9'); __wsjtRust.clock.advance(21); \
         w.clearInterval(every); __wsjtRust.clock.advance(100); return seen.join(''); })()",
    );
    assert_eq!(order, string("9aibi"));
    let posted = browser.eval(
        "(async () => { __wsjtRust.answer('choose_band', {status: 409, body: {v: 1, code: 'x'}}); \
         const a = await __wsjtRust.window.fetch('/stations/A/choose_band', \
           {method: 'POST', body: JSON.stringify({v: 1, band: '20m'})}); \
         const b = await __wsjtRust.window.fetch('/shack/save_shack', {method: 'POST', body: '{\"v\":1}'}); \
         return [a.status, b.status, __wsjtRust.records.posts.length, __wsjtRust.records.posts[0].station, \
           __wsjtRust.records.posts[1].station]; })()",
    );
    assert_eq!(posted.text(), "[409,200,2,\"A\",null]");
    let socket = browser.eval(
        "(() => { const s = new __wsjtRust.window.WebSocket('ws://x/ws', 'wsjt-rust.v1'); const got = []; \
         s.onmessage = (e) => got.push(e.data); s.addEventListener('message', (e) => got.push('l')); \
         __wsjtRust.open(); __wsjtRust.push({v: 1}); s.send('out'); __wsjtRust.lose(); \
         return [got.length, s.readyState, __wsjtRust.records.sent.length]; })()",
    );
    assert_eq!(socket.text(), "[2,3,1]");
    let window = browser.eval(
        "(() => { const w = __wsjtRust.browser.openWindow('B', null); const ok = w.document.body !== null; \
         w.close(); return [ok, __wsjtRust.records.windows[0].closed]; })()",
    );
    assert_eq!(window.text(), "[true,true]");
}

/// The message of the failure of a test that does this.
fn failure_of<T>(test: impl FnOnce() -> T) -> String {
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(test));
    let Err(message) = failed.map(|_| ()) else {
        panic!("it does not fail");
    };
    match message.downcast::<String>() {
        Ok(message) => *message,
        Err(message) => message
            .downcast_ref::<&str>()
            .expect("a message")
            .to_string(),
    }
}

/// The load event of `about:blank` waits already and the page asked for is held back: the helper
/// goes on waiting, and returns once that page is there. A wait for any load event returns at once.
#[test]
fn the_load_of_another_page_does_not_end_the_wait() {
    let server = crate::server::Server::holding();
    let mut browser = crate::browser::Browser::blank(800, 600);
    let is_load = |event: &Json| member(event, "method") == Some(&string("Page.loadEventFired"));
    browser.navigate("about:blank");
    let blank = browser.wait_event("the load event of about:blank", is_load);
    browser.events.push(blank);

    let load = browser.navigate(&server.url());
    browser.limit = Duration::from_secs(2);
    let message = failure_of(|| browser.wait_loaded(&load));
    assert!(message.starts_with(HELPER), "{message}");
    assert!(message.contains(&server.url()), "{message}");
    assert!(
        browser.events.iter().any(is_load),
        "the event of about:blank still waits"
    );

    browser.limit = HANGS;
    let fakes = "typeof __wsjtRust";
    assert_eq!(browser.eval(fakes), string("undefined"), "held back");
    server.release();
    browser.wait_loaded(&load);
    assert_eq!(browser.eval(fakes), string("object"), "the page is there");
}

/// A page nobody serves is the helper's failure, with the browser's reason, and comes at once.
#[test]
fn a_page_nobody_serves_fails_as_the_helper() {
    let mut browser = crate::browser::Browser::blank(800, 600);
    let started = Instant::now();
    // The port of `discard`, where nothing listens; the browser itself refuses it too.
    let message = failure_of(|| browser.navigate("http://127.0.0.1:9/"));
    assert!(started.elapsed() < HANGS, "it waits for no limit");
    assert!(message.starts_with(HELPER), "{message}");
    assert!(message.contains("http://127.0.0.1:9/"), "{message}");
    assert!(message.contains("net::ERR_"), "{message}");
}

/// A script that throws is the page's failure; one without an answer can be either's, so the
/// helper's message names it.
#[test]
fn a_failure_says_whose_it_is() {
    let mut browser = crate::browser::Browser::blank(800, 600);
    let thrown = failure_of(|| browser.eval("throw new Error('of the page')"));
    assert!(!thrown.contains(HELPER), "{thrown}");
    assert!(thrown.contains("of the page"), "{thrown}");

    browser.limit = Duration::from_millis(500);
    let script = "new Promise(() => {})";
    let silent = failure_of(|| browser.eval(script));
    assert!(silent.starts_with(HELPER), "{silent}");
    assert!(silent.contains(script), "{silent}");

    browser.limit = HANGS;
    assert_eq!(
        browser.eval("1 + 1"),
        Json::Number("2".into()),
        "it goes on"
    );
}

/// An error thrown while the page takes a message does not reach the script that pushed it, and is
/// told by `uncaught`.
#[test]
fn an_error_the_page_does_not_catch_is_told() {
    let mut page = Page::open(Opening::new(shack_base(), station_base(StationLetter::A)));
    assert_eq!(page.uncaught(), Vec::<String>::new(), "none at the opening");
    page.eval(
        "__wsjtRust.records.sockets[0].addEventListener('message', \
         () => { throw new Error('while it takes a message'); })",
    );
    page.shack(vec![ShackValue::SliceCount(1)]);
    page.settle();
    let told = page.uncaught();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("while it takes a message"), "{told:?}");
}

/// The child of the test below: a page test that fails after the page threw an error.
#[test]
#[ignore = "the child process of a_failing_page_test_tells_what_the_page_shows"]
fn a_page_test_fails_in_a_child_process() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let mut page = Page::open(Opening::new(shack_base(), station_base(StationLetter::A)));
    page.eval(
        "__wsjtRust.records.sockets[0].addEventListener('message', \
         () => { throw new Error('while it takes a message'); })",
    );
    page.shack(vec![ShackValue::SliceCount(1)]);
    page.settle();
    panic!("the test fails");
}

/// The output of a failing page test names what the page shows, its fields and the errors it did not
/// catch, whichever test it is.
#[test]
fn a_failing_page_test_tells_what_the_page_shows() {
    let output = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args([
            "--exact",
            "self_tests::a_page_test_fails_in_a_child_process",
            "--ignored",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("the child test runs");
    let told = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(told.contains("1 failed"), "the child test fails:\n{told}");
    let (_, page) = told
        .split_once("the page at the failure: ")
        .unwrap_or_else(|| panic!("the page is told:\n{told}"));
    for part in [
        "\"act\":\"set_special_activity\"",
        "\"RTTY Roundup\"",
        "\"disabled\":false",
        "while it takes a message",
    ] {
        assert!(page.contains(part), "{part} is told:\n{told}");
    }
}

/// Holds a new file of the folder open without sharing it, so that Windows refuses its removal.
fn held_file(folder: &std::path::Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(folder.join("held"))
        .expect("a file of the folder")
}

/// A folder in use is tried again until it is let go, far longer than a moment.
#[test]
fn a_folder_in_use_goes_once_it_is_let_go() {
    let folder = OwnDirectory::new("in-use");
    let path = folder.0.clone();
    let file = held_file(&path);
    let holder = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        drop(file);
    });
    drop(folder);
    assert!(!path.exists(), "the folder is gone");
    holder.join().expect("the file is let go");
}

/// The last resort of a removal names the folder and the error of Windows, and panics nothing.
#[test]
fn a_folder_never_let_go_is_named_by_the_helper() {
    let folder = OwnDirectory::new("never-let-go");
    let file = held_file(&folder.0);
    let message = remove(&folder.0, Duration::from_millis(300)).expect_err("it is in use");
    assert!(message.starts_with(HELPER), "{message}");
    assert!(
        message.contains(&folder.0.display().to_string()),
        "{message}"
    );
    assert!(message.contains("os error"), "{message}");
    drop(file);
}

/// The variable of a child process of the tests below, and the start of its report of the profile.
const CHILD: &str = "WSJT_RUST_UI_BROWSER_CHILD";
const PROFILE: &str = "PROFILE|";

/// The processes, other than the asking PowerShell, whose command line names this text.
fn processes_naming(text: &str) -> usize {
    let script = format!(
        "@(Get-CimInstance Win32_Process | Where-Object {{ $_.ProcessId -ne $PID -and \
         $_.CommandLine -like '*{text}*' }}).Count"
    );
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .expect("PowerShell runs");
    let count = String::from_utf8_lossy(&output.stdout);
    count.trim().parse().unwrap_or_else(|_| {
        let error = String::from_utf8_lossy(&output.stderr);
        panic!("a count of processes: {count:?}, {error}")
    })
}

/// The child of the test below: it starts a browser, reports its profile and waits to be killed.
#[test]
#[ignore = "the child process of a_browser_ends_with_its_killed_test_process"]
fn a_browser_waits_in_a_child_process() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let server = crate::server::Server::start();
    let browser = crate::browser::Browser::start(&server.url(), 800, 600);
    println!("\n{PROFILE}{}", browser.profile().display());
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// A test process that is killed, and so does not unwind, leaves no process of its browser.
#[test]
fn a_browser_ends_with_its_killed_test_process() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    let mut child = Command::new(std::env::current_exe().expect("the test binary"))
        .args([
            "--exact",
            "self_tests::a_browser_waits_in_a_child_process",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the child test runs");
    let report = BufReader::new(child.stdout.take().expect("the child's output"));
    let profile = report
        .lines()
        .map_while(Result::ok)
        .find_map(|line| line.strip_prefix(PROFILE).map(std::path::PathBuf::from));
    let Some(profile) = profile else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("the child's browser starts");
    };
    let _removed = OwnDirectory(profile.clone());
    let name = profile
        .file_name()
        .expect("the profile's name")
        .to_string_lossy()
        .into_owned();
    let before = processes_naming(&name);
    child.kill().expect("the child is killed");
    child.wait().expect("the child ends");
    assert!(before > 0, "the browser of {name} runs before the kill");
    let started = Instant::now();
    loop {
        let left = processes_naming(&name);
        if left == 0 {
            return;
        }
        assert!(
            started.elapsed() < HANGS,
            "{left} processes of the browser of {name} are left after the kill"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The numbers N of the browsers of this test process whose processes run now, read from the
/// command lines of the PC's processes (`--user-data-dir=...wsjt-rust-ui-browser-<pid>-N`).
fn browsers_running() -> std::collections::BTreeSet<u64> {
    let mark = format!("wsjt-rust-ui-browser-{}-", std::process::id());
    let script = format!(
        "Get-CimInstance Win32_Process | Where-Object {{ $_.ProcessId -ne $PID -and \
         $_.CommandLine -like '*{mark}*' }} | ForEach-Object {{ $_.CommandLine }}"
    );
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .expect("PowerShell runs");
    let lines = String::from_utf8_lossy(&output.stdout).into_owned();
    lines
        .split(mark.as_str())
        .skip(1)
        .filter_map(|after| {
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}

/// The folders a browser makes in the temporary directory of the test process.
fn browser_temporaries() -> Vec<String> {
    const MADE: [&str; 4] = [
        "msedge_url_fetcher",
        "msedge_chrome_Unpacker",
        "scoped_dir",
        "Importer_",
    ];
    let entries = std::fs::read_dir(std::env::temp_dir()).expect("the temporary directory");
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| MADE.iter().any(|made| name.starts_with(made)))
        .collect();
    names.sort();
    names
}

/// Twice as many tests as AT_ONCE start a browser at once, one of them fails while its browser
/// runs: never more than AT_ONCE browsers of the process run, and each browser leaves no process
/// and no folder, its temporary folders included. They run in a child process with a temporary
/// directory of its own, where no other program of the PC makes a folder.
#[test]
fn at_most_at_once_browsers_run_and_each_leaves_nothing() {
    let temporary = OwnDirectory::new("temp");
    let output = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args([
            "--exact",
            "self_tests::browsers_run_at_once_in_a_child_process",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .env("TEMP", &temporary.0)
        .env("TMP", &temporary.0)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("the child test runs");
    let told = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "the child test fails:\n{told}");
    assert!(told.contains("1 passed"), "the child test ran:\n{told}");
    assert!(!told.contains(HELPER), "a clean-up left something:\n{told}");
}

/// The child of the test above.
#[test]
#[ignore = "the child process of at_most_at_once_browsers_run_and_each_leaves_nothing"]
fn browsers_run_at_once_in_a_child_process() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc};

    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let server = crate::server::Server::start();
    let url = server.url();
    let done = Arc::new(AtomicBool::new(false));
    let sampler = {
        let done = done.clone();
        std::thread::spawn(move || {
            // One reading takes long under load and joins several moments: it may name a browser
            // that ended while it read beside the one that took its turn. Each number is given
            // once, so a browser in two readings in a row ran at the moment between them.
            let mut most = 0;
            let mut before = browsers_running();
            let mut seen = !before.is_empty();
            while !done.load(Ordering::SeqCst) {
                let now = browsers_running();
                most = most.max(before.intersection(&now).count());
                seen |= !now.is_empty();
                before = now;
            }
            (seen, most)
        })
    };
    let (profiles, given) = mpsc::channel();
    let tests: Vec<_> = (0..2 * crate::browser::AT_ONCE)
        .map(|n| {
            let (url, profiles) = (url.clone(), profiles.clone());
            std::thread::spawn(move || {
                let browser = crate::browser::Browser::start(&url, 800, 600);
                let profile = browser.profile().to_path_buf();
                assert!(profile.join("Temp").is_dir(), "its temporary folder");
                profiles.send(profile).expect("the profile is told");
                std::thread::sleep(Duration::from_secs(3));
                assert!(n != 0, "the test that fails while its browser runs");
                drop(browser);
            })
        })
        .collect();
    drop(profiles);
    let failed = tests
        .into_iter()
        .map(|test| test.join().is_err())
        .filter(|&failed| failed)
        .count();
    done.store(true, Ordering::SeqCst);
    let (seen, most) = sampler.join().expect("the sampler");
    let profiles: Vec<_> = given.iter().collect();
    println!("the most browsers of this process at once: {most}");
    assert_eq!(failed, 1, "one test failed");
    assert_eq!(profiles.len(), 2 * crate::browser::AT_ONCE);
    assert!(seen, "the browsers were seen");
    assert!(
        most <= crate::browser::AT_ONCE,
        "{most} browsers ran at once"
    );
    let numbers: std::collections::BTreeSet<u64> = profiles
        .iter()
        .map(|p| {
            let name = p
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            name.rsplit('-')
                .next()
                .expect("N")
                .parse()
                .expect("a number")
        })
        .collect();
    let left: Vec<_> = browsers_running().intersection(&numbers).copied().collect();
    assert!(
        left.is_empty(),
        "processes of the browsers {left:?} are left"
    );
    let kept: Vec<_> = profiles.iter().filter(|p| p.exists()).collect();
    assert!(kept.is_empty(), "the folders {kept:?} are left");
    let made = browser_temporaries();
    assert!(
        made.is_empty(),
        "the browsers left {made:?} in the temporary directory"
    );
}

/// The page opens with the base values; a self-test of the opening, no VerificationCase.
#[test]
fn the_page_opens_with_the_base_values() {
    let mut page = Page::open(Opening::new(shack_base(), station_base(StationLetter::A)));
    assert_eq!(
        page.eval("__wsjtRust.records.sockets.length"),
        Json::Number("1".into())
    );
    page.shack(vec![ShackValue::SliceCount(1)]);
}
