//! The VerificationCases of the BrowserPage over the real operator link (CaseLevel 3): the page in
//! the PC's browser without a window, served by a link that listens, over the real UIs, with a relay
//! between them that stands for the network.
//!
//! Needs Edge (or the browser WSJT_RUST_BROWSER names) on the PC. No serial port and no simulator.

#[path = "../common/mod.rs"]
mod common;

/// The browser of the UI's own tests, worked over its DevTools protocol.
#[path = "../../../ui/tests/page/browser.rs"]
#[allow(dead_code)]
mod browser;

/// The choice of a port the browser accepts, of the UI's own tests.
#[path = "../../../ui/tests/page/port.rs"]
mod port;

mod running_clock;
mod self_tests;
mod tc_021_007_lost_socket;
mod tc_051_006_other_build;
mod tc_103_001_detached;

use std::time::{Duration, Instant};

use browser::Browser;
use common::link::{Setup, TestLink};
use common::relay::Relay;
use common::values::first_display_settings;
use common::{TestClock, TestFolder, HANGS, T0};
use running_clock::{run_on, RunningClock};
use wsjt_rust_radiocontroller::MeterReadings;
<<<<<<< HEAD
use wsjt_rust_settings::Json;
=======
use wsjt_rust_settings::{DisplaySettings, Json};
use wsjt_rust_shack::socket_protocol::SILENT_MS;
>>>>>>> cda39783ad67128ae07c985cefc88f4619682156
use wsjt_rust_ui::ShackValue;

/// Runs in a page before the page's own scripts: its wait for a message, the one timer of silentMs,
/// ends when the test says so and never by itself. So no page loses its socket because the PC is
/// slow. Every other timer is the browser's own.
const SILENCE: &str = "(() => { \
     const begin = window.setTimeout.bind(window); const cancel = window.clearTimeout.bind(window); \
     const waits = new Map(); let begun = 0; \
     window.setTimeout = (call, ms, ...given) => { \
       if (ms !== SILENT_MS) return begin(call, ms, ...given); \
       begun += 1; waits.set(`silence ${begun}`, call); return `silence ${begun}`; }; \
     window.clearTimeout = (id) => { if (!waits.delete(id)) cancel(id); }; \
     window.wsjtRustTestSilence = { begun: () => begun, passes: () => { \
       const due = [...waits.values()]; waits.clear(); for (const call of due) call(); \
       return due.length; } }; })()";

/// A tab with the page at this address, its silence the test's (`SILENCE`).
pub fn open_page(url: &str) -> Browser {
    let mut browser = Browser::blank(1280, 800);
    let source = SILENCE.replace("SILENT_MS", &SILENT_MS.to_string());
    let script = browser::object(vec![("source", Json::String(source))]);
    browser.page("Page.addScriptToEvaluateOnNewDocument", script);
    let load = browser.navigate(url);
    browser.wait_loaded(&load);
    browser
}

/// A page in the browser, reached through the relay, of a link over the real UIs.
pub struct LinkedPage {
    pub relay: Relay,
    pub origin: String,
    pub link: TestLink,
    pub browser: Browser,
    pub folder: TestFolder,
    /// The link's clock. It runs on with real time, so that the shack sends its heartbeat however
    /// long a test lasts; a test may step it on top.
    pub clock: TestClock,
    _runs: RunningClock,
}

impl LinkedPage {
    /// The link with the meters at the SWR FIRST_SWR and the page loaded and connected: the bar
    /// shows the shack time and these meters.
    pub fn open() -> Self {
        let folder = TestFolder::new();
        let (listener, _) = port::accepted(port::listen);
        let (relay, address) = Relay::to(listener, "127.0.0.1:9");
        let origin = format!("http://{address}");
        let clock = TestClock::at(T0);
        let runs = run_on(&clock);
        let link = listen(&folder, &origin, &clock);
        relay.retarget(&link.address());
        link.uis.shack_value(meters(FIRST_SWR));
        let mut browser = open_page(&format!("{origin}/"));
        wait(&mut browser, "the page is connected", SHACK_TIME_SHOWN);
        wait(
            &mut browser,
            "the meters",
            &shows("meters", &swr_text(FIRST_SWR)),
        );
        LinkedPage {
            relay,
            origin,
            link,
            browser,
            folder,
            clock,
            _runs: runs,
        }
    }

<<<<<<< HEAD
=======
    /// The clock stands from now on, and with it the heartbeat and the time in which the shack waits
    /// for an answer of the page: the shack ends no socket because the PC is slow.
    pub fn stop_clock(&mut self) {
        self.runs = None;
    }

    /// silentMs have passed for the page since the last message, or since its attempt began.
    #[track_caller]
    pub fn silence_passes(&mut self) {
        let ended = self.eval("wsjtRustTestSilence.passes()");
        assert_eq!(ended, Json::Number("1".into()), "the page waits silentMs");
    }

    /// How often the page has begun its wait for a message anew.
    pub fn silences_begun(&mut self) -> Json {
        self.eval("wsjtRustTestSilence.begun()")
    }

>>>>>>> cda39783ad67128ae07c985cefc88f4619682156
    pub fn eval(&mut self, script: &str) -> Json {
        self.browser.eval(script)
    }

    /// The value of a script that only reads, of the new page where this one loads itself again.
    pub fn read(&mut self, script: &str) -> Json {
        self.browser.read(script)
    }

    pub fn wait(&mut self, what: &str, script: &str) {
        wait(&mut self.browser, what, script);
    }

    /// Keeps the messages the page is given on its newest socket, from the next one it opens on. The
    /// page has worked off a message in the piece of work in which it is kept.
    pub fn keep_messages(&mut self) {
        self.eval(
            "(() => { const Socket = window.WebSocket; window.wsjtRustTestCame = [];\
             window.WebSocket = class extends Socket { constructor(...given) { super(...given);\
             const came = window.wsjtRustTestCame = [];\
             this.addEventListener('message', (event) => came.push(event.data)); } }; return 1; })()",
        );
    }

    /// Waits until the relay holds back a socket opened after `keep_messages`, and the page has
    /// worked off all it was given before that, or has gone. The heartbeat is held back too: the page
    /// gives the socket up silentMs after the last message before.
    #[track_caller]
    pub fn opening_held(&mut self) {
        let start = Instant::now();
        let given = loop {
            if let Some(given) = self.relay.held() {
                break given;
            }
            assert!(start.elapsed() < HANGS, "a socket is held back");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(given > 1, "more than its station.status went before");
        self.wait(
            "the messages before those held back",
            &format!("(window.wsjtRustTestCame?.length ?? Infinity) >= {given}"),
        );
    }

    /// Loses the socket and does this while it is lost: only a new socket can bring it.
    pub fn lose_while(&mut self, then: impl FnOnce(&mut Self)) {
        self.relay.refuse_next(usize::MAX);
        self.relay.cut_all();
        then(self);
        self.relay.refuse_next(0);
    }

    /// The names of the entries of every list of problems, in the order they stand.
    pub fn entries(&mut self) -> String {
        let script =
            "[...document.querySelectorAll('[data-entry]')].map(e => e.dataset.entry).join(',')";
        match self.eval(script) {
            Json::String(text) => text,
            other => panic!("{other:?}"),
        }
    }

    /// A mark kept on the window. It is valid only while the page stays loaded: the start of a
    /// navigation makes it invalid, and a page that has loaded itself again has none.
    pub fn mark(&mut self) {
        self.eval(
            "window.wsjtRustTestMark = 1; window.wsjtRustTestLeaves = false; \
             window.navigation.addEventListener('navigate', () => { window.wsjtRustTestLeaves = true; }); 1",
        );
    }

    pub fn marked(&mut self) -> bool {
        self.read("window.wsjtRustTestMark === 1 && window.wsjtRustTestLeaves === false")
            == Json::Bool(true)
    }
}

/// A link of a shack with stations A and B under this origin, both active ('CL-005-09'), and the
/// displaySettings of the first start, which the program always gives.
pub fn listen(folder: &TestFolder, origin: &str, clock: &TestClock) -> TestLink {
    let mut setup = Setup::plain(folder);
    setup.listening.web_origin = Some(origin.into());
    let link = setup.listen(clock).expect("the link listens");
    link.uis.shack_value(attached(&["A", "B"]));
    link.uis
        .shack_value(ShackValue::DisplaySettings(first_display_settings()));
    link
}

/// The radio controller's attachedLetters: the active stations.
pub fn attached(letters: &[&str]) -> ShackValue {
    ShackValue::AttachedLetters(letters.iter().map(|l| l.to_string()).collect())
}

/// The SWR times ten of the meters at the opening, and of a change while the page waits.
pub const FIRST_SWR: i64 = 13;
pub const CHANGED_SWR: i64 = 15;

/// The transmitter's meters with this SWR times ten; the ALC and the output power stay.
pub fn meters(swr_times_ten: i64) -> ShackValue {
    ShackValue::Meters(Some(MeterReadings {
        alc: Some(10),
        po_pct: Some(80),
        swr_times_ten: Some(swr_times_ten),
    }))
}

/// The SWR as the bar shows it, with one decimal.
pub fn swr_text(swr_times_ten: i64) -> String {
    format!("{}.{}", swr_times_ten / 10, swr_times_ten % 10)
}

/// A script that is true where the ShackUI's bar shows the shack time, which it always shows once
/// the link has given it.
pub const SHACK_TIME_SHOWN: &str = "(document.querySelector('[data-ui=\"shack\"] \
     [data-value=\"current_time_ms\"]')?.textContent ?? '').trim() !== ''";

/// A script that is true where the ShackUI shows the value with this text.
pub fn shows(value: &str, text: &str) -> String {
    format!(
        "(document.querySelector('[data-ui=\"shack\"] [data-value=\"{value}\"]')?.textContent ?? '')\
         .includes('{text}')"
    )
}

/// Waits until the script, which only reads, is true.
#[track_caller]
pub fn wait(browser: &mut Browser, what: &str, script: &str) {
    let start = Instant::now();
    while browser.read(script) != Json::Bool(true) {
        assert!(start.elapsed() < HANGS, "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
