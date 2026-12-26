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

pub mod fit {
    //! Whether everything a StationUI shows stands whole and uncovered in its window, in which size, and
    //! every line that can stand in its layout ('CL-010-16', 'CL-113-01'). All is measured in the pixels
    //! of the window: by the boxes of the elements and by what lies at a place of it.

    use std::collections::BTreeMap;

    use crate::prelude::*;
    use crate::tc_010_021_frame::detached_and_kept;
    use wsjt_rust_bandpicture::{HearingCondition, OtherStationHearing};
    use wsjt_rust_manualselector::WaitingStart;
    use wsjt_rust_qso::RepetitionCount;
    use wsjt_rust_ranking::{ContestTally, RankedMessage};
    use wsjt_rust_settings::contest_table;
    use wsjt_rust_shacklog::{LogQSO, QSOKept, UDPCondition, UDPTargetCondition};
    use wsjt_rust_transmit::TransmissionRefusal;
    use wsjt_rust_ui::OffReason;

    /// A window of VerificationCase TC-007-002 and TC-057-004, by its name there.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum Window {
        Wide,
        Roomy,
        Narrower,
        Small,
        Smallest,
        /// The window of a detached StationUI: the frame of the browser's TestFake, 800x600.
        Detached,
        Phone,
        TouchAtMin,
        TouchLow,
        TouchNarrow,
    }

    impl Window {
        /// The width and the height of the BrowserPage's own window.
        pub fn size(self) -> (u32, u32) {
            let (least_wide, least_high) = (layout::min_width_px(), layout::min_height_px());
            match self {
                Window::Wide | Window::Detached | Window::TouchAtMin => (least_wide, least_high),
                Window::Roomy => (layout::full_size_width_px(), layout::full_size_height_px()),
                Window::Narrower => (1265, 1372),
                Window::Small => (1000, 700),
                Window::Smallest => (800, 600),
                Window::Phone => (layout::phone_width_px(), least_high),
                Window::TouchLow => (least_wide, least_high - 1),
                Window::TouchNarrow => (least_wide - 1, least_high),
            }
        }

        fn is_touch(self) -> bool {
            use Window::{Phone, TouchAtMin, TouchLow, TouchNarrow};
            matches!(self, Phone | TouchAtMin | TouchLow | TouchNarrow)
        }

        /// The base shack and station in this window.
        pub fn open(self) -> Page {
            self.open_with(shack_base())
        }

        /// The base station in this window, with these values of the shack.
        pub fn open_with(self, shack: Vec<ShackValue>) -> Page {
            if self == Window::Detached {
                return detached_and_kept();
            }
            let (width, height) = self.size();
            let opening = Opening::new(shack, station_base(A)).sized(width, height);
            Page::open(if self.is_touch() {
                opening.touch()
            } else {
                opening
            })
        }

        /// The document the StationUI stands in, as a script.
        pub fn document(self) -> &'static str {
            if self == Window::Detached {
                "document.querySelector('[data-test-window=\"A\"]').contentDocument"
            } else {
                "document"
            }
        }

        /// Where the pixel (0, 0) of that document lies in the BrowserPage's own window.
        fn origin(self, page: &mut Page) -> (f64, f64) {
            if self != Window::Detached {
                return (0.0, 0.0);
            }
            let [left, top, _, _] = place(page, "[data-test-window=\"A\"]");
            (left, top)
        }

        /// Runs the body of a function of the document `doc` and its window `win`, with the names of
        /// `COMMON`.
        pub fn run(self, page: &mut Page, body: &str) -> Json {
            page.eval(&format!(
                "((doc) => {{ const win = doc.defaultView; {COMMON} {body} }})({})",
                self.document()
            ))
        }
    }

    /// What the scripts below share: whether an element shows, its name for a failure, the controls and
    /// the lines that show, and what cuts a box off. An entry of a block of problems and a row of a list
    /// may lie outside the box that scrolls them; what lies in an overlay is none of the layout.
    const COMMON: &str = "
  const near = 0.6;
  const box = (e) => e.getBoundingClientRect();
  const shows = (e) => { const b = box(e);
    return b.width > 0 && b.height > 0 && win.getComputedStyle(e).visibility !== 'hidden'; };
  const nameOf = (e) => `${e.tagName} ${JSON.stringify({ ...e.dataset })} '${e.textContent.trim().slice(0, 30)}'`;
  const inLayout = (e) => shows(e) && !e.closest('[data-row], [data-entry], [data-overlay]');
  const controls = () => [...doc.querySelectorAll('button, select, input, textarea')].filter(inLayout);
  const lines = () => [...doc.querySelectorAll('[data-text], [data-value]')]
    .filter((e) => inLayout(e) && (e.textContent.trim() !== '' || e.tagName === 'PROGRESS'));
  const isInside = (b, o) => b.left >= o.left - near && b.top >= o.top - near
    && b.right <= o.right + near && b.bottom <= o.bottom + near;
  const cuts = (e, b, inWindow) => {
    if (inWindow && !isInside(b, { left: 0, top: 0, right: win.innerWidth, bottom: win.innerHeight })) return 'the window';
    for (let p = e; p && p !== doc.body && p !== doc.documentElement; p = p.parentElement)
      if (win.getComputedStyle(p).overflowX !== 'visible' && !isInside(b, box(p))) return nameOf(p);
    return null; };
  const overlap = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > near
    && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > near;
  const isMet = (e, x, y) => { const met = doc.elementFromPoint(x, y); return met !== null && e.contains(met); };
  // The browser takes a pointer for the whole pixel at its place, rounded outwards to a pixel at full
  // size, and of two elements that share it the later has it. Both together are at most two pixels.
  const edge = 2;
  // A text that goes on in the next line has a box in each.
  const boxes = (e) => [...e.getClientRects()].filter((b) => b.width > 0 && b.height > 0);
  const meets = (e) => boxes(e).every((b) => { const dx = Math.min(edge, b.width / 4), dy = Math.min(edge, b.height / 4);
    const x = (b.left + b.right) / 2, y = (b.top + b.bottom) / 2;
    return [[x, y], [x, b.top + dy], [x, b.bottom - dy], [b.left + dx, y], [b.right - dx, y]]
      .every(([at, down]) => isMet(e, at, down)); });
  const overlaps = (a, b) => boxes(a).some((one) => boxes(b).some((other) => overlap(one, other)));
";

    /// The texts of a list a script gives.
    #[track_caller]
    pub fn texts_of(list: Json) -> Vec<String> {
        match list {
            Json::Array(texts) => texts
                .into_iter()
                .map(|text| match text {
                    Json::String(text) => text,
                    other => other.text(),
                })
                .collect(),
            other => panic!("a list: {}", other.text()),
        }
    }

    /// The four parts are there, and none covers another.
    #[track_caller]
    pub fn assert_no_part_covers_another(page: &mut Page, window: Window) {
        let wrong = window.run(
            page,
            "const parts = [...doc.querySelectorAll('[data-ui=\"station\"][data-station=\"A\"] [data-part]')].filter(shows); \
             const wrong = parts.length === 4 ? [] : [`${parts.length} parts`]; \
             parts.forEach((a, at) => parts.slice(at + 1).forEach((b) => { \
               if (overlap(box(a), box(b))) wrong.push(`${a.dataset.part} and ${b.dataset.part}`); })); \
             return wrong;",
        );
        let wrong = texts_of(wrong);
        assert!(
            wrong.is_empty(),
            "{window:?}: parts that overlap: {wrong:?}"
        );
    }

    /// Everything the window shows is there at once: each part, each control and each line whole, with
    /// all its text, inside the window, and none covers another; and the page does not scroll.
    #[track_caller]
    pub fn assert_all_whole(page: &mut Page, window: Window, when: &str) {
        assert_no_part_covers_another(page, window);
        let wrong = not_whole(page, window);
        assert!(wrong.is_empty(), "{window:?}, {when}: {wrong:#?}");
    }

    /// What of the parts, the controls and the lines this window shows does not stand whole and
    /// uncovered, and whether the page scrolls.
    fn not_whole(page: &mut Page, window: Window) -> Vec<String> {
        texts_of(window.run(
            page,
            "const wrong = []; const all = [...controls(), ...lines()]; \
             if (controls().length < 25) wrong.push(`only ${controls().length} controls`); \
             for (const part of doc.querySelectorAll('[data-part], .problems')) if (shows(part)) { \
               const by = cuts(part, box(part), true); if (by) wrong.push(`${nameOf(part)} cut by ${by}`); } \
             for (const e of all) { \
               const by = cuts(e, box(e), true); if (by) wrong.push(`${nameOf(e)} cut by ${by}`); \
               if (!meets(e)) wrong.push(`${nameOf(e)} covered`); } \
             all.forEach((a, at) => all.slice(at + 1).forEach((b) => { \
               if (!a.contains(b) && !b.contains(a) && overlaps(a, b)) \
                 wrong.push(`${nameOf(a)} overlaps ${nameOf(b)}`); })); \
             const walk = doc.createTreeWalker(doc.body, win.NodeFilter.SHOW_TEXT); \
             while (walk.nextNode()) { const text = walk.currentNode; const e = text.parentElement; \
               if (text.data.trim() === '' || !inLayout(e) || e.closest('option, select, [aria-hidden]')) continue; \
               const range = doc.createRange(); range.selectNodeContents(text); \
               const button = e.closest('button'); \
               for (const b of range.getClientRects()) { if (b.width === 0) continue; const by = cuts(e, b, true); \
                 if (by) wrong.push(`the text ${text.data.trim()} cut by ${by}`); \
                 if (button && !isInside(b, box(button))) wrong.push(`the text ${text.data.trim()} outside its button`); } } \
             const page = doc.scrollingElement; \
             if (page.scrollHeight > page.clientHeight || page.scrollWidth > page.clientWidth) wrong.push('the page scrolls'); \
             return wrong;",
        ))
    }

    /// The checks above see what they are for: a box laid over a row and a control, and a control moved
    /// out of the window. A DetailTest.
    #[test]
    fn the_checks_notice_what_is_covered_and_what_is_cut_off() {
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

    /// A click in the middle of each control that can be pressed meets that control. The clicks are real
    /// ones; each is taken before the page has it, so that none does anything.
    #[track_caller]
    pub fn assert_each_control_met_by_its_click(page: &mut Page, window: Window) {
        let places = window.run(
            page,
            "win.wsjtRustTestTook = (e) => { e.preventDefault(); e.stopImmediatePropagation(); \
               if (e.type === 'pointerdown') win.wsjtRustTestMet = e.target; }; \
             for (const kind of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click']) \
               win.addEventListener(kind, win.wsjtRustTestTook, true); \
             win.wsjtRustTestControls = controls().filter((e) => !e.disabled); \
             return win.wsjtRustTestControls.map((e) => { const b = box(e); \
               return [(b.left + b.right) / 2, (b.top + b.bottom) / 2]; });",
        );
        let Json::Array(places) = places else {
            panic!("the places of the controls");
        };
        let (left, top) = window.origin(page);
        let mut missed = Vec::new();
        for (at, middle) in places.iter().enumerate() {
            let Json::Array(middle) = middle else {
                panic!("a place: {}", middle.text());
            };
            page.press_at(
                left + number(&middle[0]),
                top + number(&middle[1]),
                "left",
                0,
            );
            page.release_at(
                left + number(&middle[0]),
                top + number(&middle[1]),
                "left",
                0,
            );
            let met = window.run(
                page,
                &format!(
                    "const e = win.wsjtRustTestControls[{at}]; const met = win.wsjtRustTestMet; \
                     win.wsjtRustTestMet = null; if (met && e.contains(met)) return null; \
                     return `${{nameOf(e)}}: the click met ${{met ? nameOf(met) : 'nothing'}}`;"
                ),
            );
            if let Json::String(text) = met {
                missed.push(text);
            }
        }
        window.run(
            page,
            "for (const kind of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click']) \
               win.removeEventListener(kind, win.wsjtRustTestTook, true); \
             for (const name of ['Took', 'Met', 'Controls']) delete win['wsjtRustTest' + name]; return null;",
        );
        assert!(places.len() >= 25, "only {} controls", places.len());
        assert!(missed.is_empty(), "{window:?}: {missed:#?}");
    }

    /// The heights in pixels of the window of the controls and of the texts that always show, each by its
    /// name: what 'CL-010-16' calls the size of text and controls.
    #[track_caller]
    pub fn heights(page: &mut Page, window: Window) -> BTreeMap<String, f64> {
        let found = window.run(
            page,
            "const seen = new Map(); const out = []; \
             const put = (name, height) => { const n = (seen.get(name) ?? 0) + 1; seen.set(name, n); \
               out.push([`${name} ${n}`, height]); }; \
             const ui = doc.querySelector('[data-ui=\"station\"][data-station=\"A\"]'); \
             for (const e of controls()) if (ui.contains(e)) { \
               put(`${e.tagName} ${e.dataset.act ?? ''} ${e.dataset.control ?? ''} ${e.dataset.choice ?? ''}`, box(e).height); \
               if (e.tagName === 'BUTTON') { const range = doc.createRange(); range.selectNodeContents(e); \
                 put(`text of ${e.dataset.act ?? ''} ${e.dataset.control ?? ''} ${e.dataset.choice ?? ''}`, range.getBoundingClientRect().height); } } \
             const row = ui.querySelector('[data-part=\"band_activity\"] [data-row=\"received\"]'); \
             if (row) put('row', box(row).height); \
             return out;",
        );
        let Json::Array(pairs) = found else {
            panic!("the heights: {}", found.text());
        };
        let heights: BTreeMap<String, f64> = pairs
            .iter()
            .map(|pair| match pair {
                Json::Array(two) => match two.as_slice() {
                    [Json::String(name), height] => (name.clone(), number(height)),
                    _ => panic!("a height: {}", pair.text()),
                },
                _ => panic!("a height: {}", pair.text()),
            })
            .collect();
        assert!(heights.len() >= 40, "too few heights: {heights:?}");
        heights
    }

    /// The size of everything in the one as a share of that in the other. Every text and every control
    /// has the same share, to a hundredth.
    #[track_caller]
    pub fn share_of(these: &BTreeMap<String, f64>, those: &BTreeMap<String, f64>) -> f64 {
        let shares: Vec<(&String, f64)> = these
            .iter()
            .filter_map(|(name, height)| Some((name, height / those.get(name)?)))
            .collect();
        assert!(shares.len() >= 40, "too few in both: {shares:?}");
        let mean = shares.iter().map(|(_, share)| share).sum::<f64>() / shares.len() as f64;
        let other: Vec<_> = shares
            .iter()
            .filter(|(_, share)| (share / mean - 1.0).abs() > 0.01)
            .collect();
        assert!(
            other.is_empty(),
            "not in the same measure {mean}: {other:?}"
        );
        mean
    }

    /// Two sizes that are the same: the size is found to a ten-thousandth, and a height is a few pixels.
    const SAME: f64 = 0.001;

    /// Text and controls have the same size in both.
    #[track_caller]
    pub fn assert_same_size(
        now: &BTreeMap<String, f64>,
        before: &BTreeMap<String, f64>,
        what: impl std::fmt::Display,
    ) {
        let share = share_of(now, before);
        assert!((share - 1.0).abs() <= SAME, "{what}: {share} of the size");
    }

    /// Text and controls at their full size: those of a window of fullSizeWidthPx by fullSizeHeightPx.
    pub fn full_size() -> BTreeMap<String, f64> {
        let mut page = Window::Roomy.open();
        give_many_rows(&mut page, T0);
        heights(&mut page, Window::Roomy)
    }

    /// The size of everything in the BrowserPage's own window as a fraction of its full size, from the
    /// width of a box that is laid out at full size.
    pub fn fraction(page: &mut Page) -> f64 {
        number(&page.eval(
            "(() => { const e = __wsjtRust.one('[data-ui=\"station\"][data-station=\"A\"]'); \
             return e.getBoundingClientRect().width / e.offsetWidth; })()",
        ))
    }

    // --- The blocks of problems.

    /// The scroll bars a block shows.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Bars {
        pub down: bool,
        pub sideways: bool,
    }

    pub const NO_BARS: Bars = Bars {
        down: false,
        sideways: false,
    };

    /// The scroll bars of the block of problems this entry stands in: a bar takes its width or its height
    /// from the inside of the block.
    pub fn scroll_bars(page: &mut Page, entry: &str) -> Bars {
        let taken = page.eval(&format!(
            "(() => {{ const e = __wsjtRust.one({}).parentElement; const s = getComputedStyle(e); \
             const px = (name) => parseFloat(s[name]); \
             return [e.offsetWidth - e.clientWidth - px('borderLeftWidth') - px('borderRightWidth') >= 1, \
               e.offsetHeight - e.clientHeight - px('borderTopWidth') - px('borderBottomWidth') >= 1]; }})()",
            quoted(entry)
        ));
        match taken {
            Json::Array(two) => match two.as_slice() {
                [Json::Bool(down), Json::Bool(sideways)] => Bars {
                    down: *down,
                    sideways: *sideways,
                },
                other => panic!("two bars: {other:?}"),
            },
            other => panic!("two bars: {}", other.text()),
        }
    }

    // --- Band Activity's rows.

    /// More messages of one period than Band Activity shows at once, each CQ of its own station.
    pub fn many_messages(start: i64, first: u32) -> Vec<RankedMessage> {
        (0..60)
            .map(|n| {
                let number = first + n;
                let mut message = ranked(number, &format!("CQ K{number}AA FN42"), start);
                message.rank = Some(n + 1);
                message
            })
            .collect()
    }

    /// The period that starts then comes with more messages than Band Activity shows at once.
    pub fn give_many_rows(page: &mut Page, start: i64) {
        for item in period(start, many_messages(start, 1)) {
            page.item(A, item);
        }
    }

    /// The rows of a decoded message and of a Fox that the operator sees whole in Band Activity without
    /// scrolling it: each box inside the list and the window, and the row itself is what lies at its
    /// corners, along its edges and in its middle, but for the second Emergency halt. Where the parts
    /// stack the page is scrolled to each row.
    pub fn rows_seen(page: &mut Page, window: Window) -> usize {
        let seen = window.run(
            page,
            "const part = doc.querySelector('[data-ui=\"station\"][data-station=\"A\"] [data-part=\"band_activity\"]'); \
             const rows = [...part.querySelectorAll('[data-row=\"received\"], [data-row=\"fox_result\"]')]; \
             const stacked = doc.body.dataset.layout === 'stacked'; \
             const scrolled = [win.scrollX, win.scrollY]; \
             const isSeen = (row) => { \
               if (stacked) win.scrollTo(0, win.scrollY + box(row).top - win.innerHeight / 2); \
               const b = box(row); if (!(b.height > 0) || cuts(row, b, true)) return false; \
               const dx = Math.min(edge, b.width / 4), dy = Math.min(edge, b.height / 4); \
               for (const x of [b.left + dx, b.left + b.width / 4, (b.left + b.right) / 2, b.right - b.width / 4, b.right - dx]) \
                 for (const y of [b.top + dy, (b.top + b.bottom) / 2, b.bottom - dy]) { \
                   const met = doc.elementFromPoint(x, y); \
                   const isHalt = met?.closest('[data-act=\"emergency_halt_request\"]') && !met.closest('[data-part]'); \
                   if (!met || !(row.contains(met) || isHalt)) return false; } \
               return true; }; \
             const count = rows.filter(isSeen).length; win.scrollTo(...scrolled); return count;",
        );
        number(&seen) as usize
    }

    /// The rows Band Activity shows at least, at the default text size ('CL-113-01').
    pub const LEAST_ROWS: usize = 25;

    #[track_caller]
    pub fn assert_least_rows(page: &mut Page, window: Window, when: &str) {
        let seen = rows_seen(page, window);
        assert!(
            seen >= LEAST_ROWS,
            "{window:?}, {when}: {seen} rows seen whole, at least {LEAST_ROWS}"
        );
    }

    // --- Every line that can stand in the layout.

    /// More external logs not reached than the controls' block of problems shows at once.
    fn many_targets() -> StationValue {
        let target = |n| UDPTargetCondition {
            address: format!("192.168.1.{n}"),
            port: 2237,
            condition: UDPCondition::SendFailed,
        };
        StationValue::UdpConditions((10..40).map(target).collect())
    }

    pub fn logged(call: &str) -> LogQSO {
        LogQSO {
            contact_id: format!("c-{call}"),
            station_letter: "A".into(),
            call: call.into(),
            qso_date: "20261220".into(),
            time_on: "120130".into(),
        }
    }

    /// The QSO with this station is logged now: its 'Logged' line stands for messageLines::loggedSeconds
    /// of the page's clock, which the test alone moves.
    pub fn give_logged(page: &mut Page, call: &str) {
        let kept = QSOKept { qso: logged(call) };
        page.item(A, sourced(StationItem::QsoKept(kept)));
    }

    /// A request of station A is refused with this text, which its result line then shows.
    pub fn refuse_a_mode(page: &mut Page, window: Window, text: &str) {
        page.refuse("set_operating_mode", 409, "qsoActive", text);
        window.run(
            page,
            "const e = doc.querySelector('[data-ui=\"station\"][data-station=\"A\"] [data-act=\"set_operating_mode\"]'); \
             e.value = 'ft4'; e.dispatchEvent(new win.Event('change', { bubbles: true })); return null;",
        );
        let line = result_a();
        let shown = format!(
            "{}.querySelector({}).textContent.includes({})",
            window.document(),
            quoted(&line),
            quoted(text)
        );
        page.wait(&shown, "the refusal shows in the result line");
        page.settle();
    }

    /// The values of station A by which each line of the StationUI has a text of one line: a QSO with its
    /// message, its count, whom the other station works and a call that waits, with Auto off after it was
    /// on, a transmission refused, and what the band picture says of the reception.
    fn values_of_all_lines() -> Vec<StationValue> {
        vec![
            StationValue::MessageToSend(Some("K1ABC HB9BLA -12".into())),
            StationValue::OtherCallsign(Some("K1ABC".into())),
            StationValue::RepetitionCount(Some(RepetitionCount {
                transmissions: 3,
                limit: 6,
            })),
            StationValue::BusyWith(Some("DL1XYZ".into())),
            StationValue::WaitingStart(Some(WaitingStart {
                other_callsign: Some("DL1XYZ".into()),
            })),
            StationValue::OffReason(Some(OffReason::OffByOperator)),
            StationValue::Refusal(Some(TransmissionRefusal::PackRefused)),
            StationValue::HeardBy(vec!["W1AW".into(), "JA1AAA".into()]),
            StationValue::HeardByCount(Some(2)),
            StationValue::OtherStationHearing(Some(OtherStationHearing {
                callsign: "K1ABC".into(),
                condition: HearingCondition::Heard,
                spot_seconds: Some(T0 / 1000),
                snr_db: Some(-12),
            })),
            StationValue::ReceptionReportLost(true),
            // A contest is selected, so no strategy shows; that the continent is not known does.
            StationValue::OwnContinent(None),
            many_targets(),
        ]
    }

    /// Every line CL-010-16 names shows in this window, each with a text of one line, and each block of
    /// problems has more entries than it shows at its greatest height. The period that starts then comes
    /// decoded late, under a contest, with more messages than Band Activity shows at once.
    #[track_caller]
    pub fn give_all_lines(page: &mut Page, window: Window, start: i64) {
        let contest = contest_table().into_iter().next().expect("a contest");
        page.shack(vec![
            ShackValue::SelectedContest(Box::new(Some(contest))),
            ShackValue::ContestSelectedAt(Some("2026-12-20T11:00:00Z".into())),
            ShackValue::NotLoggedQsos((10..40).map(|n| logged(&format!("K{n}ABC"))).collect()),
        ]);
        page.station(A, values_of_all_lines());
        // Their numbers are none of those of `give_many_rows`.
        let messages = many_messages(start, 101);
        let mut list = ranked_list(start, messages.clone());
        list.period_decoded.decoded_late = true;
        list.tally = Some(ContestTally {
            qsos: 17,
            multipliers: 9,
            points: 34,
            score: 306,
        });
        for message in messages {
            page.item(A, sourced(StationItem::RankedMessage(Box::new(message))));
        }
        page.item(A, sourced(StationItem::RankedList(Box::new(list))));
        give_logged(page, "K1ABC");
        refuse_a_mode(page, window, "Refused: a QSO runs");
        if window != Window::Detached {
            page.refuse("emergency_halt_request", 409, "notNow", "Refused once");
            page.eval(&format!(
                "__wsjtRust.one({}).click()",
                quoted(&shack_at(&act("emergency_halt_request")))
            ));
            page.wait(
                "document.body.innerText.includes('Refused once')",
                "the refusal shows in the ShackUI's result line",
            );
        }
        page.settle();
        assert_all_lines_shown(page, window);
    }

    /// Each line has its text, in one line, and each block of problems of this window scrolls: it stands
    /// at its greatest height.
    #[track_caller]
    fn assert_all_lines_shown(page: &mut Page, window: Window) {
        let blocks = if window == Window::Detached { 1 } else { 2 };
        let missing = window.run(
            page,
            &format!(
                "const ui = doc.querySelector('[data-ui=\"station\"][data-station=\"A\"]'); const missing = []; \
                 for (const name of ['tx_line', 'auto', 'message_to_send', 'busy_with', 'after_this_qso', 'logged', \
                   'result', 'strategy', 'contest', 'late', 'heard']) {{ \
                   const e = ui.querySelector(`[data-text=\"${{name}}\"]`); \
                   if (!e || !shows(e) || e.textContent.trim() === '') missing.push(name); }} \
                 const lost = ui.querySelector('[data-value=\"reception_report_lost\"]'); \
                 if (!lost || !shows(lost) || lost.textContent.trim() === '') missing.push('reception_report_lost'); \
                 const blocks = [...doc.querySelectorAll('[data-entry]')].map((e) => e.parentElement) \
                   .filter((e, at, all) => all.indexOf(e) === at && shows(e)); \
                 if (blocks.length !== {blocks}) missing.push(`${{blocks.length}} blocks of problems`); \
                 for (const e of blocks) if (e.scrollHeight <= e.clientHeight) missing.push(`${{nameOf(e)}} is not full`); \
                 return missing;"
            ),
        );
        let missing = texts_of(missing);
        assert!(missing.is_empty(), "{window:?}: not shown: {missing:?}");
    }
}
