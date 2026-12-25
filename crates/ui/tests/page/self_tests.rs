//! The self-tests of the helpers and the TestFakes of the page's tests; no VerificationCase.

use std::fs::FileTimes;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant, SystemTime};

use wsjt_rust_ranking::band_picture::{MessageFamily, PayloadFields};
use wsjt_rust_ranking::qso::QSOExchangeKind;
use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::{ShackValue, StationValue};

use crate::browser::{
    member, remove, remove_aborted, string, wait_until, Browser, Making, Missing, OwnDirectory,
    TabEnd, AT_ONCE, HANGS, HELPER,
};
use crate::give::{shack_base, station_base, utc, with_station, T0};
use crate::page::{
    layout, model_integer, page_constant, tab_of, tabs, values_message, Opening, Page,
};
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
    let mut browser = Browser::start(&server.url(), 800, 600);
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
         __wsjtRust.open(); __wsjtRust.push({v: 1}); s.send('{}'); __wsjtRust.lose(); \
         return [got.length, s.readyState, __wsjtRust.records.sent.length]; })()",
    );
    assert_eq!(socket.text(), "[2,3,1]");
    // A socket the page closes tells its end at once or only when the test says so, and brings what
    // the test sends on it all the same; a closed socket does not open.
    let closed = browser.eval(
        "(() => { const f = __wsjtRust; const seen = []; const at = f.records.sockets.length; \
         for (const late of [false, true]) { f.closesLate = late; \
           const s = new f.window.WebSocket('ws://x/ws', 'wsjt-rust.v1'); \
           s.onclose = () => seen.push('c'); s.onmessage = () => seen.push('m'); \
           s.close(); s.close(); seen.push(s.readyState); } \
         f.pushTo(at + 1, {v: 1}); f.closed(at + 1); \
         for (const refused of [() => f.closed(at + 1), () => f.open(), () => f.push({v: 1})]) { \
           try { refused(); seen.push('taken'); } catch (e) { seen.push('x'); } } \
         f.closesLate = false; return seen.join(''); })()",
    );
    assert_eq!(closed, string("c32mcxxx"));
    // Timers held back run late, each once; `newSocket` stops at the moment a socket is begun.
    let late = browser.eval(
        "(() => { const f = __wsjtRust; const w = f.window; const seen = []; const from = f.clock.now; \
         w.setTimeout(() => { seen.push(f.clock.now - from); \
           w.setTimeout(() => seen.push(f.clock.now - from), 10); }, 10); \
         f.clock.late(50); f.clock.advance(10); \
         w.setTimeout(() => new w.WebSocket('ws://x/ws', 'wsjt-rust.v1'), 70); \
         w.setTimeout(() => seen.push('beyond'), 71); \
         f.newSocket(); seen.push(f.clock.now - from); f.clock.advance(1); \
         try { f.newSocket(); } catch (e) { seen.push('none'); } return seen.join(' '); })()",
    );
    assert_eq!(late, string("50 60 130 beyond none"));
    let window = browser.eval(
        "(() => { const w = __wsjtRust.browser.openWindow('B', null); const ok = w.document.body !== null; \
         w.close(); return [ok, __wsjtRust.records.windows[0].closed]; })()",
    );
    assert_eq!(window.text(), "[true,true]");
}

/// A script under way while the page loads itself again: one that only reads is asked of the new
/// page, any other fails.
#[test]
fn a_reading_script_is_asked_again_of_a_page_that_loads_itself_again() {
    let server = crate::server::Server::start();
    let mut browser = Browser::start(&server.url(), 800, 600);
    let leaves = |name: &str| {
        format!(
            "sessionStorage.{name} ? 7 : (sessionStorage.{name} = 1, location.reload(), \
             new Promise(() => {{}}))"
        )
    };
    assert_eq!(browser.read(&leaves("first")), Json::Number("7".into()));
    let message = failure_of(|| browser.eval(&leaves("second")));
    assert!(message.starts_with(HELPER), "{message}");
}

/// The time that passes moves with the timers, and only when the clock is stepped.
#[test]
fn the_time_that_passes_moves_with_the_timers() {
    let server = crate::server::Server::start();
    let mut browser = Browser::start(&server.url(), 800, 600);
    let read = browser.eval(
        "(() => { const w = __wsjtRust.window; const at = []; const look = () => at.push(w.performance.now()); \
         look(); w.setTimeout(look, 40); __wsjtRust.clock.advance(100); look(); return at; })()",
    );
    assert_eq!(read.text(), "[0,40,100]");
}

/// The answers to `settings.` messages: none before the opening is whole, then the last one asked
/// for with the values the shack has then, at once or once let go; the changes of a tab only while
/// it is open, and none after `settings.off` or on a new socket.
#[test]
fn the_fake_of_the_link_gives_the_values_of_the_open_tab() {
    let server = crate::server::Server::start();
    let mut browser = Browser::start(&server.url(), 800, 600);
    let got = browser.eval(
        "(async () => { const f = __wsjtRust; const got = []; \
         const next = () => { const s = new f.window.WebSocket('ws://x/ws', 'p'); \
           s.onmessage = (e) => { const m = JSON.parse(e.data); \
             got.push([m.type, m.id, m.section, m.values && m.values.a].join('/')); }; f.open(); return s; }; \
         const ask = async (s, type, id) => { s.send(JSON.stringify({v: 1, type, id})); await null; await null; }; \
         const mark = (text) => got.push(text); \
         f.pushTab('one', {a: 1}); \
         let s = next(); await ask(s, 'settings.one', 4); mark('before'); f.push({type: 'values.whole'}); \
         f.pushTab('one', {a: 2}); f.pushTab('two', {a: 3}); mark('other'); \
         f.holdTabs = true; await ask(s, 'settings.one', 5); await ask(s, 'settings.two', 6); \
         mark('held'); f.answerTab(); f.answerTab(); f.holdTabs = false; \
         await ask(s, 'settings.off', 7); f.pushTab('two', {a: 4}); mark('off'); \
         await ask(s, 'settings.two', 8); f.lose(); s = next(); f.push({type: 'values.whole'}); \
         f.pushTab('two', {a: 5}); mark('new'); return got; })()",
    );
    let expected = [
        "before",
        "values.whole///",
        "settings.subscription/4/one/1",
        "values///2",
        "other",
        "held",
        "settings.subscription/6/two/3",
        "settings.subscription/7/off/",
        "off",
        "settings.subscription/8/two/4",
        "values.whole///",
        "new",
    ];
    assert_eq!(
        got,
        Json::Array(expected.iter().map(|t| string(t)).collect())
    );
}

/// The list of radios is answered as scripted, and after that as it is.
#[test]
fn the_fake_of_the_link_answers_the_list_of_radios_as_scripted() {
    let server = crate::server::Server::start();
    let mut browser = Browser::start(&server.url(), 800, 600);
    let got = browser.eval(
        "(async () => { const f = __wsjtRust; const get = () => f.window.fetch('/shack/radio_list'); \
         f.answer('radio_list', {fail: true}); f.answer('radio_list', {hold: true, then: {status: 200, body: 7}}); \
         const got = []; await get().catch(() => got.push('failed')); \
         const held = get().then(async (r) => got.push(await r.json())); await null; got.push('held'); \
         f.release(); await held; got.push((await (await get()).json()).radio_list.length); return got; })()",
    );
    assert_eq!(got.text(), "[\"failed\",\"held\",7,0]");
}

/// The tabs and their values are read from ShackSettingsSection; every other value is given at the
/// opening.
#[test]
fn the_tabs_and_their_values_are_read_from_the_sysml_model() {
    use wsjt_rust_ui::ShackValueName as Name;
    let names: Vec<&str> = tabs().iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names[0], "shack");
    assert_eq!(names[3], "wanted_and_contests");
    assert_eq!(tab_of(Name::RetainQsoComment), Some("shack"));
    assert_eq!(tab_of(Name::Finding), Some("radio"));
    assert_eq!(tab_of(Name::EnableAp), Some("operating"));
    assert_eq!(tab_of(Name::StrategiesRevision), Some("strategies"));
    assert_eq!(tab_of(Name::DisplaySettings), None);
    assert_eq!(tab_of(Name::WantedList), None);
    assert_eq!(tab_of(Name::Radio), None);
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
    let mut browser = Browser::blank(800, 600);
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
    let mut browser = Browser::blank(800, 600);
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
    let mut browser = Browser::blank(800, 600);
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
fn held_file(folder: &Path) -> std::fs::File {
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

/// The variable of a child process of the tests here, and the start of its report of the profile.
const CHILD: &str = "WSJT_RUST_UI_BROWSER_CHILD";
const PROFILE: &str = "PROFILE|";

/// Whether this process is a child process of a test here.
fn is_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

/// One ignored test of this file in a child process, whose Edge no other test shares. It has a
/// temporary directory of its own, where no other program of the PC makes a folder.
fn child(test: &str, temporary: &OwnDirectory) -> Command {
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args([
            "--exact",
            &format!("self_tests::{test}"),
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .env("TEMP", &temporary.0)
        .env("TMP", &temporary.0)
        .stdin(Stdio::null());
    command
}

/// Runs this child to its end and gives its output; `result` is what libtest counts.
fn child_ends(test: &str, temporary: &OwnDirectory, result: &str) -> String {
    let output = child(test, temporary).output().expect("the child runs");
    let told = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(told.contains(result), "{test}, {result}:\n{told}");
    told
}

/// The processes, other than the asking PowerShell, whose command line names this folder, each by its
/// number and its program. A longer name that begins with it is another folder's.
fn processes_naming(folder: &str) -> Vec<String> {
    let script = format!(
        "Get-CimInstance Win32_Process | Where-Object {{ $_.ProcessId -ne $PID -and \
         $_.CommandLine -match ([regex]::Escape('{folder}') + '(?![\\w.-])') }} | \
         ForEach-Object {{ [string]$_.ProcessId + ' ' + $_.Name }}; 'END'"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .expect("PowerShell runs");
    let told = String::from_utf8_lossy(&output.stdout);
    let Some(listed) = told.trim_end().strip_suffix("END") else {
        let error = String::from_utf8_lossy(&output.stderr);
        panic!("a list of processes: {told:?}, {error}")
    };
    listed.lines().map(str::to_owned).collect()
}

/// Waits until no process names this folder; else the failure names each that is left.
fn wait_for_no_process_of(folder: &Path) {
    let name = name_of(folder);
    let what = format!("the end of the processes that name {name}");
    wait_until(&what, HANGS, Duration::from_millis(200), || {
        let left = processes_naming(&name);
        if left.is_empty() {
            Ok(())
        } else {
            Err(Missing::Yet(left.join(", ")))
        }
    })
    .unwrap_or_else(|message| panic!("{message}"));
}

/// A process is found by the whole name of its folder, at the end of its argument or before a
/// separator, and not by a shorter name that its folder's begins with.
#[test]
fn a_process_is_found_by_the_whole_name_of_its_folder() {
    let shorter = format!("wsjt-rust-ui-named-{}-1", std::process::id());
    let own = format!("{shorter}0");
    // Each waits for its input, which ends at the latest with this test.
    let mut processes = [format!("C:\\{own}"), format!("C:\\{own}\\Temp")].map(|argument| {
        Command::new("findstr")
            .arg(argument)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .expect("a process")
    });
    let [mut by_own, by_shorter] = [&own, &shorter].map(|name| processes_naming(name));
    let mut started = processes
        .each_ref()
        .map(|process| format!("{} findstr.exe", process.id()));
    for process in &mut processes {
        process.kill().expect("it is killed");
        process.wait().expect("it ends");
    }
    by_own.sort();
    started.sort();
    assert_eq!(by_own, started, "by its own name");
    assert_eq!(by_shorter, Vec::<String>::new(), "by the shorter one");
}

/// The last step of a path, by which the processes of its browser are found.
fn name_of(folder: &Path) -> String {
    let name = folder.file_name().expect("a name");
    name.to_string_lossy().into_owned()
}

/// The children of this temporary directory have ended: the processes of their browsers end too, and
/// nothing is in it.
fn assert_nothing_left(temporary: &OwnDirectory) {
    wait_for_no_process_of(&temporary.0);
    let left: Vec<_> = std::fs::read_dir(&temporary.0)
        .expect("the temporary directory")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert!(left.is_empty(), "{left:?} are left");
}

/// The child process of the tests below that kill it or let it go on.
#[test]
#[ignore = "a child process of the tests of a killed test process"]
fn a_browser_waits_in_a_child_process() {
    if !is_child() {
        return;
    }
    let server = crate::server::Server::start();
    let browser = Browser::start(&server.url(), 800, 600);
    let profile = browser.profile().to_path_buf();
    println!("\n{PROFILE}{}", profile.display());
    std::io::stdin()
        .read_line(&mut String::new())
        .expect("the word to go on");
    drop(browser);
    let mut next = Browser::start(&server.url(), 800, 600);
    assert_eq!(next.profile(), profile, "the same Edge");
    assert_eq!(next.eval("1 + 1"), Json::Number("2".into()));
}

/// That child, whose browser runs. It is killed at the latest when this is dropped.
struct Waiting {
    process: Child,
    output: BufReader<ChildStdout>,
    profile: PathBuf,
}

impl Waiting {
    fn start(temporary: &OwnDirectory) -> Self {
        let mut process = child("a_browser_waits_in_a_child_process", temporary)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the child runs");
        let output = BufReader::new(process.stdout.take().expect("the child's output"));
        let mut waiting = Waiting {
            process,
            output,
            profile: PathBuf::new(),
        };
        let mut line = String::new();
        while waiting.output.read_line(&mut line).expect("a line") > 0 {
            if let Some(profile) = line.trim_end().strip_prefix(PROFILE) {
                waiting.profile = profile.into();
                return waiting;
            }
            line.clear();
        }
        panic!("the child's browser starts");
    }

    /// Kills the child, which so does not unwind, and waits until its browser has ended.
    fn kill(mut self) {
        let name = name_of(&self.profile);
        let before = processes_naming(&name);
        self.process.kill().expect("the child is killed");
        self.process.wait().expect("the child ends");
        assert!(
            !before.is_empty(),
            "the browser of {name} runs before the kill"
        );
        wait_for_no_process_of(&self.profile);
    }

    /// Lets the child go on to its end, which it reaches without a failure.
    fn go_on(mut self) {
        let mut input = self.process.stdin.take().expect("the child's input");
        writeln!(input, "go on").expect("the child takes it");
        let mut told = String::new();
        self.output.read_to_string(&mut told).expect("its output");
        let ended = self.process.wait().expect("the child ends");
        assert!(ended.success(), "the child fails:\n{told}");
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// A test process that is killed, and so does not unwind, leaves no process of its browser.
#[test]
fn a_browser_ends_with_its_killed_test_process() {
    let temporary = OwnDirectory::new("temp");
    Waiting::start(&temporary).kill();
}

/// The folder a killed test process leaves goes with the next run, which leaves the folder of a run
/// beside it alone.
#[test]
fn the_next_run_removes_the_folder_of_an_aborted_run_alone() {
    let temporary = OwnDirectory::new("temp");
    let going = Waiting::start(&temporary);
    let mark = going.profile.join("mark");
    std::fs::write(&mark, "of the run beside").expect("a file of its folder");
    let aborted = Waiting::start(&temporary);
    let folder = aborted.profile.clone();
    aborted.kill();
    assert!(folder.exists(), "the killed one leaves its folder");

    let told = child_ends(PASSES, &temporary, "1 passed");
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
    assert!(!folder.exists(), "the next run removes it");
    assert!(mark.exists(), "the folder of the run beside is untouched");
    going.go_on();
    assert_nothing_left(&temporary);
}

/// Of the folders in a directory, only those go that are a browser's, whose test process has ended
/// and in which no file is open. A later process may have the number of the one that ended.
#[test]
fn only_a_browser_folder_nobody_uses_is_an_aborted_one() {
    let within = OwnDirectory::new("aborted");
    let folder = |name: String| {
        let path = within.0.join(name);
        std::fs::create_dir(&path).expect("a folder");
        std::fs::write(path.join("kept"), "whole").expect("a file");
        path
    };
    // Kept to the end, so that Windows gives its number to no other process.
    let mut ended = Command::new("cmd")
        .args(["/C", "exit"])
        .spawn()
        .expect("a process");
    ended.wait().expect("it ends");
    let (ended_id, own_id) = (ended.id(), std::process::id());

    let aborted = folder(format!("wsjt-rust-ui-browser-{ended_id}-0"));
    let number_given_again = folder(format!("wsjt-rust-ui-browser-{own_id}-1000000"));
    let long_ago = SystemTime::now() - Duration::from_secs(1_000_000);
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(&number_given_again)
        .and_then(|opened| opened.set_times(FileTimes::new().set_created(long_ago)))
        .expect("an older folder");
    let others = [
        folder(format!("wsjt-rust-ui-browser-{own_id}-1000001")),
        folder(format!("wsjt-rust-ui-temp-{ended_id}-0")),
        folder(format!("wsjt-rust-ui-browser-{ended_id}")),
        folder(format!("wsjt-rust-ui-browser-{ended_id}-0-copy")),
        folder(format!("wsjt-rust-browser-{ended_id}-0")),
    ];
    let used = folder(format!("wsjt-rust-ui-browser-{ended_id}-1"));
    let file = std::fs::File::open(used.join("kept")).expect("its file");

    let failures = remove_aborted(&within.0, Duration::from_millis(300));
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].starts_with(HELPER), "{failures:?}");
    assert!(
        failures[0].contains(&used.display().to_string()),
        "{failures:?}"
    );
    assert!(!aborted.exists(), "its test process has ended");
    assert!(!number_given_again.exists(), "its number is another's now");
    for other in others.iter().chain([&used]) {
        assert!(other.join("kept").exists(), "{} stays", other.display());
    }

    drop(file);
    assert_eq!(remove_aborted(&within.0, HANGS), Vec::<String>::new());
    assert!(!used.exists(), "nobody uses it any more");
    assert_eq!(
        std::fs::read_dir(&within.0).expect("the folders").count(),
        others.len(),
        "nothing else is left"
    );
}

/// The children of the test below: a test process whose test passes, and one whose test fails.
const PASSES: &str = "a_test_passes_in_a_child_process";
const FAILS: &str = "a_test_fails_in_a_child_process";

fn a_browser_is_used() {
    let server = crate::server::Server::start();
    let browser = Browser::start(&server.url(), 800, 600);
    println!("\n{PROFILE}{}", browser.profile().display());
}

#[test]
#[ignore = "a child process of a_test_process_that_ends_leaves_nothing"]
fn a_test_passes_in_a_child_process() {
    if is_child() {
        a_browser_is_used();
    }
}

#[test]
#[ignore = "a child process of a_test_process_that_ends_leaves_nothing"]
fn a_test_fails_in_a_child_process() {
    if is_child() {
        a_browser_is_used();
        panic!("the test fails");
    }
}

/// A test process that ends by itself leaves no process of its browser and no folder, the browser's
/// temporary folders included. It ends another way where a test failed.
#[test]
fn a_test_process_that_ends_leaves_nothing() {
    for (test, result) in [(PASSES, "1 passed"), (FAILS, "1 failed")] {
        let temporary = OwnDirectory::new("temp");
        let told = child_ends(test, &temporary, result);
        let profile = format!("{PROFILE}{}", temporary.0.display());
        assert!(told.contains(&profile), "its browser ran:\n{told}");
        assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
        assert_nothing_left(&temporary);
    }
}

/// Two tests at once on the same origin: each reads what it keeps itself, and nothing of the other.
#[test]
fn two_tests_at_once_see_nothing_of_each_others_storage() {
    let server = crate::server::Server::start();
    let mut tests = ["one", "two"].map(|name| (name, Browser::start(&server.url(), 800, 600)));
    for (name, browser) in &mut tests {
        browser.eval(&format!(
            "localStorage.setItem('{name}', 'local'); sessionStorage.setItem('{name}', 'session'); \
             document.cookie = '{name}=cookie; path=/'; true"
        ));
    }
    for (name, browser) in &mut tests {
        let load = browser.navigate(&server.url());
        browser.wait_loaded(&load);
        let kept = browser.eval(
            "[JSON.stringify(localStorage), JSON.stringify(sessionStorage), document.cookie].join()",
        );
        let own = format!("{{\"{name}\":\"local\"}},{{\"{name}\":\"session\"}},{name}=cookie");
        assert_eq!(kept, string(&own));
    }
}

/// The child of the test below.
#[test]
#[ignore = "the child process of a_failed_test_leaves_no_context_and_no_window"]
fn a_test_with_a_window_fails_in_a_child_process() {
    if !is_child() {
        return;
    }
    let server = crate::server::Server::start();
    let mut beside = Browser::blank(800, 600);
    let (tell, told) = mpsc::channel();
    let url = server.url();
    let test = std::thread::spawn(move || {
        let mut browser = Browser::start(&url, 800, 600);
        let context = browser.context().to_owned();
        browser.eval("window.open('', 'opened', 'popup,width=300,height=200'); true");
        wait_until(
            "the window",
            HANGS,
            Duration::from_millis(50),
            || match browser.page_windows(&context) {
                2 => Ok(()),
                windows => Err(Missing::Yet(format!("{windows} windows"))),
            },
        )
        .unwrap_or_else(|message| panic!("{message}"));
        tell.send(context).expect("the context is told");
        panic!("the test fails");
    });
    let context = told.recv().expect("the page opened its window");
    assert!(test.join().is_err(), "the test failed");
    wait_until("its removal", HANGS, Duration::from_millis(50), || {
        let (contexts, windows) = (beside.contexts(), beside.page_windows(&context));
        if !contexts.contains(&context) && windows == 0 {
            Ok(())
        } else {
            Err(Missing::Yet(format!("{contexts:?}, {windows} windows")))
        }
    })
    .unwrap_or_else(|message| panic!("{message}"));
    assert_eq!(beside.contexts(), [beside.context()], "the other test's");
}

/// The context of a test that fails goes with it, and with it the window its page opened.
#[test]
fn a_failed_test_leaves_no_context_and_no_window() {
    let temporary = OwnDirectory::new("temp");
    let told = child_ends(
        "a_test_with_a_window_fails_in_a_child_process",
        &temporary,
        "1 passed",
    );
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
}

/// The child of the test below. Every test holds its context until AT_ONCE were seen at once, and a
/// while longer, in which one too many would show.
#[test]
#[ignore = "the child process of at_most_at_once_contexts_are_open_in_one_edge"]
fn tests_run_at_once_in_a_child_process() {
    if !is_child() {
        return;
    }
    let server = crate::server::Server::start();
    let most = Arc::new(AtomicUsize::new(0));
    let (tell, told) = mpsc::channel();
    let tests: Vec<_> = (0..2 * AT_ONCE)
        .map(|n| {
            let (url, most, tell) = (server.url(), most.clone(), tell.clone());
            std::thread::spawn(move || {
                let mut browser = Browser::start(&url, 800, 600);
                let profile = browser.profile().to_path_buf();
                assert!(profile.join("Temp").is_dir(), "its temporary folder");
                tell.send(profile).expect("the profile is told");
                let mut look = || most.fetch_max(browser.contexts().len(), Ordering::SeqCst);
                let what = format!("{AT_ONCE} contexts at once");
                wait_until(&what, HANGS, Duration::from_millis(20), || {
                    look();
                    match most.load(Ordering::SeqCst) {
                        seen if seen >= AT_ONCE => Ok(()),
                        seen => Err(Missing::Yet(format!("{seen}"))),
                    }
                })
                .unwrap_or_else(|message| panic!("{message}"));
                let held = Instant::now();
                while held.elapsed() < Duration::from_secs(1) {
                    look();
                }
                assert!(n != 0, "the test that fails while its context is open");
            })
        })
        .collect();
    drop(tell);
    let failed = tests
        .into_iter()
        .map(|test| test.join().is_err())
        .filter(|&failed| failed)
        .count();
    assert_eq!(failed, 1, "one test failed");
    assert_eq!(most.load(Ordering::SeqCst), AT_ONCE, "contexts at once");
    let profiles: Vec<_> = told.iter().collect();
    assert_eq!(profiles.len(), 2 * AT_ONCE);
    assert!(
        profiles.iter().all(|profile| *profile == profiles[0]),
        "one Edge: {profiles:?}"
    );
    let mut last = Browser::blank(800, 600);
    assert_eq!(last.contexts(), [last.context()], "the others are removed");
}

/// Twice as many tests as AT_ONCE at once, one of them failing, use one Edge and never have more than
/// AT_ONCE contexts open, and leave nothing.
#[test]
fn at_most_at_once_contexts_are_open_in_one_edge() {
    let temporary = OwnDirectory::new("temp");
    let test = "tests_run_at_once_in_a_child_process";
    let told = child_ends(test, &temporary, "1 passed");
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
    assert_nothing_left(&temporary);
}

/// The child of the test below.
#[test]
#[ignore = "the child process of after_edge_is_killed_the_next_test_has_a_new_one"]
fn edge_is_killed_in_a_child_process() {
    if !is_child() {
        return;
    }
    let server = crate::server::Server::start();
    let mut before = PathBuf::new();
    // The next test works, in another Edge, and the folder of the one before is gone.
    let mut next_test = || {
        let mut browser = Browser::start(&server.url(), 800, 600);
        assert_eq!(browser.eval("1 + 1"), Json::Number("2".into()));
        assert_ne!(browser.profile(), before, "a new Edge");
        assert!(!before.exists(), "the folder of the ended Edge is gone");
        before = browser.profile().to_path_buf();
        browser
    };

    let browser = next_test();
    let edge = browser.edge();
    drop(browser);
    edge.crash();
    drop(edge);

    let mut browser = next_test();
    let edge = browser.edge();
    let killer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        edge.crash();
    });
    let message = failure_of(|| browser.eval("new Promise(() => {})"));
    assert!(message.starts_with(HELPER), "{message}");
    assert!(message.contains("the browser has ended"), "{message}");
    killer.join().expect("the kill");
    drop(browser);
    drop(next_test());

    // Edge goes while a context is made: once, and also the second time.
    let mut kills = 0;
    let mut browser = Browser::made(800, 600, |making| {
        if let Making::Context(edge) = making {
            kills += 1;
            if kills == 1 {
                edge.crash();
            }
        }
    });
    assert_eq!(browser.eval("1 + 1"), Json::Number("2".into()));
    drop(browser);
    assert_eq!(kills, 2, "all is made once more");
    let message = failure_of(|| {
        Browser::made(800, 600, |making| {
            if let Making::Context(edge) = making {
                edge.crash();
            }
        })
    });
    assert!(message.starts_with(HELPER), "{message}");
    drop(next_test());
}

/// The child of the test below.
#[test]
#[ignore = "the child process of a_render_process_that_ends_is_told_at_once"]
fn a_render_process_ends_in_a_child_process() {
    if !is_child() {
        return;
    }
    let server = crate::server::Server::start();
    for (how, cause) in [
        (TabEnd::Crash, "the tab's render process has crashed"),
        (TabEnd::Exit, "the tab is detached: Render process gone."),
    ] {
        println!("{how:?}: once while the context is made");
        let mut tabs = 0;
        let mut browser = Browser::made(800, 600, |making| {
            if let Making::Tab(browser) = making {
                tabs += 1;
                if tabs == 1 {
                    browser.end_tab(how);
                }
            }
        });
        assert_eq!(browser.eval("1 + 1"), Json::Number("2".into()));
        assert_eq!(tabs, 2, "all is made once more");
        drop(browser);

        println!("{how:?}: each time while the context is made");
        let mut tabs = 0;
        let message = failure_of(|| {
            Browser::made(800, 600, |making| {
                if let Making::Tab(browser) = making {
                    tabs += 1;
                    browser.end_tab(how);
                }
            })
        });
        assert!(message.starts_with(HELPER), "{message}");
        assert!(message.contains(cause), "{message}");
        assert_eq!(tabs, 2, "once more and no further");

        println!("{how:?}: after Edge was killed while the same context was made");
        let (mut contexts, mut tabs) = (0, 0);
        let mut browser = Browser::made(800, 600, |making| match making {
            Making::Context(edge) => {
                contexts += 1;
                if contexts == 1 {
                    edge.crash();
                }
            }
            Making::Tab(browser) => {
                tabs += 1;
                if tabs == 1 {
                    browser.end_tab(how);
                }
            }
        });
        assert_eq!(browser.eval("1 + 1"), Json::Number("2".into()));
        assert_eq!((contexts, tabs), (3, 2), "each has its own attempt");
        drop(browser);

        println!("{how:?}: once a page is open");
        let mut browser = Browser::start(&server.url(), 800, 600);
        browser.end_tab(how);
        let script = "new Promise(() => {})";
        let answer = failure_of(|| browser.eval(script));
        let event = failure_of(|| browser.wait_event("an event of the tab", |_| false));
        for (message, what) in [(answer, script), (event, "an event of the tab")] {
            assert!(message.starts_with(HELPER), "{message}");
            assert!(message.contains(what), "{message}");
            assert!(message.contains(cause), "{message}");
        }
        // Edge itself goes on, and the context is removed.
        let context = browser.context().to_owned();
        assert_eq!(browser.contexts(), [context]);
        drop(browser);
        let mut next = Browser::blank(800, 600);
        assert_eq!(next.contexts(), [next.context()]);
    }
}

/// A wait for a tab whose render process has ended fails with that cause, whether the browser tells
/// a crash or detaches the tab. While the context is made, all is made once more, also where Edge
/// was killed before; an open page is not opened again. Nothing is left.
#[test]
fn a_render_process_that_ends_is_told_at_once() {
    let temporary = OwnDirectory::new("temp");
    let test = "a_render_process_ends_in_a_child_process";
    child_ends(test, &temporary, "1 passed");
    assert_nothing_left(&temporary);
}

/// A test whose Edge is killed fails as the helper; the next one passes with a new Edge, also where
/// Edge is killed between two tests or while a context is made. Nothing of any Edge is left.
#[test]
fn after_edge_is_killed_the_next_test_has_a_new_one() {
    let temporary = OwnDirectory::new("temp");
    child_ends("edge_is_killed_in_a_child_process", &temporary, "1 passed");
    assert_nothing_left(&temporary);
}

/// The child of the test below.
#[test]
#[ignore = "the child process of after_edge_hangs_the_next_test_has_a_new_one"]
fn edge_hangs_in_a_child_process() {
    if !is_child() {
        return;
    }
    let mut browser = Browser::blank(800, 600);
    let hanging = browser.profile().to_path_buf();
    browser.edge().hang();
    browser.limit = Duration::from_secs(2);
    let message = failure_of(|| browser.eval("1 + 1"));
    assert!(message.starts_with(HELPER), "{message}");
    assert!(!message.contains("the browser has ended"), "{message}");

    // The failed test still has its turn and its Edge.
    let mut next = Browser::blank(800, 600);
    assert_ne!(next.profile(), hanging, "a new Edge");
    assert_eq!(next.eval("1 + 1"), Json::Number("2".into()));
    drop(browser);
    assert!(!hanging.exists(), "the Edge that hangs ends with its test");
    assert_eq!(next.eval("1 + 1"), Json::Number("2".into()), "it goes on");
}

/// A test whose Edge runs but does not answer fails as the helper; the next one passes with a new
/// Edge. Nothing of either is left.
#[test]
fn after_edge_hangs_the_next_test_has_a_new_one() {
    let temporary = OwnDirectory::new("temp");
    child_ends("edge_hangs_in_a_child_process", &temporary, "1 passed");
    assert_nothing_left(&temporary);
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
