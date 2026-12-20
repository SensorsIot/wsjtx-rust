//! The VerificationCases of the BrowserPage over the real operator link (CaseLevel 3): the page in
//! the PC's browser without a window, served by a link that listens, over the real UIs, with a relay
//! between them that stands for the network.
//!
//! Needs Edge (or the browser WSTX_BROWSER names) on the PC. No serial port and no simulator.

#[path = "../common/mod.rs"]
mod common;

/// The browser of the UI's own tests, worked over its DevTools protocol.
#[path = "../../../ui/tests/page/browser.rs"]
#[allow(dead_code)]
mod browser;

mod tc_021_007_lost_socket;
mod tc_051_006_other_build;
mod tc_103_001_detached;

use std::time::{Duration, Instant};

use browser::Browser;
use common::link::{Setup, TestLink};
use common::relay::Relay;
use common::{TestClock, TestFolder, HANGS, T0};
use wstx_settings::Json;
use wstx_ui::ShackValue;

/// A page in the browser, reached through the relay, of a link over the real UIs.
pub struct LinkedPage {
    pub relay: Relay,
    pub origin: String,
    pub link: TestLink,
    pub browser: Browser,
    pub folder: TestFolder,
}

impl LinkedPage {
    /// The link with the callsign K1ABC and the page loaded and connected.
    pub fn open() -> Self {
        let folder = TestFolder::new();
        let (relay, address) = Relay::to("127.0.0.1:9");
        let origin = format!("http://{address}");
        let link = listen(&folder, &origin, &TestClock::at(T0));
        relay.retarget(&link.address());
        link.uis.shack_value(ShackValue::Callsign("K1ABC".into()));
        let mut browser = Browser::start(&format!("{origin}/"), 1280, 800);
        wait(
            &mut browser,
            "the page is connected",
            &shows("callsign", "K1ABC"),
        );
        LinkedPage {
            relay,
            origin,
            link,
            browser,
            folder,
        }
    }

    pub fn eval(&mut self, script: &str) -> Json {
        self.browser.eval(script)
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

    /// A mark kept on the window: gone once the page has loaded itself again.
    pub fn mark(&mut self) {
        self.eval("window.wstxTestMark = 1");
    }

    pub fn marked(&mut self) -> bool {
        self.eval("window.wstxTestMark === 1") == Json::Bool(true)
    }
}

/// A link of a shack with stations A and B under this origin.
pub fn listen(folder: &TestFolder, origin: &str, clock: &TestClock) -> TestLink {
    let mut setup = Setup::plain(folder);
    setup.listening.web_origin = Some(origin.into());
    setup.listen(clock).expect("the link listens")
}

/// A script that is true where the ShackUI shows the value with this text.
pub fn shows(value: &str, text: &str) -> String {
    format!(
        "(document.querySelector('[data-ui=\"shack\"] [data-value=\"{value}\"]')?.textContent ?? '')\
         .includes('{text}')"
    )
}

/// Waits until the script is true.
#[track_caller]
pub fn wait(browser: &mut Browser, what: &str, script: &str) {
    let start = Instant::now();
    while browser.eval(script) != Json::Bool(true) {
        assert!(start.elapsed() < HANGS, "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
