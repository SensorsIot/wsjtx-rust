//! The self-tests of the helpers and the TestFakes of the page's tests; no VerificationCase.

use wsjt_rust_ranking::band_picture::{MessageFamily, PayloadFields};
use wsjt_rust_ranking::qso::QSOExchangeKind;
use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::{ShackValue, StationValue};

use crate::browser::{member, string};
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

/// The child process's variable of the test below, and the start of its report of the profile.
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
    count.trim().parse().expect("a count of processes")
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
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// A test process that is killed, and so does not unwind, leaves no process of its browser.
#[test]
fn a_browser_ends_with_its_killed_test_process() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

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
    let _removed = crate::browser::OwnDirectory(profile.clone());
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
            started.elapsed() < crate::browser::HANGS,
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
/// and no folder, its temporary folders included.
#[test]
fn at_most_at_once_browsers_run_and_each_leaves_nothing() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    let before = browser_temporaries();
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
    let made: Vec<_> = browser_temporaries()
        .into_iter()
        .filter(|name| !before.contains(name))
        .collect();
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
