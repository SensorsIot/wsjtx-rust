//! The BrowserPage in the browser without a window, started with the TestFakes of the operator link
//! and of the browser (setup P). What the shack sends is made by the real `json` of the UIs' lists,
//! in the envelope of WsjtRustShack's socket; the pointer, the keys and the touches are real input
//! events of the DevTools protocol.

use std::mem::ManuallyDrop;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::{ShackValue, ShackValueName, SourcedItem, StationValue};

use crate::browser::{
    member, object, string, test_name, Browser, Failure, Place, HELPER, PAGE_LIMIT,
};
use crate::server::{Server, PAGE_BUILD};

/// A constant of the page, from `words.mjs`:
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

/// Keep the tested boundaries fixed so a change to the page cannot silently move the tests.
pub mod layout {
    use super::page_constant;

    #[track_caller]
    fn bound(code: &str, promised: i64) -> u32 {
        let given = page_constant("SCREEN_LAYOUT", code);
        assert_eq!(
            given, promised as f64,
            "words.mjs SCREEN_LAYOUT.{code} matches the tested boundary"
        );
        given as u32
    }

    pub fn min_width_px() -> u32 {
        bound("MIN_WIDTH_PX", 1366)
    }
    pub fn min_height_px() -> u32 {
        bound("MIN_HEIGHT_PX", 800)
    }
    pub fn phone_width_px() -> u32 {
        bound("PHONE_WIDTH_PX", 360)
    }
    pub fn full_size_width_px() -> u32 {
        bound("FULL_SIZE_WIDTH_PX", 2560)
    }
    pub fn full_size_height_px() -> u32 {
        bound("FULL_SIZE_HEIGHT_PX", 1372)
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
    /// A window of the least wide size on no touch device, the page's own build, and these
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

/// The message `station.tick` with the shack time.
pub fn tick_message(current_time_ms: i64) -> Json {
    object(vec![
        ("v", Json::Number("1".into())),
        ("type", string("station.tick")),
        ("current_time_ms", Json::Number(current_time_ms.to_string())),
        ("period_gone_pct", object(Vec::new())),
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
/// page is removed. Else it is put back to its first state and laid idle for the next test.
pub struct Page {
    /// Taken once, by the `Drop`.
    pub browser: ManuallyDrop<Browser>,
}

/// Whether the browser shows the page on a touch device.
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
fn give_back(mut browser: Browser, first: Json) {
    let restored = browser.restore(&address());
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
            Some(first) if !is_failing => give_back(browser, first),
            _ => drop(browser),
        }
    }
}

impl Page {
    /// The BrowserPage as `load` gives it, its socket opened and given the opening.
    pub fn open(opening: Opening) -> Self {
        Page::load_on(opening.width, opening.height, opening.is_touch).opened(&opening)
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

    /// The test has the page from here on, so its waits have the limit of a page.
    fn started(mut browser: Browser, is_touch: bool) -> Self {
        browser.limit = PAGE_LIMIT;
        let mut page = Page {
            browser: ManuallyDrop::new(browser),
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

    /// The shack sends values of a StationUI.
    pub fn station(&mut self, station: StationLetter, values: Vec<StationValue>) {
        let named: Vec<(&str, Json)> = values
            .iter()
            .map(|v| (v.name().as_str(), v.json()))
            .collect();
        self.push(&values_message(Some(station), named));
    }

    /// The shack sends its time, as it does by itself while the page is connected: `station.tick`.
    pub fn tick(&mut self, current_time_ms: i64) {
        self.push(&tick_message(current_time_ms));
        self.settle();
    }

    /// The shack sends an item of a StationUI.
    pub fn item(&mut self, station: StationLetter, item: SourcedItem) {
        self.push(&item_message(station, &item));
        self.settle();
    }

    /// Deliver each socket item in order and wait for paint where the test first reads the page.
    pub fn items(&mut self, station: StationLetter, items: impl IntoIterator<Item = SourcedItem>) {
        let messages = items.into_iter().map(|item| item_message(station, &item));
        self.push_all(messages.collect());
    }

    /// The shack sends these messages one after the other, and the page has painted.
    pub fn push_all(&mut self, messages: Vec<Json>) {
        self.eval(&format!(
            "for (const message of {}) __wsjtRust.push(message)",
            Json::Array(messages).text()
        ));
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

    /// The page's timers have run exactly until it begins its next socket.
    pub fn new_socket(&mut self) {
        self.eval("__wsjtRust.newSocket()");
        self.settle();
    }

    /// Waits until the script is true; a hang guard, no time of the product.
    #[track_caller]
    pub fn wait(&mut self, script: &str, what: &str) {
        let limit = self.browser.limit;
        let started = Instant::now();
        loop {
            if self.eval(&format!("Boolean({script})")) == Json::Bool(true) {
                return;
            }
            assert!(
                started.elapsed() < limit,
                "{what}: not true within {limit:?}: {script}"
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
        // The first button is held at a press, and at a move that names it.
        let is_held = kind == "mousePressed" || (kind == "mouseMoved" && button == "left");
        self.browser.page(
            "Input.dispatchMouseEvent",
            object(vec![
                ("type", string(kind)),
                ("x", number(x)),
                ("y", number(y)),
                ("button", string(button)),
                ("buttons", number(if is_held { 1.0 } else { 0.0 })),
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

    /// The button that `press_at` pressed goes up at a place of the window.
    pub fn release_at(&mut self, x: f64, y: f64, button: &str, modifiers: u32) {
        self.mouse("mouseReleased", x, y, button, 1, modifiers);
        self.settle();
    }

    /// The first button goes down at a place of the window, the pointer moves down by `step` pixels as
    /// many times as `steps` says, and the button goes up there. Nothing waits between the moves, so
    /// that the page gets them as those of a hand, one soon after the other.
    pub fn drag_down(&mut self, x: f64, y: f64, step: f64, steps: u32) {
        self.press_at(x, y, "left", 0);
        for n in 1..=steps {
            self.mouse("mouseMoved", x, y + step * f64::from(n), "left", 0, 0);
        }
        self.release_at(x, y + step * f64::from(steps), "left", 0);
    }

    /// The window has this size from now on, in CSS pixels, and the page has followed it. The page of
    /// the next test has its own size again.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.browser
            .show_size(width, height)
            .unwrap_or_else(|failure| panic!("{}", failure.message));
        self.settle();
    }

    /// A click of the first button in the middle of the element.
    pub fn click(&mut self, selector: &str) {
        let (x, y) = self.centre(selector);
        self.click_at(x, y, "left", 0);
    }

    /// The second click of a double-click whose first one was given before.
    pub fn second_click_at(&mut self, x: f64, y: f64) {
        self.mouse("mousePressed", x, y, "left", 2, 0);
        self.mouse("mouseReleased", x, y, "left", 2, 0);
        self.settle();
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

    /// A key that writes nothing goes down and up: its `key`, its `code` and its number in Windows,
    /// such as "Tab", "Tab", 9.
    pub fn press_key(&mut self, key: &str, code: &str, windows_code: u32) {
        for kind in ["rawKeyDown", "keyUp"] {
            self.browser.page(
                "Input.dispatchKeyEvent",
                object(vec![
                    ("type", string(kind)),
                    ("key", string(key)),
                    ("code", string(code)),
                    (
                        "windowsVirtualKeyCode",
                        Json::Number(windows_code.to_string()),
                    ),
                ]),
            );
        }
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
