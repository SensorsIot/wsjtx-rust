//! The BrowserPage in the browser without a window, started with the TestFakes of the operator link
//! and of the browser (setup P). What the shack sends is made by the real `json` of the UIs' lists,
//! in the envelope of WsjtRustShack's socket; the pointer, the keys and the touches are real input
//! events of the DevTools protocol.

use std::mem::ManuallyDrop;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::{ShackValue, ShackValueName, SourcedItem, StationValue};

use crate::browser::{member, object, string, test_name, Browser, Failure, Place, HANGS, HELPER};
use crate::server::{Server, PAGE_BUILD};

/// A constant of the page, as `words.mjs` states it for the SysmlModel's value:
/// `export const <object> = Object.freeze({ ... <name>: <number>, ... })`.
pub fn page_constant(object: &str, name: &str) -> f64 {
    let file = wsjt_rust_ui::PAGE_FILES
        .iter()
        .find(|file| file.name == "words.mjs")
        .expect("words.mjs is built in");
    let text = std::str::from_utf8(file.bytes).expect("words.mjs is text");
    let head = format!("export const {object} = Object.freeze(");
    let block = text
        .split(&head)
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .unwrap_or_else(|| panic!("words.mjs has {object}"));
    let value = block
        .split(&format!("{name}:"))
        .nth(1)
        .and_then(|rest| rest.split([',', '}']).next())
        .unwrap_or_else(|| panic!("{object} has {name}"));
    value
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("{object}.{name} is a number"))
}

/// An Integer attribute of an attribute def in a file of docs/sysml/.
pub fn model_integer(file: &str, definition: &str, name: &str) -> i64 {
    let path = format!("{}/../../docs/sysml/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (_, attributes) = text
        .split_once(&format!("attribute def {definition} {{"))
        .unwrap_or_else(|| panic!("{definition} in {path}"));
    let (_, value) = attributes
        .split_once(&format!("attribute {name} : Integer = "))
        .unwrap_or_else(|| panic!("{name} in {definition}"));
    let (value, _) = value.split_once(';').expect("the end of the value");
    value.trim().parse().expect("an Integer")
}

/// The tabs of the shack's Settings in the order of WsjtRustUIRequirements::ShackSettingsSection,
/// each by its name on the socket, with the values its doc names as given with it.
pub fn tabs() -> &'static [(String, Vec<ShackValueName>)] {
    static TABS: OnceLock<Vec<(String, Vec<ShackValueName>)>> = OnceLock::new();
    TABS.get_or_init(read_tabs)
}

fn read_tabs() -> Vec<(String, Vec<ShackValueName>)> {
    let path = format!(
        "{}/../../docs/sysml/ui/UIRequirements.sysml",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (_, sections) = text
        .split_once("enum def ShackSettingsSection {")
        .expect("ShackSettingsSection");
    let (sections, _) = sections.split_once("\n    }").expect("its end");
    let plain = |name: &str| name.replace('_', "").to_lowercase();
    sections
        .split("enum ")
        .skip(1)
        .map(|section| {
            let (name, doc) = section.split_once('{').expect("a section with a doc");
            let (_, given) = doc.split_once("Given with it:").expect("its values");
            let words: Vec<String> = given
                .split(|c: char| !c.is_ascii_alphanumeric())
                .map(plain)
                .collect();
            let names = ShackValueName::ALL.iter().copied();
            let given: Vec<_> = if given.trim_start().starts_with("none") {
                Vec::new()
            } else {
                names
                    .filter(|value| words.contains(&plain(value.as_str())))
                    .collect()
            };
            (snake_case(name.trim()), given)
        })
        .collect()
}

/// A name of the SysmlModel as the link writes it.
fn snake_case(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// The tab of Settings a value is given with; none where it is given at the opening.
pub fn tab_of(name: ShackValueName) -> Option<&'static str> {
    tabs()
        .iter()
        .find(|(_, values)| values.contains(&name))
        .map(|(section, _)| section.as_str())
}

/// The names of the strategies and of the contests, as `values` carry them ('CL-003-08'), where
/// these values are among those given.
fn list_names(values: &[ShackValue]) -> Vec<(&'static str, Json)> {
    let mut names = Vec::new();
    for value in values {
        match value {
            ShackValue::OperatingStrategies(all) => names.push((
                "strategy_names",
                Json::Array(all.iter().map(|one| string(&one.name)).collect()),
            )),
            ShackValue::Contests(all) => names.push((
                "contest_names",
                Json::Array(
                    all.iter()
                        .map(|one| {
                            object(vec![("id", string(&one.id)), ("name", string(&one.name))])
                        })
                        .collect(),
                ),
            )),
            _ => {}
        }
    }
    names
}

/// WsjtRustUI::ScreenLayout, in CSS pixels: the page's constant, which must be the SysmlModel's.
pub mod layout {
    use super::{model_integer, page_constant};

    #[track_caller]
    fn bound(code: &str, model: &str) -> u32 {
        let given = page_constant("SCREEN_LAYOUT", code);
        let promised = model_integer("ui/UI.sysml", "ScreenLayout", model);
        assert_eq!(
            given, promised as f64,
            "words.mjs SCREEN_LAYOUT.{code} is ScreenLayout::{model}"
        );
        given as u32
    }

    pub fn min_width_px() -> u32 {
        bound("MIN_WIDTH_PX", "minWidthPx")
    }
    pub fn min_height_px() -> u32 {
        bound("MIN_HEIGHT_PX", "minHeightPx")
    }
    pub fn phone_width_px() -> u32 {
        bound("PHONE_WIDTH_PX", "phoneWidthPx")
    }
    pub fn full_size_width_px() -> u32 {
        bound("FULL_SIZE_WIDTH_PX", "fullSizeWidthPx")
    }
    pub fn full_size_height_px() -> u32 {
        bound("FULL_SIZE_HEIGHT_PX", "fullSizeHeightPx")
    }
}

/// The letter as the link writes it.
pub fn letter(station: StationLetter) -> &'static str {
    match station {
        StationLetter::A => "A",
        StationLetter::B => "B",
        StationLetter::C => "C",
        StationLetter::D => "D",
        StationLetter::E => "E",
        StationLetter::F => "F",
    }
}

/// A selector inside the StationUI of a station.
pub fn at(station: StationLetter, inside: &str) -> String {
    format!(
        "[data-ui=\"station\"][data-station=\"{}\"] {inside}",
        letter(station)
    )
}

/// A selector inside the ShackUI.
pub fn shack_at(inside: &str) -> String {
    format!("[data-ui=\"shack\"] {inside}")
}

/// A selector as a JSON string, for a script.
pub fn quoted(text: &str) -> String {
    string(text).text()
}

/// One act the page gave, as the operator link's TestFake recorded it.
#[derive(Debug, Clone, PartialEq)]
pub struct Post {
    /// The station's letter; none for the ShackUI.
    pub station: Option<String>,
    /// The act's name, the last step of its route.
    pub name: String,
    /// Its body.
    pub body: Json,
}

impl Post {
    /// A member of the body.
    pub fn get(&self, name: &str) -> Option<&Json> {
        member(&self.body, name)
    }

    /// The body's members without `v`, as the operator link hands them on.
    fn features(&self) -> Vec<(String, Json)> {
        match &self.body {
            Json::Object(members) => members
                .iter()
                .filter(|(name, _)| name != "v")
                .cloned()
                .collect(),
            other => panic!("an act's body is an object: {}", other.text()),
        }
    }

    /// The act of the ShackUI as the operator link reads it (wsjt_rust_ui::ShackAct::read).
    #[track_caller]
    pub fn shack_act(&self) -> wsjt_rust_ui::ShackAct {
        assert_eq!(self.station, None, "an act of the ShackUI");
        let name = wsjt_rust_ui::ShackActName::from_link(&self.name).expect("a ShackAct's name");
        wsjt_rust_ui::ShackAct::read(name, self.features())
            .unwrap_or_else(|fault| panic!("{} reads: {fault:?}", self.name))
    }

    /// The act of a StationUI as the operator link reads it (wsjt_rust_ui::StationAct::read).
    #[track_caller]
    pub fn station_act(&self) -> wsjt_rust_ui::StationAct {
        let station = [
            StationLetter::A,
            StationLetter::B,
            StationLetter::C,
            StationLetter::D,
            StationLetter::E,
            StationLetter::F,
        ]
        .into_iter()
        .find(|s| Some(letter(*s)) == self.station.as_deref())
        .unwrap_or_else(|| panic!("an act of a StationUI: {:?}", self.station));
        let name =
            wsjt_rust_ui::StationActName::from_link(&self.name).expect("a StationAct's name");
        wsjt_rust_ui::StationAct::read(name, station, self.features())
            .unwrap_or_else(|fault| panic!("{} reads: {fault:?}", self.name))
    }
}

/// A key, as the DevTools protocol sends it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    Tab,
    Enter,
    Space,
    Escape,
    ArrowUp,
    ArrowDown,
    /// The key by which a browser opens the menu of what has the focus.
    ContextMenu,
    /// With Shift the same.
    F10,
    Char(char),
}

/// What the page is given at its socket's opening.
pub struct Opening {
    pub width: u32,
    pub height: u32,
    /// Whether the page is shown on a touch device.
    pub is_touch: bool,
    /// The build station.status names.
    pub build: String,
    pub shack: Vec<ShackValue>,
    pub stations: Vec<(StationLetter, Vec<StationValue>, Vec<SourcedItem>)>,
}

impl Opening {
    /// A window of ScreenLayout's least wide size on no touch device, the page's own build, and these
    /// values.
    pub fn new(shack: Vec<ShackValue>, station: Vec<StationValue>) -> Self {
        Opening {
            width: layout::min_width_px(),
            height: layout::min_height_px(),
            is_touch: false,
            build: PAGE_BUILD.to_owned(),
            shack,
            stations: vec![(StationLetter::A, station, Vec::new())],
        }
    }

    /// The items of station A at the opening.
    pub fn items(mut self, items: Vec<SourcedItem>) -> Self {
        self.stations[0].2 = items;
        self
    }

    /// A window of this size.
    pub fn sized(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// On a touch device, which it is before the page starts.
    pub fn touch(mut self) -> Self {
        self.is_touch = true;
        self
    }
}

/// SocketProtocol::silentMs of the SysmlModel.
pub fn silent_ms() -> u64 {
    model_integer("shack/Shack.sysml", "SocketProtocol", "silentMs") as u64
}

/// SocketProtocol::heartbeatMs of the SysmlModel.
pub fn heartbeat_ms() -> u64 {
    model_integer("shack/Shack.sysml", "SocketProtocol", "heartbeatMs") as u64
}

/// A message of its type alone: heartbeat, values.whole.
pub fn bare_message(kind: &str) -> Json {
    object(vec![
        ("v", Json::Number("1".into())),
        ("type", string(kind)),
    ])
}

/// The message `station.status` of a program with this build.
pub fn status_message(build: &str) -> Json {
    object(vec![
        ("v", Json::Number("1".into())),
        ("type", string("station.status")),
        ("version", string("0.1.0")),
        ("build", string(build)),
    ])
}

/// The message `values` of one UI.
pub fn values_message(station: Option<StationLetter>, values: Vec<(&str, Json)>) -> Json {
    let mut members = vec![("v", Json::Number("1".into())), ("type", string("values"))];
    if let Some(station) = station {
        members.push(("station", string(letter(station))));
    }
    members.push(("values", object(values)));
    object(members)
}

/// The message `item` of a StationUI.
pub fn item_message(station: StationLetter, item: &SourcedItem) -> Json {
    object(vec![
        ("v", Json::Number("1".into())),
        ("type", string("item")),
        ("station", string(letter(station))),
        ("name", string(item.item.name().as_str())),
        ("item", Json::Object(item.json())),
    ])
}

/// The BrowserPage, started. A test that fails while it has one tells what the page shows, and the
/// page is removed. Else a page of `open` is put back to its first state and laid idle for the next
/// test, and one of `open_own` is removed.
pub struct Page {
    /// Taken once, by the `Drop`.
    pub browser: ManuallyDrop<Browser>,
    /// Whether the page is put back before it is compared with its first state. A self-test leaves it
    /// out.
    pub is_restored: bool,
}

/// Whether the browser shows the page on a touch device ('CL-010-16').
const IS_TOUCH: &str = "matchMedia('(pointer: coarse)').matches";

/// The address of the server of all pages, which runs as long as the test process.
fn address() -> String {
    static SERVER: OnceLock<Server> = OnceLock::new();
    SERVER.get_or_init(Server::start).url()
}

/// The listeners of the page's own objects, by their types. A script with the DevTools' command line
/// has names in the window that are not the page's, so the rest of the state is read by another.
const LISTENERS: &str = "[window, document, document.documentElement, document.body].map((target) => \
    Object.entries(getEventListeners(target)).map(([type, all]) => `${type} ${all.length}`).sort())";

/// All of a page that is loaded and not started that a test can leave behind, by its name.
pub fn state_of(browser: &mut Browser) -> Result<Json, Failure> {
    let mut state = browser.state()?;
    let has_question = browser.has_question();
    state.push(("question".to_owned(), Json::Bool(has_question)));
    // Where the browser asks something, the page answers no script.
    if has_question {
        return Ok(Json::Object(state));
    }
    if let Json::Object(of_page) = browser.evaluate("__wsjtRust.state()", false)? {
        state.extend(of_page);
    }
    let listeners = browser.evaluate(LISTENERS, true)?;
    state.push(("listeners".to_owned(), listeners));
    Ok(Json::Object(state))
}

/// What a state has otherwise than the first one: each by its name, as it was and as it is.
fn differences(first: &Json, now: &Json) -> Vec<String> {
    const SHOWN_CHARS: usize = 300;
    let Json::Object(members) = now else {
        panic!("{HELPER} the state of a page: {}", now.text());
    };
    let short = |value: &Json| value.text().chars().take(SHOWN_CHARS).collect::<String>();
    members
        .iter()
        .filter(|(name, value)| member(first, name) != Some(value))
        .map(|(name, value)| {
            let was = member(first, name).map_or_else(|| "none".into(), short);
            format!("{name}: {}, at first {was}", short(value))
        })
        .collect()
}

/// Puts the page of a test that passed back to its first state and lays it idle. One that is not as at
/// first fails that test and is removed; one whose Edge has ended is removed.
fn give_back(mut browser: Browser, first: Json, is_restored: bool) {
    let restored = if is_restored {
        browser.restore(&address())
    } else {
        Ok(())
    };
    let left = match restored.and_then(|()| state_of(&mut browser)) {
        Ok(now) => differences(&first, &now),
        Err(failure) if browser.is_gone_after(&failure) => return,
        Err(failure) => vec![format!("it cannot be put back: {}", failure.message)],
    };
    assert!(
        left.is_empty(),
        "{HELPER} {} left its page not as at first:\n{}",
        test_name(),
        left.join("\n")
    );
    browser.first = Some(first);
    browser.lay_idle();
}

/// All that the page shows, for a failure: its text, and each field with its choices, its value and
/// whether it is disabled or shown.
const SHOWN: &str = "(() => ({ \
    sockets: window.__wsjtRust ? __wsjtRust.records.sockets.length : null, \
    text: document.body.innerText, \
    fields: [...document.querySelectorAll('select, input, textarea')].map((e) => ({ \
        field: e.tagName, act: e.dataset.act, \
        station: e.closest('[data-station]')?.dataset.station, \
        choices: e.options && [...e.options].map((o) => o.text.trim()), \
        chosen: e.selectedIndex, value: e.value, checked: e.checked, \
        disabled: e.disabled, shown: e.getClientRects().length > 0 })) }))()";

impl Drop for Page {
    /// What the page shows goes to the output of the failing test, after the message of its failure.
    /// Where the test fails it never panics.
    #[allow(unsafe_code, reason = "a ManuallyDrop gives its value back only so")]
    fn drop(&mut self) {
        let is_failing = std::thread::panicking();
        if is_failing {
            let shown = match self.browser.try_eval(SHOWN) {
                Ok(shown) => shown.text(),
                Err(message) => format!("not known: {message}"),
            };
            let uncaught = self.uncaught();
            eprintln!("the page at the failure: {shown}; errors not caught: {uncaught:?}");
        }
        // SAFETY: it is taken here alone, and nothing uses it after.
        let mut browser = unsafe { ManuallyDrop::take(&mut self.browser) };
        match browser.first.take() {
            Some(first) if !is_failing => give_back(browser, first, self.is_restored),
            _ => drop(browser),
        }
    }
}

impl Page {
    /// The BrowserPage as `load` gives it, its socket opened and given the opening.
    pub fn open(opening: Opening) -> Self {
        Page::load_on(opening.width, opening.height, opening.is_touch).opened(&opening)
    }

    /// The same in a context of the test's own, which is removed at its end: for a test about the
    /// opening, the closing or the reload of the page itself.
    pub fn open_own(opening: Opening) -> Self {
        let browser = Browser::start(&address(), opening.width, opening.height);
        Page::started(browser, opening.is_touch).opened(&opening)
    }

    /// The BrowserPage in an idle page, else in a new one that is laid idle at the end of the test;
    /// started with the TestFakes: it has begun its first socket.
    pub fn load(width: u32, height: u32) -> Self {
        Page::load_on(width, height, false)
    }

    fn load_on(width: u32, height: u32, is_touch: bool) -> Self {
        let browser = match Browser::idle_or_new(&address(), width, height) {
            Place::Idle(browser) => browser,
            Place::New(mut browser) => {
                let first = browser
                    .forget_history()
                    .and_then(|()| state_of(&mut browser))
                    .unwrap_or_else(|failure| panic!("{}", failure.message));
                browser.first = Some(first);
                browser
            }
        };
        Page::started(browser, is_touch)
    }

    fn started(browser: Browser, is_touch: bool) -> Self {
        let mut page = Page {
            browser: ManuallyDrop::new(browser),
            is_restored: true,
        };
        if is_touch {
            page.take_touches();
        }
        page.eval("__wsjtRust.start()");
        page
    }

    fn opened(mut self, opening: &Opening) -> Self {
        self.eval("__wsjtRust.open()");
        self.give_opening(opening);
        self
    }

    /// Gives the opening on the socket that is open: station.status, every value but those of a tab
    /// of Settings, which the fake keeps for the answer to `settings.<section>`, the names of the
    /// strategies and the contests, the items and values.whole.
    pub fn give_opening(&mut self, opening: &Opening) {
        self.push(&status_message(&opening.build));
        self.shack(opening.shack.clone());
        for (station, values, items) in &opening.stations {
            self.station(*station, values.clone());
            for item in items {
                self.item(*station, item.clone());
            }
        }
        self.push(&bare_message("values.whole"));
        self.settle();
    }

    /// The shack sends a message.
    pub fn push(&mut self, message: &Json) {
        self.eval(&format!("__wsjtRust.push({})", message.text()));
    }

    /// The shack has these values of the ShackUI now. It sends each, but one of a tab of Settings
    /// only while that tab is open, and with the strategies and the contests their names.
    pub fn shack(&mut self, values: Vec<ShackValue>) {
        for (section, _) in tabs() {
            let of_tab: Vec<(&str, Json)> = values
                .iter()
                .filter(|v| tab_of(v.name()) == Some(section))
                .map(|v| (v.name().as_str(), v.json()))
                .collect();
            if !of_tab.is_empty() {
                self.eval(&format!(
                    "__wsjtRust.pushTab({}, {})",
                    quoted(section),
                    object(of_tab).text()
                ));
            }
        }
        let mut named: Vec<(&str, Json)> = values
            .iter()
            .filter(|v| tab_of(v.name()).is_none())
            .map(|v| (v.name().as_str(), v.json()))
            .collect();
        named.extend(list_names(&values));
        if !named.is_empty() {
            self.push(&values_message(None, named));
        }
    }

    /// The types of the `settings.` messages the page sent, in order, on any socket.
    pub fn tabs_asked(&mut self) -> Vec<String> {
        let sent = self.eval(
            "__wsjtRust.records.sent.map(s => JSON.parse(s.text)) \
             .filter(m => m.type.startsWith('settings.')).map(m => m.type)",
        );
        match sent {
            Json::Array(types) => types
                .into_iter()
                .map(|t| match t {
                    Json::String(t) => t,
                    other => other.text(),
                })
                .collect(),
            other => panic!("the messages: {}", other.text()),
        }
    }

    /// From now on the answers to `settings.` messages wait for `answer_tab`, or come at once.
    pub fn hold_tabs(&mut self, hold: bool) {
        self.eval(&format!("__wsjtRust.holdTabs = {hold}"));
    }

    /// The answer to the last `settings.` message comes.
    pub fn answer_tab(&mut self) {
        self.eval("__wsjtRust.answerTab()");
        self.settle();
    }

    /// The shack sends values of a StationUI.
    pub fn station(&mut self, station: StationLetter, values: Vec<StationValue>) {
        let named: Vec<(&str, Json)> = values
            .iter()
            .map(|v| (v.name().as_str(), v.json()))
            .collect();
        self.push(&values_message(Some(station), named));
    }

    /// The shack sends an item of a StationUI.
    pub fn item(&mut self, station: StationLetter, item: SourcedItem) {
        self.push(&item_message(station, &item));
        self.settle();
    }

    /// Evaluates a script in the page.
    pub fn eval(&mut self, script: &str) -> Json {
        self.browser.eval(script)
    }

    /// A constant of words.mjs, as the page itself imports it.
    pub fn words(&mut self, name: &str) -> Json {
        self.eval(&format!("import('/words.mjs').then(m => m.{name})"))
    }

    /// A text of a constant of words.mjs: `<object>.<name>`.
    pub fn word(&mut self, object: &str, name: &str) -> String {
        match member(&self.words(object), name) {
            Some(Json::String(text)) => text.clone(),
            _ => panic!("words.mjs has the text {object}.{name}"),
        }
    }

    /// The errors nothing in the page caught, as the browser told them so far. One thrown while the
    /// page takes a message is among them: it does not reach the script that pushed the message.
    pub fn uncaught(&self) -> Vec<String> {
        self.browser.uncaught().iter().map(Json::text).collect()
    }

    /// The page's promises and two frames of the browser have run.
    pub fn settle(&mut self) {
        self.eval("__wsjtRust.settle()");
    }

    /// The page's timers have run for this long, and nothing came on its socket: from silentMs on
    /// the page loses it ('CL-003-04').
    pub fn advance(&mut self, ms: u64) {
        self.eval(&format!("__wsjtRust.clock.advance({ms})"));
        self.settle();
    }

    /// The page's timers have run for this long, and the shack sent its heartbeat every
    /// heartbeatMs, as the real one does.
    pub fn advance_with_heartbeats(&mut self, ms: u64) {
        let every = heartbeat_ms();
        for _ in 0..ms / every {
            self.eval(&format!("__wsjtRust.clock.advance({every})"));
            self.push(&bare_message("heartbeat"));
        }
        self.advance(ms % every);
    }

    /// The page's timers have run exactly until it begins its next socket.
    pub fn new_socket(&mut self) {
        self.eval("__wsjtRust.newSocket()");
        self.settle();
    }

    /// Waits until the script is true; a hang guard, no time of the product.
    #[track_caller]
    pub fn wait(&mut self, script: &str, what: &str) {
        let started = Instant::now();
        loop {
            if self.eval(&format!("Boolean({script})")) == Json::Bool(true) {
                return;
            }
            assert!(
                started.elapsed() < HANGS,
                "{what}: not true within {HANGS:?}: {script}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The text of an element; none where there is no such element.
    pub fn text(&mut self, selector: &str) -> Option<String> {
        match self.eval(&format!("__wsjtRust.text({})", quoted(selector))) {
            Json::String(text) => Some(text),
            _ => None,
        }
    }

    /// The text of an element that must be there.
    #[track_caller]
    pub fn shown_text(&mut self, selector: &str) -> String {
        self.text(selector)
            .unwrap_or_else(|| panic!("the page shows {selector}"))
    }

    /// The texts of every such element, in the order of the page.
    pub fn texts(&mut self, selector: &str) -> Vec<String> {
        match self.eval(&format!("__wsjtRust.texts({})", quoted(selector))) {
            Json::Array(texts) => texts
                .into_iter()
                .map(|t| match t {
                    Json::String(t) => t,
                    other => other.text(),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// An attribute of an element.
    pub fn attr(&mut self, selector: &str, name: &str) -> Option<String> {
        match self.eval(&format!(
            "__wsjtRust.attr({}, {})",
            quoted(selector),
            quoted(name)
        )) {
            Json::String(text) => Some(text),
            _ => None,
        }
    }

    /// The count of such elements.
    pub fn count(&mut self, selector: &str) -> usize {
        match self.eval(&format!("__wsjtRust.all({}).length", quoted(selector))) {
            Json::Number(n) => n.parse().expect("a count"),
            other => panic!("a count: {}", other.text()),
        }
    }

    /// Whether such an element is there.
    pub fn exists(&mut self, selector: &str) -> bool {
        self.count(selector) > 0
    }

    /// Whether the element is there and visible.
    pub fn visible(&mut self, selector: &str) -> bool {
        self.eval(&format!("__wsjtRust.shown({})", quoted(selector))) == Json::Bool(true)
    }

    /// Whether the control is disabled; none where it is not there.
    pub fn disabled(&mut self, selector: &str) -> Option<bool> {
        match self.eval(&format!("__wsjtRust.disabled({})", quoted(selector))) {
            Json::Bool(disabled) => Some(disabled),
            _ => None,
        }
    }

    /// The short help of a control, on hover and on focus: its title.
    pub fn help(&mut self, selector: &str) -> Option<String> {
        self.attr(selector, "title")
    }

    /// The acts the page gave, in order.
    pub fn posts(&mut self) -> Vec<Post> {
        let Json::Array(posts) = self.eval("__wsjtRust.records.posts") else {
            panic!("the records of the acts");
        };
        posts
            .into_iter()
            .map(|post| Post {
                station: match member(&post, "station") {
                    Some(Json::String(s)) => Some(s.clone()),
                    _ => None,
                },
                name: match member(&post, "name") {
                    Some(Json::String(s)) => s.clone(),
                    _ => String::new(),
                },
                body: member(&post, "body").cloned().unwrap_or(Json::Null),
            })
            .collect()
    }

    /// The one act the page gave, once it has given it.
    #[track_caller]
    pub fn one_post(&mut self) -> Post {
        self.wait(
            "__wsjtRust.records.posts.length > 0",
            "the page gives an act",
        );
        self.settle();
        let posts = self.posts();
        assert_eq!(posts.len(), 1, "one act: {posts:?}");
        posts.into_iter().next().expect("one")
    }

    /// The page gave no act.
    #[track_caller]
    pub fn assert_no_post(&mut self) {
        self.settle();
        let posts = self.posts();
        assert!(posts.is_empty(), "no act: {posts:?}");
    }

    /// The next act of this name is answered with this status and body.
    pub fn answer(&mut self, name: &str, status: u16, body: Json) {
        let answer = object(vec![
            ("status", Json::Number(status.to_string())),
            ("body", body),
        ]);
        self.eval(&format!(
            "__wsjtRust.answer({}, {})",
            quoted(name),
            answer.text()
        ));
    }

    /// The next act of this name is refused with this code and message.
    pub fn refuse(&mut self, name: &str, status: u16, code: &str, message: &str) {
        let body = object(vec![
            ("v", Json::Number("1".into())),
            ("code", string(code)),
            ("message", string(message)),
        ]);
        self.answer(name, status, body);
    }

    /// The next act of this name gets no answer: the link fails before it comes.
    pub fn no_answer(&mut self, name: &str) {
        let answer = object(vec![("fail", Json::Bool(true))]);
        self.eval(&format!(
            "__wsjtRust.answer({}, {})",
            quoted(name),
            answer.text()
        ));
    }

    /// The records of the browser's own acts: sounds, notes, windows, reloads, files.
    pub fn records(&mut self, name: &str) -> Json {
        self.eval(&format!("__wsjtRust.records.{name}"))
    }

    fn centre(&mut self, selector: &str) -> (f64, f64) {
        let centre = self.eval(&format!("__wsjtRust.centre({})", quoted(selector)));
        let number = |name| match member(&centre, name) {
            Some(Json::Number(n)) => n.parse::<f64>().expect("a coordinate"),
            _ => panic!("a coordinate of {selector}"),
        };
        (number("x"), number("y"))
    }

    fn mouse(&mut self, kind: &str, x: f64, y: f64, button: &str, clicks: u32, modifiers: u32) {
        let number = |n: f64| Json::Number(format!("{n}"));
        self.browser.page(
            "Input.dispatchMouseEvent",
            object(vec![
                ("type", string(kind)),
                ("x", number(x)),
                ("y", number(y)),
                ("button", string(button)),
                (
                    "buttons",
                    number(if kind == "mousePressed" { 1.0 } else { 0.0 }),
                ),
                ("clickCount", number(f64::from(clicks))),
                ("modifiers", number(f64::from(modifiers))),
            ]),
        );
    }

    /// A click at a place of the window, with these modifiers (8 Shift, 2 Ctrl, 1 Alt).
    pub fn click_at(&mut self, x: f64, y: f64, button: &str, modifiers: u32) {
        self.press_at(x, y, button, modifiers);
        self.release_at(x, y, button, modifiers);
    }

    /// The pointer moves to a place of the window and the button goes down there; `release_at`
    /// completes the click, there or at another place.
    pub fn press_at(&mut self, x: f64, y: f64, button: &str, modifiers: u32) {
        self.mouse("mouseMoved", x, y, "none", 0, modifiers);
        self.mouse("mousePressed", x, y, button, 1, modifiers);
    }

    /// The pointer moves to a place of the window with the first button held down.
    pub fn move_held_to(&mut self, x: f64, y: f64) {
        self.browser.page(
            "Input.dispatchMouseEvent",
            object(vec![
                ("type", string("mouseMoved")),
                ("x", Json::Number(format!("{x}"))),
                ("y", Json::Number(format!("{y}"))),
                ("button", string("left")),
                ("buttons", Json::Number("1".into())),
            ]),
        );
    }

    /// The button that `press_at` pressed goes up at a place of the window.
    pub fn release_at(&mut self, x: f64, y: f64, button: &str, modifiers: u32) {
        self.mouse("mouseReleased", x, y, button, 1, modifiers);
        self.settle();
    }

    /// A click of the first button in the middle of the element.
    pub fn click(&mut self, selector: &str) {
        let (x, y) = self.centre(selector);
        self.click_at(x, y, "left", 0);
    }

    /// A click with Shift held.
    pub fn shift_click(&mut self, selector: &str) {
        let (x, y) = self.centre(selector);
        self.click_at(x, y, "left", 8);
    }

    /// A click of the other button.
    pub fn right_click(&mut self, selector: &str) {
        let (x, y) = self.centre(selector);
        self.click_at(x, y, "right", 0);
    }

    /// A double-click: two clicks, the second with the count 2.
    pub fn double_click(&mut self, selector: &str) {
        let (x, y) = self.centre(selector);
        self.mouse("mouseMoved", x, y, "none", 0, 0);
        for clicks in [1, 2] {
            self.mouse("mousePressed", x, y, "left", clicks, 0);
            self.mouse("mouseReleased", x, y, "left", clicks, 0);
        }
        self.settle();
    }

    /// The first click of a double-click alone; `second_click` completes it.
    pub fn first_click(&mut self, selector: &str) -> (f64, f64) {
        let (x, y) = self.centre(selector);
        self.mouse("mouseMoved", x, y, "none", 0, 0);
        self.mouse("mousePressed", x, y, "left", 1, 0);
        self.mouse("mouseReleased", x, y, "left", 1, 0);
        self.settle();
        (x, y)
    }

    /// The second click of a double-click at the place of the first.
    pub fn second_click(&mut self, (x, y): (f64, f64)) {
        self.mouse("mousePressed", x, y, "left", 2, 0);
        self.mouse("mouseReleased", x, y, "left", 2, 0);
        self.settle();
    }

    fn touch(&mut self, kind: &str, x: f64, y: f64) {
        let number = |n: f64| Json::Number(format!("{n}"));
        let points = if kind == "touchEnd" {
            Json::Array(Vec::new())
        } else {
            Json::Array(vec![object(vec![("x", number(x)), ("y", number(y))])])
        };
        self.browser.page(
            "Input.dispatchTouchEvent",
            object(vec![("type", string(kind)), ("touchPoints", points)]),
        );
    }

    /// The tab is one of a touch device from now on, and the page has followed it: its parts may stand
    /// at other places than before.
    fn take_touches(&mut self) {
        self.browser.page(
            "Emulation.setTouchEmulationEnabled",
            object(vec![("enabled", Json::Bool(true))]),
        );
        self.wait(IS_TOUCH, "the browser shows a touch device");
        self.settle();
    }

    /// A finger comes down at a place of the window of a touch device (`Opening::touch`); `touch_end`
    /// completes the tap. The browser takes a finger held for about half a second for a long press, so
    /// `touch_end` follows at once: what shall happen while the finger is down, the page is told
    /// before.
    #[track_caller]
    pub fn touch_start(&mut self, x: f64, y: f64) {
        assert_eq!(
            self.eval(IS_TOUCH),
            Json::Bool(true),
            "{HELPER} a place to touch is worked out on a touch device: open the page with touch()"
        );
        self.touch("touchStart", x, y);
    }

    /// The finger that `touch_start` put down goes up. The browser makes the click of a tap only
    /// afterwards: the test waits for what the click gives.
    pub fn touch_end(&mut self) {
        self.touch("touchEnd", 0.0, 0.0);
    }

    /// A tap at a place of the window, until the browser has given its click, wherever it gave it: what
    /// the page gives for the tap it has given then, or it gives nothing.
    pub fn tap_at(&mut self, x: f64, y: f64) {
        self.eval(
            "(() => { window.wsjtRustTestTaps = 0; \
             window.wsjtRustTestTap = () => { window.wsjtRustTestTaps += 1; }; \
             window.addEventListener('click', window.wsjtRustTestTap, true); })()",
        );
        self.touch_start(x, y);
        self.touch_end();
        self.wait("window.wsjtRustTestTaps === 1", "the click of the tap");
        self.settle();
        self.eval("window.removeEventListener('click', window.wsjtRustTestTap, true)");
    }

    /// A double tap on the element. The page's `performance.now` stands still from before the first
    /// tap until the page has had the click of the second: a page that measures the time between
    /// them finds none, however slow the PC is.
    pub fn double_tap(&mut self, selector: &str) {
        self.take_touches();
        let (x, y) = self.centre(selector);
        self.eval(
            "(() => { const at = performance.now(); performance.now = () => at; \
             window.wsjtRustTestTaps = 0; \
             window.wsjtRustTestTap = () => { window.wsjtRustTestTaps += 1; }; \
             window.addEventListener('click', window.wsjtRustTestTap, true); })()",
        );
        for _ in 0..2 {
            self.touch("touchStart", x, y);
            self.touch("touchEnd", x, y);
        }
        self.wait("window.wsjtRustTestTaps === 2", "the click of each tap");
        self.settle();
        self.eval(
            "window.removeEventListener('click', window.wsjtRustTestTap, true); \
             delete performance.now",
        );
    }

    /// A long press by touch in the middle of the element, on text: the finger goes down, stays until
    /// the browser counts the touch as long, and goes up. The browser tells the first by the
    /// `selectstart` it gives while the finger is still down, so no time of the PC decides. It asks
    /// for the menu when the finger goes up, with a `contextmenu` of its own whose pointer is the
    /// touch and which names no button; it does so for a touch it makes of the mouse, and for none of
    /// `Input.dispatchTouchEvent`. The tab stays one of a touch device, and the page as it is there.
    pub fn long_press(&mut self, selector: &str) {
        self.take_touches();
        let (x, y) = self.centre(selector);
        let number = |n: f64| Json::Number(format!("{n}"));
        let emulated = |page: &mut Page, on: bool| {
            let enabled = object(vec![("enabled", Json::Bool(on))]);
            page.browser
                .page("Emulation.setEmitTouchEventsForMouse", enabled);
        };
        self.eval(
            "(() => { window.wsjtRustTestLong = false; window.wsjtRustTestHeld = null; \
             window.addEventListener('selectstart', () => { window.wsjtRustTestLong = true; }, \
               { capture: true, once: true }); \
             window.addEventListener('contextmenu', (e) => { window.wsjtRustTestHeld = \
               `${e.pointerType} ${e.isTrusted}`; }, { capture: true, once: true }); })()",
        );
        emulated(self, true);
        for kind in ["mousePressed", "mouseReleased"] {
            self.browser.page(
                "Input.emulateTouchFromMouseEvent",
                object(vec![
                    ("type", string(kind)),
                    // Whole numbers alone.
                    ("x", number(x.round())),
                    ("y", number(y.round())),
                    ("button", string("left")),
                    ("clickCount", number(1.0)),
                ]),
            );
            if kind == "mousePressed" {
                self.wait(
                    "window.wsjtRustTestLong",
                    "the browser counts the touch as long",
                );
            }
        }
        self.wait(
            "window.wsjtRustTestHeld !== null",
            "the browser asks for the menu at the long press",
        );
        assert_eq!(self.eval("window.wsjtRustTestHeld"), string("touch true"));
        emulated(self, false);
        self.settle();
    }

    /// A turn of the wheel over the element: up is negative.
    pub fn wheel(&mut self, selector: &str, delta_y: f64, modifiers: u32) {
        let (x, y) = self.centre(selector);
        let number = |n: f64| Json::Number(format!("{n}"));
        self.browser.page(
            "Input.dispatchMouseEvent",
            object(vec![
                ("type", string("mouseWheel")),
                ("x", number(x)),
                ("y", number(y)),
                ("deltaX", number(0.0)),
                ("deltaY", number(delta_y)),
                ("modifiers", number(f64::from(modifiers))),
            ]),
        );
        self.settle();
    }

    /// A drag of the first button from the middle of the element by this many pixels down.
    pub fn drag(&mut self, selector: &str, down: f64) {
        let (x, y) = self.centre(selector);
        self.mouse("mouseMoved", x, y, "none", 0, 0);
        self.mouse("mousePressed", x, y, "left", 1, 0);
        for step in 1..=4 {
            let at = y + down * f64::from(step) / 4.0;
            self.move_held_to(x, at);
        }
        self.mouse("mouseReleased", x, y + down, "left", 1, 0);
        self.settle();
    }

    /// A key pressed and let go, with these modifiers (8 Shift).
    pub fn key(&mut self, key: Key, modifiers: u32) {
        let (name, code, number, text) = match key {
            Key::Tab => ("Tab", "Tab", 9, ""),
            Key::Enter => ("Enter", "Enter", 13, "\r"),
            Key::Space => (" ", "Space", 32, " "),
            Key::Escape => ("Escape", "Escape", 27, ""),
            Key::ArrowUp => ("ArrowUp", "ArrowUp", 38, ""),
            Key::ArrowDown => ("ArrowDown", "ArrowDown", 40, ""),
            Key::ContextMenu => ("ContextMenu", "ContextMenu", 93, ""),
            Key::F10 => ("F10", "F10", 121, ""),
            Key::Char(_) => ("", "", 0, ""),
        };
        let own;
        let (name, code, number, text) = match key {
            Key::Char(c) => {
                own = c.to_string();
                let upper = c.to_ascii_uppercase();
                (own.as_str(), "", upper as u32, own.as_str())
            }
            _ => (name, code, number, text),
        };
        let event = |kind: &str| {
            let mut members = vec![
                ("type", string(kind)),
                ("key", string(name)),
                ("code", string(code)),
                ("windowsVirtualKeyCode", Json::Number(number.to_string())),
                ("modifiers", Json::Number(modifiers.to_string())),
            ];
            if kind == "keyDown" && !text.is_empty() {
                members.push(("text", string(text)));
            }
            object(members)
        };
        // A key without a text comes as the PC gives it, before any character is made of it.
        let down = if text.is_empty() {
            "rawKeyDown"
        } else {
            "keyDown"
        };
        self.browser.page("Input.dispatchKeyEvent", event(down));
        self.browser.page("Input.dispatchKeyEvent", event("keyUp"));
        self.settle();
    }

    /// Text typed into the element that has the focus.
    pub fn type_text(&mut self, text: &str) {
        self.browser
            .page("Input.insertText", object(vec![("text", string(text))]));
        self.settle();
    }

    /// The element is given the focus and its value is replaced by typing this text; an empty one
    /// is the value deleted.
    pub fn fill(&mut self, selector: &str, text: &str) {
        self.eval(&format!(
            "(() => {{ const e = __wsjtRust.one({}); e.focus(); if ('select' in e) e.select(); \
             if ({}) document.execCommand('delete'); }})()",
            quoted(selector),
            text.is_empty()
        ));
        self.type_text(text);
    }

    /// A click on an open overlay outside its panel.
    pub fn click_outside(&mut self, overlay: &str) {
        let found = self.eval(&format!(
            "(() => {{ const o = __wsjtRust.one({}); \
             for (let y = 2; y < innerHeight; y += 20) for (let x = 2; x < innerWidth; x += 20) \
             if (document.elementFromPoint(x, y) === o) return [x, y]; return null; }})()",
            quoted(overlay)
        ));
        let Json::Array(at) = found else {
            panic!("a place of {overlay} outside its panel");
        };
        let number = |json: &Json| match json {
            Json::Number(n) => n.parse::<f64>().expect("a coordinate"),
            other => panic!("a coordinate: {}", other.text()),
        };
        self.click_at(number(&at[0]), number(&at[1]), "left", 0);
    }

    /// The element's control is set to this choice, as the operator chooses it, and the browser
    /// tells the page.
    pub fn choose(&mut self, selector: &str, value: &str) {
        self.eval(&format!(
            "(() => {{ const e = __wsjtRust.one({}); e.focus(); e.value = {}; \
             e.dispatchEvent(new Event('input', {{bubbles: true}})); \
             e.dispatchEvent(new Event('change', {{bubbles: true}})); }})()",
            quoted(selector),
            quoted(value)
        ));
        self.settle();
    }
}
