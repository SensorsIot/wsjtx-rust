//! What every test of a VerificationCase uses: the fixtures, the page, and the names page.mjs gives
//! the places of the page.

pub use crate::browser::{member, object, string};
pub use crate::give::*;
pub use crate::page::*;
pub use wsjt_rust_settings::{Json, StationLetter};
pub use wsjt_rust_ui::{ShackValue, SourcedItem, StationItem, StationValue};

/// Station A, the one of the base shack.
pub const A: StationLetter = StationLetter::A;

/// The page with the base shack and these values of station A.
pub fn open(values: Vec<StationValue>) -> Page {
    Page::open(Opening::new(shack_base(), values))
}

/// The page with the base shack and station A, and these values of the shack.
pub fn open_shack(shack: Vec<ShackValue>) -> Page {
    Page::open(Opening::new(shack, station_base(A)))
}

/// The page of the base shack and station.
pub fn open_base() -> Page {
    open(station_base(A))
}

/// The base station with one value given anew.
pub fn base_with(value: StationValue) -> Vec<StationValue> {
    with_station(station_base(A), value)
}

/// A selector inside station A's StationUI.
pub fn a(inside: &str) -> String {
    at(A, inside)
}

/// A part of a StationUI.
pub fn part(name: &str) -> String {
    format!("[data-part=\"{name}\"]")
}

/// The control that gives an act.
pub fn act(name: &str) -> String {
    format!("[data-act=\"{name}\"]")
}

/// The control of an act with this choice.
pub fn act_choice(name: &str, choice: &str) -> String {
    format!("[data-act=\"{name}\"][data-choice=\"{choice}\"]")
}

/// The place that shows a value.
pub fn value(name: &str) -> String {
    format!("[data-value=\"{name}\"]")
}

/// A line made of several values.
pub fn line(name: &str) -> String {
    format!("[data-text=\"{name}\"]")
}

/// A control without an act of its own.
pub fn control(name: &str) -> String {
    format!("[data-control=\"{name}\"]")
}

/// An entry of an error field.
pub fn entry(name: &str) -> String {
    format!("[data-entry=\"{name}\"]")
}

/// An overlay or a question that is open.
pub fn overlay(name: &str) -> String {
    format!("[data-overlay=\"{name}\"]")
}

/// The rows of a kind.
pub fn rows_of(kind: &str) -> String {
    format!("[data-row=\"{kind}\"]")
}

/// The result line of station A.
pub fn result_a() -> String {
    a(&line("result"))
}

/// The drawer of the ShackUI's Settings.
pub fn drawer() -> String {
    shack_at(&overlay("settings"))
}

/// The tab of a section of the ShackUI's Settings.
pub fn tab(section: &str) -> String {
    format!(
        "{} {}[data-choice=\"{section}\"]",
        drawer(),
        control("section")
    )
}

/// The one tab of Settings that is marked as shown and whose section shows. A StationUI stands inside
/// the ShackUI; the sections of its own Settings are no tabs.
#[track_caller]
pub fn tab_shown(page: &mut Page) -> String {
    let marked = page.eval(&format!(
        "[__wsjtRust.all({}).map(e => e.dataset.choice), \
         __wsjtRust.all({}).filter(e => !e.closest('[data-ui=\"station\"]')) \
         .map(e => e.dataset.section)]",
        quoted(&format!(
            "{} {}[aria-selected=\"true\"]",
            drawer(),
            control("section")
        )),
        quoted(&format!("{} [data-section]", drawer()))
    ));
    match &marked {
        Json::Array(two) if two[0] == two[1] => match &two[0] {
            Json::Array(one) if one.len() == 1 => match &one[0] {
                Json::String(section) => section.clone(),
                other => panic!("a section: {}", other.text()),
            },
            _ => panic!("one tab shows: {}", marked.text()),
        },
        _ => panic!("the tab marked is the section shown: {}", marked.text()),
    }
}

/// Opens the ShackUI's Settings and in it the tab of this section, whose values come at once.
pub fn open_tab(page: &mut Page, section: &str) {
    page.click(&shack_at(&control("settings")));
    if section != "shack" {
        page.click(&tab(section));
    }
}

/// The value of a form control: an input's or a select's.
pub fn control_value(page: &mut Page, selector: &str) -> Option<String> {
    match page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); return e ? String(e.value) : null; }})()",
        quoted(selector)
    )) {
        Json::String(value) => Some(value),
        _ => None,
    }
}

/// The box of an element: left, top, right, bottom, in CSS pixels.
pub fn place(page: &mut Page, selector: &str) -> [f64; 4] {
    let found = page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); if (!e) return null; const b = e.getBoundingClientRect(); \
         return [b.left, b.top, b.right, b.bottom]; }})()",
        quoted(selector)
    ));
    let Json::Array(numbers) = found else {
        panic!("the page shows {selector}");
    };
    let mut out = [0.0; 4];
    for (at, number) in numbers.into_iter().enumerate() {
        out[at] = match number {
            Json::Number(n) => n.parse().expect("a coordinate"),
            other => panic!("a coordinate: {}", other.text()),
        };
    }
    out
}

/// What an element looks like on the screen: the colour of its ground, its own or that of the nearest
/// element around it that has one, and every colour a text in it has, each once; as the browser
/// computes them ("rgb(255, 102, 102)").
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub ground: String,
    pub texts: Vec<String>,
}

/// The two text colours on a highlight ('CL-010-16').
pub const BLACK: &str = concat!("#", "000000");
pub const WHITE: &str = "#ffffff";

/// A colour "#rrggbb" as the browser computes it.
pub fn rgb(colour: &str) -> String {
    let part = |at: usize| u8::from_str_radix(&colour[at..at + 2], 16).expect("two digits");
    format!("rgb({}, {}, {})", part(1), part(3), part(5))
}

impl Look {
    /// On this highlight, every text of this colour.
    pub fn on(highlight: &str, text: &str) -> Self {
        Look {
            ground: rgb(highlight),
            texts: vec![rgb(text)],
        }
    }
}

/// The Look of the element.
pub fn look(page: &mut Page, selector: &str) -> Look {
    let found = page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); if (!e) return null; let g = e; \
         while (g.parentElement && getComputedStyle(g).backgroundColor === 'rgba(0, 0, 0, 0)') \
           g = g.parentElement; \
         const written = [e, ...e.querySelectorAll('*')].filter((x) => [...x.childNodes].some( \
           (n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim() !== '')); \
         return [getComputedStyle(g).backgroundColor, \
           ...new Set(written.map((x) => getComputedStyle(x).color))]; }})()",
        quoted(selector)
    ));
    let Json::Array(colours) = found else {
        panic!("the page shows {selector}");
    };
    let mut colours = colours.into_iter().map(|colour| match colour {
        Json::String(colour) => colour,
        other => panic!("a colour: {}", other.text()),
    });
    Look {
        ground: colours.next().expect("the ground"),
        texts: colours.collect(),
    }
}

/// The ground and the text colour of the theme where this element stands: what is around it, and the
/// text of the page.
pub fn theme_look(page: &mut Page, selector: &str) -> Look {
    let around = page.eval(&format!(
        "(() => {{ let g = __wsjtRust.one({}).parentElement; \
         while (g.parentElement && getComputedStyle(g).backgroundColor === 'rgba(0, 0, 0, 0)') \
           g = g.parentElement; \
         return [getComputedStyle(g).backgroundColor, getComputedStyle(document.body).color]; }})()",
        quoted(selector)
    ));
    match around {
        Json::Array(colours) => match colours.as_slice() {
            [Json::String(ground), Json::String(text)] => Look {
                ground: ground.clone(),
                texts: vec![text.clone()],
            },
            other => panic!("two colours: {other:?}"),
        },
        other => panic!("two colours: {}", other.text()),
    }
}

/// WsjtRustShack::StatusRule: the status of a refusal by its code.
pub fn status_of(code: &str) -> u16 {
    match code {
        "invalidRequest" | "unsupportedVersion" | "outOfRange" => 400,
        c if c.starts_with("invalid") => 400,
        "forbiddenOrigin" => 403,
        "notFound" => 404,
        "requestTooLarge" => 413,
        "unsupportedMediaType" => 415,
        "storageUnavailable" => 503,
        _ => 409,
    }
}

/// The body and the status with which the operator link answers an act with this item: v and the
/// item's features, with its code and message where it is a refusal or a failure ('CL-003-08').
pub fn answer_body(item: &wsjt_rust_ui::AnswerItem) -> (u16, Json) {
    let mut members = vec![("v".to_owned(), Json::Number("1".into()))];
    members.extend(item.json());
    let status = match item.code() {
        Some(code) => {
            members.push(("code".into(), string(&code)));
            if let Some(message) = item.message() {
                members.push(("message".into(), string(message)));
            }
            status_of(&code)
        }
        None => 200,
    };
    (status, Json::Object(members))
}

/// The next act of this name is answered with this item.
pub fn answer_with(page: &mut Page, name: &str, item: &wsjt_rust_ui::AnswerItem) {
    let (status, body) = answer_body(item);
    page.answer(name, status, body);
}

/// The next act of this name is answered with this item only when `release` is called.
pub fn hold_with(page: &mut Page, name: &str, item: &wsjt_rust_ui::AnswerItem) {
    let (status, body) = answer_body(item);
    let then = object(vec![
        ("status", Json::Number(status.to_string())),
        ("body", body),
    ]);
    let answer = object(vec![("hold", Json::Bool(true)), ("then", then)]);
    page.eval(&format!(
        "__wsjtRust.answer({}, {})",
        quoted(name),
        answer.text()
    ));
}

/// The held answers come.
pub fn release(page: &mut Page) {
    page.eval("__wsjtRust.release()");
    page.settle();
}

/// The RankedMessage an act names: source, message_number and dxpedition_addressee, at the top of
/// the body or under ranked_message.
pub fn named_message(post: &Post) -> (Option<String>, Option<String>, Option<String>) {
    let inside = post
        .get("ranked_message")
        .cloned()
        .unwrap_or(post.body.clone());
    let text = |name: &str| {
        member(&inside, name).map(|v| match v {
            Json::String(t) => t.clone(),
            other => other.text(),
        })
    };
    (
        text("source"),
        text("message_number"),
        text("dxpedition_addressee"),
    )
}

/// The page's own record of the browser's sounds, as names.
pub fn sounds(page: &mut Page) -> Vec<String> {
    match page.records("sounds") {
        Json::Array(names) => names
            .into_iter()
            .map(|n| match n {
                Json::String(n) => n,
                other => other.text(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A literal of an enumeration in the page's own words (`words` of words.mjs), by the name of the
/// value it comes in and the literal, both in snake case.
pub fn in_words(page: &mut Page, value: &str, literal: &str) -> String {
    match page.eval(&format!(
        "import('/words.mjs').then(m => m.words({}, {}))",
        quoted(value),
        quoted(literal)
    )) {
        Json::String(text) => text,
        other => panic!("words of {value}.{literal}: {}", other.text()),
    }
}

/// The severity and the text template of an ErrorEntry, as ERROR_ENTRIES of the page states them.
pub fn error_entry(page: &mut Page, name: &str) -> (String, String) {
    let entries = page.words("ERROR_ENTRIES");
    let one = member(&entries, name).cloned().expect("an ErrorEntry");
    let text = |field: &str| match member(&one, field) {
        Some(Json::String(text)) => text.clone(),
        _ => panic!("ERROR_ENTRIES.{name}.{field}"),
    };
    (text("severity"), text("text"))
}

/// An entry's template with each `<…>` filled in by these texts in their order.
pub fn filled(template: &str, parts: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = template;
    for part in parts {
        let (before, after) = rest.split_once('<').expect("a place to fill");
        let (_, after) = after.split_once('>').expect("its end");
        out.push_str(before);
        out.push_str(part);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The texts of the options of a select, in their order.
pub fn option_texts(page: &mut Page, select: &str) -> Vec<String> {
    match page.eval(&format!(
        "[...__wsjtRust.one({}).options].map(o => o.text.trim())",
        quoted(select)
    )) {
        Json::Array(texts) => texts
            .into_iter()
            .map(|t| match t {
                Json::String(t) => t,
                other => other.text(),
            })
            .collect(),
        other => panic!("the options of {select}: {}", other.text()),
    }
}

/// The text of the option a select shows as chosen.
pub fn chosen_text(page: &mut Page, select: &str) -> String {
    match page.eval(&format!(
        "(() => {{ const s = __wsjtRust.one({}); return s.options[s.selectedIndex].text.trim(); }})()",
        quoted(select)
    )) {
        Json::String(text) => text,
        other => other.text(),
    }
}

/// The option of a select with this text is chosen, as the operator chooses it.
#[track_caller]
pub fn pick(page: &mut Page, select: &str, text: &str) {
    let chosen = page.eval(&format!(
        "(() => {{ const s = __wsjtRust.one({}); const o = [...s.options].find(o => o.text.trim() === {}); \
         if (!o) return false; s.value = o.value; \
         s.dispatchEvent(new Event('input', {{ bubbles: true }})); \
         s.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()",
        quoted(select),
        quoted(text)
    ));
    assert_eq!(chosen, Json::Bool(true), "{select} offers {text}");
    page.settle();
}

/// A number of the JSON.
pub fn number(json: &Json) -> f64 {
    match json {
        Json::Number(n) => n.parse().expect("a number"),
        other => panic!("a number: {}", other.text()),
    }
}

/// A member of an act's body as text: a string as it is, any other as JSON.
pub fn body_text(post: &Post, name: &str) -> Option<String> {
    post.get(name).map(|value| match value {
        Json::String(text) => text.clone(),
        other => other.text(),
    })
}
