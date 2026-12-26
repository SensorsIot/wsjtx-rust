//! The self-tests of the helpers and the TestFakes of the page's tests; no VerificationCase.

use std::cell::Cell;
use std::fs::FileTimes;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetProcessAffinityMask, SetThreadAffinityMask,
    SetThreadPriority, THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_LOWEST, THREAD_PRIORITY_NORMAL,
};
use wsjt_rust_ranking::band_picture::{MessageFamily, PayloadFields};
use wsjt_rust_ranking::qso::QSOExchangeKind;
use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::{ShackValue, StationValue};

use crate::browser::{
    exit, member, object, prioritize, remove, remove_aborted, string, test_name, told_of,
    wait_until, waiting, Browser, Making, Missing, OwnDirectory, TabEnd, AT_ONCE, HANGS, HELPER,
    ORDER,
};
use crate::give::{shack_base, station_base, utc, with_station, T0};
use crate::page::{
    layout, model_integer, page_constant, shack_at, state_of, tab_of, tabs, values_message,
    Opening, Page,
};
use crate::port::{accepted, refused, PORT_ATTEMPTS};
use crate::server::test_index;
use crate::spectrum::bands;
use crate::tc_010_003_waterfall::order_of;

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

/// The ground is the nearest one, and each colour of a text counts once, one that is only of an
/// element without a text not.
#[test]
fn a_look_has_the_nearest_ground_and_the_colours_of_the_texts() {
    use crate::prelude::{look, rgb, theme_look, Look};
    let mut page = Page::open(Opening::new(shack_base(), station_base(StationLetter::A)));
    page.eval(
        "(() => { const add = (to, id, ground, text) => { const e = document.createElement('div'); \
         e.id = id; e.style.backgroundColor = ground; e.style.color = text; to.append(e); return e; }; \
         const outer = add(document.body, 'outer', '#0a0b0c', '#01020a'); \
         const inner = add(outer, 'inner', '', '#04050b'); \
         add(inner, 'one', '', '#07080c').textContent = 'a text'; \
         add(inner, 'two', '', '#07080c').textContent = 'another'; \
         add(inner, 'three', '#ffffff', '#10111c').textContent = 'a third'; })()",
    );
    let expected = Look {
        ground: rgb("#0a0b0c"),
        texts: vec![rgb("#07080c"), rgb("#10111c")],
    };
    assert_eq!(look(&mut page, "#inner"), expected);
    assert_eq!(rgb("#0a0b0c"), "rgb(10, 11, 12)");
    let theme = theme_look(&mut page, "#three");
    assert_eq!(theme.ground, rgb("#0a0b0c"), "what is around it");
    let text = page.eval("getComputedStyle(document.body).color");
    assert_eq!(string(&theme.texts[0]), text, "the text of the page");
}

/// The checks of the layout see what they are for: a box laid over a row and a control, and a control
/// moved out of the window.
#[test]
fn the_checks_notice_what_is_covered_and_what_is_cut_off() {
    use crate::prelude::fit::{give_many_rows, not_whole, rows_seen, Window};
    use crate::prelude::{a, act, part, place, quoted, rows_of};
    let window = Window::Smallest;
    let mut page = window.open();
    give_many_rows(&mut page, T0);
    assert_eq!(not_whole(&mut page, window), Vec::<String>::new());
    let seen = rows_seen(&mut page, window);
    let halt = a(&act("halt_qso"));
    for covered in [
        a(&format!(
            "{} {}",
            part("band_activity"),
            rows_of("received")
        )),
        halt.clone(),
    ] {
        let [left, top, right, bottom] = place(&mut page, &covered);
        let (left, top) = ((left + right) / 2.0 - 2.0, (top + bottom) / 2.0 - 2.0);
        page.eval(&format!(
            "(() => {{ const e = document.createElement('div'); e.className = 'wsjtRustTestCover'; \
             e.style.cssText = 'position: fixed; width: 4px; height: 4px; z-index: 999; left: {left}px; top: {top}px'; \
             document.documentElement.append(e); }})()"
        ));
    }
    assert_eq!(rows_seen(&mut page, window), seen - 1, "one row is covered");
    let wrong = not_whole(&mut page, window);
    assert!(
        matches!(wrong.as_slice(), [one] if one.contains("halt_qso") && one.ends_with("covered")),
        "{wrong:?}"
    );
    page.eval("document.querySelectorAll('.wsjtRustTestCover').forEach((e) => e.remove())");
    page.eval(&format!(
        "__wsjtRust.one({}).style.transform = 'translateX(-3000px)'",
        quoted(&halt)
    ));
    let wrong = not_whole(&mut page, window);
    assert!(
        wrong
            .iter()
            .any(|one| one.contains("halt_qso") && one.ends_with("cut by the window")),
        "{wrong:?}"
    );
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
        .env_remove(ORDER)
        .env("TEMP", &temporary.0)
        .env("TMP", &temporary.0)
        .stdin(Stdio::null());
    command
}

/// Runs this child to its end and gives its output; `result` is what libtest counts.
fn child_ends(test: &str, temporary: &OwnDirectory, result: &str) -> String {
    ends(child(test, temporary), test, result)
}

/// Runs this child of this test to its end.
fn ends(mut child: Command, test: &str, result: &str) -> String {
    let output = child.output().expect("the child runs");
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

/// Waits until no process names this folder; else the message tells each that is left.
fn no_process_of(folder: &Path, limit: Duration) -> Result<(), String> {
    let name = name_of(folder);
    let what = format!("the end of the processes that name {name}");
    wait_until(&what, limit, Duration::from_millis(200), || {
        let left = processes_naming(&name);
        if left.is_empty() {
            return Ok(());
        }
        let numbers: Vec<u32> = left
            .iter()
            .filter_map(|process| process.split(' ').next()?.parse().ok())
            .collect();
        let told = told_of(&numbers);
        Err(Missing::Yet(format!("{}: {told}", left.join(", "))))
    })
}

fn wait_for_no_process_of(folder: &Path) {
    no_process_of(folder, HANGS).unwrap_or_else(|message| panic!("{message}"));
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

/// The failure of the wait for the end of a folder's processes tells of one that still runs all that
/// Windows says of it, and of one that has exited while something holds it, that it has.
#[test]
fn a_process_that_is_left_is_told_with_its_details() {
    let folder = format!("C:\\wsjt-rust-ui-left-{}-0", std::process::id());
    // It waits for its input, which ends at the latest with this test.
    let mut process = Command::new("findstr")
        .arg(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("a process");
    let number = process.id();
    let left = no_process_of(Path::new(&folder), Duration::ZERO);
    process.kill().expect("it is killed");
    process.wait().expect("it ends");

    let message = left.expect_err("it runs");
    assert!(message.starts_with(HELPER), "{message}");
    let me = std::env::current_exe().expect("the test binary");
    let parent = format!("(parent {} {}, ", std::process::id(), name_of(&me));
    let (_, details) = message
        .split_once(&format!(": {number} findstr.exe {parent}"))
        .unwrap_or_else(|| panic!("its number, name and parent: {message}"));
    let (started, threads) = details
        .split_once(" UTC, runs, ")
        .unwrap_or_else(|| panic!("its start, and that it runs: {message}"));
    let time = started.strip_prefix("started ").expect("its start");
    assert_eq!(time.len(), "12:00:07.123".len(), "{message}");
    let threads = threads.strip_suffix(" threads)").expect("its threads");
    assert!(threads.parse::<u32>().is_ok_and(|n| n > 0), "{message}");

    // Its handle, which this test still has, keeps it known.
    let exited = told_of(&[number]);
    assert!(exited.starts_with(&number.to_string()), "{exited}");
    assert!(exited.contains(" UTC, has exited"), "{exited}");
}

/// The report of a job that does not end tells the browser's processes with the same details.
#[test]
fn the_processes_a_browser_still_has_are_told() {
    let browser = Browser::blank(800, 600);
    let told = browser.edge().told();
    assert!(told.starts_with("in the job now: ["), "{told}");
    let own = format!("(parent {} ", std::process::id());
    assert!(told.contains(&own), "its first process: {told}");
    assert!(told.contains(" UTC, runs, "), "{told}");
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

    /// Kills the child, which so does not unwind, and waits until its browser has ended. The killed
    /// child cannot see to it that the end of its browser gets the processor.
    fn kill(mut self) {
        let name = name_of(&self.profile);
        let before = processes_naming(&name);
        self.process.kill().expect("the child is killed");
        self.process.wait().expect("the child ends");
        assert!(
            !before.is_empty(),
            "the browser of {name} runs before the kill"
        );
        let ending: Vec<u32> = before
            .iter()
            .filter_map(|process| process.split(' ').next()?.parse().ok())
            .collect();
        prioritize(|process| ending.contains(&process), THREAD_PRIORITY_NORMAL)
            .expect("the end of the browser gets the processor");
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

/// The body of the page that `ends_tabs` gives.
const GIVEN: &str = "given";

/// The address of a server that ends every render process of the Edge while the first `ends` requests
/// for its page wait for their answer, and answers each later one; and the count of the requests.
fn ends_tabs(mut beside: Browser, ends: usize) -> (String, Arc<AtomicUsize>) {
    let (listener, port) = crate::port::accepted(crate::port::listen);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    std::thread::spawn(move || {
        // A connection is kept, so that nothing but the end of the tab ends the wait.
        let mut waiting = Vec::new();
        for mut stream in listener.incoming().flatten() {
            let mut line = String::new();
            let mut reader = BufReader::new(stream.try_clone().expect("the connection"));
            if reader.read_line(&mut line).is_err() || !line.starts_with("GET / ") {
                continue;
            }
            if count.fetch_add(1, Ordering::SeqCst) < ends {
                beside.renderers().into_iter().for_each(exit);
                waiting.push(stream);
                continue;
            }
            let answer = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{GIVEN}",
                GIVEN.len()
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    (format!("http://127.0.0.1:{port}/"), asked)
}

/// The child of the test below.
#[test]
#[ignore = "the child process of a_tab_that_ends_on_the_way_to_its_first_page_is_made_once_more"]
fn a_tab_ends_on_the_way_to_its_first_page_in_a_child_process() {
    if !is_child() {
        return;
    }
    let (url, asked) = ends_tabs(Browser::blank(800, 600), 1);
    let mut browser = Browser::start(&url, 800, 600);
    assert_eq!(browser.eval("document.body.textContent"), string(GIVEN));
    assert_eq!(asked.load(Ordering::SeqCst), 2, "all is made once more");
    drop(browser);

    let (url, asked) = ends_tabs(Browser::blank(800, 600), usize::MAX);
    let message = failure_of(|| Browser::start(&url, 800, 600));
    assert!(message.starts_with(HELPER), "{message}");
    assert!(message.contains(&url), "{message}");
    assert!(message.contains("Render process gone"), "{message}");
    assert_eq!(asked.load(Ordering::SeqCst), 2, "once more and no further");
}

/// Where the tab's render process ends while its first page is asked for, Edge says only that it gave
/// the page up. The helper finds the cause and makes all once more; the second time it fails with it.
#[test]
fn a_tab_that_ends_on_the_way_to_its_first_page_is_made_once_more() {
    let temporary = OwnDirectory::new("temp");
    let test = "a_tab_ends_on_the_way_to_its_first_page_in_a_child_process";
    child_ends(test, &temporary, "1 passed");
    assert_nothing_left(&temporary);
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

/// Keeps the processors of this mask, one of them at a time, from every thread of a lower priority,
/// until it is dropped.
struct Busy {
    ends: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Busy {
    #[allow(
        unsafe_code,
        reason = "std has nothing for the processors and the priority of a thread"
    )]
    fn keep(processors: usize) -> Self {
        let ends = Arc::new(AtomicBool::new(false));
        let (tell, told) = mpsc::channel();
        let until = ends.clone();
        let thread = std::thread::spawn(move || {
            // SAFETY: the calls change this thread alone.
            let set = unsafe {
                SetThreadAffinityMask(GetCurrentThread(), processors) != 0
                    && SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) != 0
            };
            tell.send(set).expect("the test waits");
            while !until.load(Ordering::Relaxed) {
                std::hint::spin_loop();
            }
        });
        assert_eq!(told.recv(), Ok(true), "a busy processor");
        Busy {
            ends,
            thread: Some(thread),
        }
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.ends.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// One processor this process may use, as a mask.
#[allow(
    unsafe_code,
    reason = "std has nothing for the processors and the priority of a thread"
)]
fn one_processor() -> usize {
    let (mut own, mut all) = (0, 0);
    // SAFETY: both masks are written into values of their own type.
    let told = unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut own, &mut all) };
    assert!(told != 0 && own != 0, "the processors of this process");
    1 << own.ilog2()
}

/// The child of the test below.
#[test]
#[ignore = "the child process of an_edge_ends_also_where_its_processor_is_busy"]
fn edge_ends_on_a_busy_processor_in_a_child_process() {
    if !is_child() {
        return;
    }
    let browser = Browser::blank(800, 600);
    let folder = browser.profile().to_path_buf();
    let edge = browser.edge();
    drop(browser);
    let processor = one_processor();
    edge.confine(processor, THREAD_PRIORITY_LOWEST);
    let busy = Busy::keep(processor);

    edge.end().expect("its end begins");
    let left = edge.priorities();
    assert!(
        left.iter()
            .all(|&priority| priority == THREAD_PRIORITY_NORMAL),
        "a thread that ends waits behind all others: {left:?}"
    );
    remove(&folder, HANGS).expect("its files are let go");
    drop(busy);
}

/// Where other work keeps the processor busy, the threads of an Edge that ends still get it, whatever
/// their priority was: its folder is let go, and nothing is left.
#[test]
fn an_edge_ends_also_where_its_processor_is_busy() {
    let temporary = OwnDirectory::new("temp");
    let test = "edge_ends_on_a_busy_processor_in_a_child_process";
    let told = child_ends(test, &temporary, "1 passed");
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
    assert_nothing_left(&temporary);
}

/// The opening with the base values.
fn base() -> Opening {
    Opening::new(shack_base(), station_base(StationLetter::A))
}

/// Leaves each kind of state that a test can leave in its page.
fn leave_everything(page: &mut Page) {
    // An open overlay, and in it a typed change, by which the browser asks before the page is left.
    page.click(&shack_at("[data-control=\"settings\"]"));
    page.fill(&shack_at("[data-setting=\"callsign\"]"), "HB9X");
    // The answers to the tabs of Settings held, and a value of a tab changed.
    page.hold_tabs(true);
    page.shack(vec![ShackValue::RetainTxPower(true)]);
    // Records, a scripted answer, one that is held, a timer, the clock, the fakes' own settings.
    page.eval(
        "(() => { const f = __wsjtRust; f.answer('choose_band', { hold: true }); \
         f.window.fetch('/stations/A/choose_band', { method: 'POST', body: '{}' }); \
         f.answer('halt_qso', { status: 409, body: {} }); f.window.setInterval(() => {}, 1000); \
         f.clock.advance(5); f.radioList = { v: 2 }; f.refuseWindows = false; \
         f.browser.openWindow('B', null); f.refuseWindows = true; f.closesLate = true; })()",
    );
    // A second socket, a listener, a variable, an override, storage, an address, the name.
    page.eval(
        "(() => { new __wsjtRust.window.WebSocket('ws://x/ws', 'left'); \
         window.addEventListener('keyup', () => {}); window.leftVariable = 1; \
         Object.defineProperty(document, 'hidden', { value: true, configurable: true }); \
         localStorage.setItem('left', 'local'); sessionStorage.setItem('left', 'session'); \
         document.cookie = 'left=cookie; path=/'; history.pushState(null, '', '/#left'); \
         window.name = 'left'; window.open('', 'opened', 'popup,width=300,height=200'); \
         window.setTimeout(() => { throw new Error('left'); }, 0); })()",
    );
    // The touch emulation; before the page is wider than its window, where two quick taps can be the
    // browser's own to zoom and give no click.
    page.double_tap(&shack_at("[data-setting=\"callsign\"]"));
    // A page that is scrolled, in a window of another size.
    page.browser.page(
        "Emulation.setDeviceMetricsOverride",
        object(vec![
            ("width", Json::Number("640".into())),
            ("height", Json::Number("480".into())),
            ("deviceScaleFactor", Json::Number("2".into())),
            ("mobile", Json::Bool(false)),
        ]),
    );
    page.eval(
        "(() => { const e = document.createElement('div'); e.style.height = '5000px'; \
         document.body.style.overflow = 'visible'; document.documentElement.style.overflow = 'auto'; \
         document.documentElement.style.height = 'auto'; document.body.style.height = 'auto'; \
         document.body.append(e); window.scrollTo(0, 100); })()",
    );
    // The pointer on a control, a button and a key held.
    let point = |kind: &str| {
        vec![
            ("type", string(kind)),
            ("x", Json::Number("200".into())),
            ("y", Json::Number("200".into())),
        ]
    };
    let browser = &mut page.browser;
    browser.page("Input.dispatchMouseEvent", object(point("mouseMoved")));
    let mut pressed = point("mousePressed");
    pressed.push(("button", string("left")));
    pressed.push(("clickCount", Json::Number("1".into())));
    browser.page("Input.dispatchMouseEvent", object(pressed));
    let key = vec![("type", string("rawKeyDown")), ("key", string("Shift"))];
    browser.page("Input.dispatchKeyEvent", object(key));
    browser.limit = HANGS / 2;
    // The button took the focus.
    page.eval("document.querySelector('[data-setting=\"callsign\"]').focus()");
    page.settle();
}

/// The names of the members of a state that the other has otherwise.
fn otherwise(state: &Json, other: &Json) -> Vec<String> {
    let Json::Object(members) = state else {
        panic!("a state: {}", state.text());
    };
    members
        .iter()
        .filter(|(name, value)| member(other, name) != Some(value))
        .map(|(name, _)| name.clone())
        .collect()
}

/// Every name of the state of a page but `question`: one that is open leaves no other to be read.
const LEFT: &[&str] = &[
    "held",
    "pointer",
    "windows",
    "cookies",
    "uncaught",
    "limit",
    "address",
    "history",
    "window_name",
    "document",
    "typed",
    "focus",
    "frames",
    "variables",
    "listeners",
    "local_storage",
    "session_storage",
    "size",
    "scroll",
    "touch",
    "hovered",
    "records",
    "clock",
    "answers",
    "held_answers",
    "tabs",
    "fakes",
];

/// The state of a page.
fn state(page: &mut Page) -> Json {
    state_of(&mut page.browser).unwrap_or_else(|failure| panic!("{}", failure.message))
}

/// The child of the test below. What the next test shall find is that of a context of its own.
#[test]
#[ignore = "the child process of the_next_test_finds_the_page_as_at_first"]
fn a_page_is_handed_on_in_a_child_process() {
    if !is_child() {
        return;
    }
    let mut own = Page::open_own(base().sized(1000, 700));
    if let Err(failure) = own.browser.forget_history() {
        panic!("{}", failure.message);
    }
    let fresh = state(&mut own);
    drop(own);

    let mut page = Page::open(base());
    let context = page.browser.context().to_owned();
    let opened = state(&mut page);
    leave_everything(&mut page);
    let left = otherwise(&state(&mut page), &opened);
    for name in LEFT {
        assert!(left.iter().any(|one| one == name), "{name} in {left:?}");
    }
    drop(page);

    // Twice: also after a question of the browser that is still open.
    for asks in [true, false] {
        let mut next = Page::open(base().sized(1000, 700));
        assert_eq!(next.browser.context(), context, "the same page");
        let found = state(&mut next);
        let other = otherwise(&found, &fresh);
        assert!(other.is_empty(), "{other:?}: {}", found.text());
        assert_eq!(next.browser.limit, HANGS);
        assert_eq!(next.uncaught(), Vec::<String>::new());
        if asks {
            next.eval("window.setTimeout(() => window.confirm('left'), 0); true");
            next.browser.wait_event("the question", |event| {
                member(event, "method") == Some(&string("Page.javascriptDialogOpening"))
            });
        }
    }
}

/// One test leaves each kind of state; the next test on the same page finds it as a page opened anew.
#[test]
fn the_next_test_finds_the_page_as_at_first() {
    let temporary = OwnDirectory::new("temp");
    let test = "a_page_is_handed_on_in_a_child_process";
    let told = child_ends(test, &temporary, "1 passed");
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
    assert_nothing_left(&temporary);
}

/// The child of the test below.
#[test]
#[ignore = "the child process of what_a_test_leaves_in_its_page_fails_it"]
fn a_page_is_not_restored_in_a_child_process() {
    if !is_child() {
        return;
    }
    let mut page = Page::open(base());
    let context = page.browser.context().to_owned();
    leave_everything(&mut page);
    page.is_restored = false;
    let message = failure_of(|| drop(page));
    assert!(message.starts_with(HELPER), "{message}");
    assert!(message.contains(&test_name()), "{message}");
    for name in LEFT {
        assert!(
            message.contains(&format!("\n{name}: ")),
            "{name}: {message}"
        );
    }

    let mut next = Page::open(base());
    assert_ne!(
        next.browser.context(),
        context,
        "that page is not used again"
    );
    let own = next.browser.context().to_owned();
    assert_eq!(next.browser.contexts(), [own], "it is removed");
}

/// Where the restoring is left out, the test that left something in its page fails as the helper, with
/// its name and all it left, and its page is removed.
#[test]
fn what_a_test_leaves_in_its_page_fails_it() {
    let temporary = OwnDirectory::new("temp");
    let test = "a_page_is_not_restored_in_a_child_process";
    child_ends(test, &temporary, "1 passed");
    assert_nothing_left(&temporary);
}

/// The child of the test below.
#[test]
#[ignore = "the child process of the_page_of_a_failed_test_is_not_used_again"]
fn a_test_with_a_shared_page_fails_in_a_child_process() {
    if !is_child() {
        return;
    }
    let (tell, told) = mpsc::channel();
    let test = std::thread::spawn(move || {
        let page = Page::open(base());
        let context = page.browser.context().to_owned();
        tell.send(context).expect("the context is told");
        panic!("the test fails");
    });
    let failed = told.recv().expect("the page opened");
    assert!(test.join().is_err(), "the test failed");
    let mut next = Page::open(base());
    let context = next.browser.context().to_owned();
    assert_ne!(context, failed, "another page");
    assert_eq!(
        next.browser.contexts(),
        [context],
        "the failed one's is removed"
    );
}

/// The page of a failed test tells what it shows, is removed and is used by no other test.
#[test]
fn the_page_of_a_failed_test_is_not_used_again() {
    let temporary = OwnDirectory::new("temp");
    let test = "a_test_with_a_shared_page_fails_in_a_child_process";
    let told = child_ends(test, &temporary, "1 passed");
    assert!(told.contains("the page at the failure: "), "{told}");
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
    assert_nothing_left(&temporary);
}

/// The child of the test below.
#[test]
#[ignore = "the child process of a_page_of_its_own_waits_for_no_idle_one"]
fn idle_pages_fill_all_places_in_a_child_process() {
    if !is_child() {
        return;
    }
    let mut pages: Vec<_> = (0..AT_ONCE).map(|_| Page::open(base())).collect();
    let all = pages[0].browser.contexts();
    assert_eq!(all.len(), AT_ONCE);
    drop(pages);

    let started = Instant::now();
    let mut own = Page::open_own(base());
    assert!(started.elapsed() < HANGS, "it waits for no idle page");
    let context = own.browser.context().to_owned();
    assert!(!all.contains(&context), "a context of its own");
    let open = own.browser.contexts();
    assert_eq!(open.len(), AT_ONCE, "one idle page is closed for it");
    drop(own);

    // The idle ones are still used, and the test's own is removed.
    pages = (0..AT_ONCE - 1).map(|_| Page::open(base())).collect();
    let open = pages[0].browser.contexts();
    assert_eq!(open.len(), AT_ONCE - 1);
    assert!(
        open.iter().all(|one| all.contains(one)),
        "{open:?}, {all:?}"
    );
}

/// A test that needs a page of its own gets one while idle pages fill all AT_ONCE places.
#[test]
fn a_page_of_its_own_waits_for_no_idle_one() {
    let temporary = OwnDirectory::new("temp");
    let test = "idle_pages_fill_all_places_in_a_child_process";
    let told = child_ends(test, &temporary, "1 passed");
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
    assert_nothing_left(&temporary);
}

/// The child of the test below.
#[test]
#[ignore = "the child process of idle_pages_go_with_their_edge"]
fn edge_goes_with_idle_pages_in_a_child_process() {
    if !is_child() {
        return;
    }
    let page = Page::open(base());
    let ended = page.browser.profile().to_path_buf();
    let edge = page.browser.edge();
    drop(page);
    edge.crash();
    drop(edge);
    let mut page = Page::open(base());
    let hanging = page.browser.profile().to_path_buf();
    assert_ne!(hanging, ended, "a new Edge");
    assert!(!ended.exists(), "the folder of the ended Edge is gone");

    // One page is idle while another test finds that Edge hangs.
    drop(Page::open(base()));
    let test = std::thread::spawn(move || {
        page.browser.edge().hang();
        page.browser.limit = Duration::from_secs(2);
        page.eval("1 + 1");
    });
    assert!(
        test.join().is_err(),
        "the test on the Edge that hangs fails"
    );
    let started = Instant::now();
    let next = Page::open(base());
    assert!(started.elapsed() < HANGS, "it waits for no Edge that hangs");
    assert_ne!(next.browser.profile(), hanging, "a new Edge");
    assert!(!hanging.exists(), "the Edge that hangs is gone");
}

/// An Edge that ended or hangs takes its idle pages with it, and the next test gets a new one.
#[test]
fn idle_pages_go_with_their_edge() {
    let temporary = OwnDirectory::new("temp");
    let test = "edge_goes_with_idle_pages_in_a_child_process";
    child_ends(test, &temporary, "1 passed");
    assert_nothing_left(&temporary);
}

/// The child of the test below. The end of the tab beside ends every render process of the Edge.
#[test]
#[ignore = "the child process of an_idle_page_whose_tab_ended_fails_no_test"]
fn the_tab_of_an_idle_page_ends_in_a_child_process() {
    if !is_child() {
        return;
    }
    let mut beside = Browser::blank(800, 600);
    let page = Page::open(base());
    let idle = page.browser.context().to_owned();
    drop(page);
    assert!(beside.contexts().contains(&idle), "it is idle");
    beside.end_tab(TabEnd::Exit);

    let mut next = Page::open(base());
    let context = next.browser.context().to_owned();
    assert_ne!(context, idle, "another page");
    assert_eq!(next.browser.profile(), beside.profile(), "the same Edge");
    let open = next.browser.contexts();
    assert_eq!(open.len(), 2, "{open:?}");
    assert!(!open.contains(&idle), "the one whose tab ended is removed");
}

/// Where the render process of an idle page ends, that page is removed and the next test gets another.
#[test]
fn an_idle_page_whose_tab_ended_fails_no_test() {
    let temporary = OwnDirectory::new("temp");
    let test = "the_tab_of_an_idle_page_ends_in_a_child_process";
    let told = child_ends(test, &temporary, "1 passed");
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
    assert_nothing_left(&temporary);
}

/// The child of the test below. All turns are held until every test waits.
#[test]
#[ignore = "the child process of the_reversed_order_goes_by_the_tests_names"]
fn tests_wait_in_the_reversed_order_in_a_child_process() {
    if !is_child() {
        return;
    }
    let mut held: Vec<_> = (0..AT_ONCE).map(|_| Browser::blank(800, 600)).collect();
    let order = Arc::new(Mutex::new(Vec::new()));
    let tests = ["b", "c", "a"].map(|name| {
        let order = order.clone();
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _page = Page::open(base());
                order.lock().expect("the order").push(test_name());
            })
            .expect("a test")
    });
    wait_until(
        "every test",
        HANGS,
        Duration::from_millis(20),
        || match waiting() {
            3 => Ok(()),
            count => Err(Missing::Yet(format!("{count} wait"))),
        },
    )
    .unwrap_or_else(|message| panic!("{message}"));
    held.pop();
    for test in tests {
        test.join().expect("the test passes");
    }
    assert_eq!(*order.lock().expect("the order"), ["c", "b", "a"]);
}

/// The variable ORDER hands the pages out in the reversed order of the names of the tests that wait.
#[test]
fn the_reversed_order_goes_by_the_tests_names() {
    let temporary = OwnDirectory::new("temp");
    let test = "tests_wait_in_the_reversed_order_in_a_child_process";
    let mut child = child(test, &temporary);
    child.env(ORDER, "reversed");
    let told = ends(child, test, "1 passed");
    assert!(!told.contains(HELPER), "a clean-up failed:\n{told}");
    assert_nothing_left(&temporary);
}

/// The page opens with the base values; a self-test of the opening, no VerificationCase.
#[test]
fn the_page_opens_with_the_base_values() {
    let mut page = Page::open_own(base());
    assert_eq!(
        page.eval("__wsjtRust.records.sockets.length"),
        Json::Number("1".into())
    );
    page.shack(vec![ShackValue::SliceCount(1)]);
}

// ---------------------------------------------------------------------------------------------
// The choice of the port (port). These tests need no browser and no socket.

/// A listener that counts itself as open until it is dropped.
struct Open<'a>(&'a Cell<usize>);

impl<'a> Open<'a> {
    fn new(open: &'a Cell<usize>) -> Self {
        open.set(open.get() + 1);
        Open(open)
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

#[test]
fn the_first_port_the_browser_accepts_is_taken_with_its_listener() {
    let mut given = [("a", 2049), ("b", 6000), ("c", 8080), ("d", 8081)].into_iter();
    assert_eq!(accepted(|| given.next().expect("a port")), ("c", 8080));
    assert_eq!(given.next(), Some(("d", 8081)), "no port is taken after it");
}

#[test]
fn a_good_port_at_the_last_attempt_is_taken() {
    let mut attempts = 0;
    let (_, port) = accepted(|| {
        attempts += 1;
        ((), if attempts < PORT_ATTEMPTS { 2049 } else { 8080 })
    });
    assert_eq!((attempts, port), (PORT_ATTEMPTS, 8080));
}

#[test]
fn refused_ports_alone_fail_at_the_limit_and_are_named() {
    const REFUSED: [u16; 3] = [2049, 5060, 6000];
    let mut attempts = 0;
    let failed = catch_unwind(AssertUnwindSafe(|| {
        accepted(|| {
            attempts += 1;
            // A good port after the limit ends a choice that goes past it.
            let past = attempts > PORT_ATTEMPTS;
            ((), if past { 8080 } else { REFUSED[attempts % 3] })
        })
    }));
    let message = failed.expect_err("no port is accepted");
    let message = message.downcast_ref::<String>().expect("a text");
    assert_eq!(attempts, PORT_ATTEMPTS);
    assert!(message.starts_with(HELPER), "{message}");
    for port in REFUSED {
        assert!(message.contains(&port.to_string()), "{port}: {message}");
    }
}

#[test]
fn the_refused_listeners_stay_open_until_the_choice() {
    let open = Cell::new(0);
    let mut ports = [2049, 5060, 6000, 8080].into_iter();
    let mut open_before = Vec::new();
    let _chosen = accepted(|| {
        open_before.push(open.get());
        (Open::new(&open), ports.next().expect("a port"))
    });
    assert_eq!(open_before, [0, 1, 2, 3], "open before each attempt");
    assert_eq!(open.get(), 1, "the chosen listener alone stays open");
}

/// Values of kRestrictedPorts in Chromium's net/base/port_util.cc, and ports outside it.
#[test]
fn the_ports_of_chromiums_list_are_refused_and_ordinary_ports_are_not() {
    for port in [
        1, 25, 1719, 1720, 1723, 2049, 4190, 5060, 5061, 6000, 6665, 6666, 6667, 6668, 6669, 6679,
        6697, 10080,
    ] {
        assert!(refused(port), "{port}");
    }
    for port in [80, 443, 1024, 2048, 2050, 8080, 18001] {
        assert!(!refused(port), "{port}");
    }
}

// ---------------------------------------------------------------------------------------------
// The reading of the waterfall's columns.

/// The self-test of `order_of`: a one-pixel run counts, other colours are passed over.
#[test]
fn order_of_keeps_one_pixel_runs_of_its_colours() {
    let (n, g, o, line) = ([1, 1, 1], [2, 2, 2], [3, 3, 3], [9, 9, 9]);
    let column = [n, n, line, n, g, n, n, o, o, line];
    assert_eq!(order_of(&column, &[n, g, o]), [n, g, n, o]);
    assert_eq!(bands(&column), [n, o], "bands drops the gap");
}
