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

mod relay;
mod running_clock;
mod self_tests;
mod tc_021_007_lost_socket;
mod tc_051_006_other_build;
mod tc_103_001_detached;

use std::time::{Duration, Instant};

use browser::Browser;
use common::link::{Setup, TestLink};
use common::{TestClock, TestFolder, HANGS, T0};
use relay::Relay;
use running_clock::{run_on, RunningClock};
use wsjt_rust_radiocontroller::MeterReadings;
use wsjt_rust_settings::{DisplaySettings, Json};
use wsjt_rust_ui::ShackValue;

/// A page in the browser, reached through the relay, of a link over the real UIs.
pub struct LinkedPage {
    pub relay: Relay,
    pub origin: String,
    pub link: TestLink,
    pub browser: Browser,
    pub folder: TestFolder,
    /// The link's clock. It runs on with real time, so that the shack sends its heartbeat and the
    /// page keeps its socket however long a test lasts; a test may step it on top.
    pub clock: TestClock,
    runs: Option<RunningClock>,
}

impl LinkedPage {
    /// The link with the meters at the SWR FIRST_SWR and the page loaded and connected: the bar
    /// shows the shack time and these meters.
    pub fn open() -> Self {
        let folder = TestFolder::new();
        let (relay, address) = Relay::to("127.0.0.1:9");
        let origin = format!("http://{address}");
        let clock = TestClock::at(T0);
        let runs = Some(run_on(&clock));
        let link = listen(&folder, &origin, &clock);
        relay.retarget(&link.address());
        link.uis.shack_value(meters(FIRST_SWR));
        let mut browser = Browser::start(&format!("{origin}/"), 1280, 800);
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
            runs,
        }
    }

    /// The clock stands from now on, and with it the heartbeat: the page keeps its socket for less
    /// than silentMs after the last step.
    pub fn stop_clock(&mut self) {
        self.runs = None;
    }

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

/// WsjtRustSettings::DisplaySettings at the first start.
pub fn first_display_settings() -> DisplaySettings {
    DisplaySettings {
        theme: DisplaySettings::THEME,
        waterfall_rows: DisplaySettings::WATERFALL_ROWS,
        zero_db: DisplaySettings::ZERO_DB,
        gain_db: DisplaySettings::GAIN_DB,
        speed: DisplaySettings::SPEED,
        flatten: DisplaySettings::FLATTEN,
        spectrum_line: DisplaySettings::SPECTRUM_LINE,
        signal_height_px: None,
        distance_in_miles: DisplaySettings::DISTANCE_IN_MILES,
        alert_sound: DisplaySettings::ALERT_SOUND,
        alert_notification: DisplaySettings::ALERT_NOTIFICATION,
        tx_messages_to_rx_frequency: DisplaySettings::TX_MESSAGES_TO_RX_FREQUENCY,
        show_fox_codes: DisplaySettings::SHOW_FOX_CODES,
    }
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
