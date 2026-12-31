//! What every test of a VerificationCase uses: the fixtures, the page, and the names page.mjs gives
//! the places of the page.

pub use crate::browser::{member, object, string};
pub use crate::give::*;
pub use crate::page::*;
pub use wsjt_rust_settings::{Json, StationLetter};
pub use wsjt_rust_ui::{ShackValue, StationItem, StationValue};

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
                members.push(("message".into(), string(&message)));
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

/// The answer held longest comes, the others stay held.
pub fn release_oldest(page: &mut Page) {
    page.eval("__wsjtRust.releaseOldest()");
    page.settle();
}

/// The link of the request held longest fails before its answer.
pub fn fail_oldest(page: &mut Page) {
    page.eval("__wsjtRust.failOldest()");
    page.settle();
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
    //! every line that can stand in its layout. All is measured in the pixels
    //! of the window: by the boxes of the elements and by what lies at a place of it.

    use std::collections::BTreeMap;

    use crate::prelude::*;
    use crate::tc_010_021_frame::detached_and_kept;
    use wsjt_rust_auto::{NextStation, WaitReason};
    use wsjt_rust_bandpicture::{HearingCondition, OtherStationHearing};
    use wsjt_rust_qso::{LeaveCount, StartRefusal};
    use wsjt_rust_radiocontroller::{AudioCondition, RadioNotReady};
    use wsjt_rust_ranking::{ContestTally, RankedMessage};
    use wsjt_rust_settings::contest_table;
    use wsjt_rust_shacklog::{
        LoTWUploadCause, LoTWUploadFailure, LogQSO, LogWithoutStationLocation, QSOKept,
        UDPCondition, UDPTargetCondition,
    };

    /// A window exercised by the operating screen tests.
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
        pub fn origin(self, page: &mut Page) -> (f64, f64) {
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
    /// the lines and problems that show, and what cuts a box off. A row of a list may lie outside the box
    /// that scrolls it; what lies in an overlay is none of the layout.
    const COMMON: &str = "
  const near = 0.6;
  const box = (e) => e.getBoundingClientRect();
  const shows = (e) => { const b = box(e);
    return b.width > 0 && b.height > 0 && win.getComputedStyle(e).visibility !== 'hidden'; };
  const nameOf = (e) => `${e.tagName} ${JSON.stringify({ ...e.dataset })} '${e.textContent.trim().slice(0, 30)}'`;
  const inLayout = (e) => shows(e) && !e.closest('[data-row], [data-overlay]');
  const controls = () => [...doc.querySelectorAll('button, select, input, textarea')].filter(inLayout);
  const lines = () => [...doc.querySelectorAll('[data-text], [data-value], [data-entry]:not(button)')]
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
    pub fn not_whole(page: &mut Page, window: Window) -> Vec<String> {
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

    /// Heights of controls and persistent text in window pixels, keyed by name.
    #[track_caller]
    pub fn heights(page: &mut Page, window: Window) -> BTreeMap<String, f64> {
        let found = window.run(
            page,
            "const seen = new Map(); const out = []; \
             const put = (name, height) => { const n = (seen.get(name) ?? 0) + 1; seen.set(name, n); \
               out.push([`${name} ${n}`, height]); }; \
             const ui = doc.querySelector('[data-ui=\"station\"][data-station=\"A\"]'); \
             for (const e of controls()) if (ui.contains(e) && !e.closest('[data-entry]')) { \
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
        page.items(A, period(start, many_messages(start, 1)));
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

    /// Band Activity is scrolled down by a few rows, as by the operator.
    pub fn scroll_band_activity(page: &mut Page, window: Window) {
        window.run(
            page,
            &format!("{BAND_LIST} list.scrollTop = 40; return null;"),
        );
        page.settle();
        // A high window shows every row, and then nothing scrolls.
        let is_down = window.run(
            page,
            &format!(
                "{BAND_LIST} return list.scrollTop > 0 || list.scrollHeight <= list.clientHeight;"
            ),
        );
        assert_eq!(
            is_down,
            Json::Bool(true),
            "{window:?}: Band Activity is scrolled down where it can be"
        );
    }

    /// Band Activity is scrolled to its end, as by the operator: its last row stands at the lower edge of
    /// the list, by a pixel, with no empty room below it. A list that shows every row stays at its top.
    #[track_caller]
    pub fn scroll_band_activity_to_its_end(page: &mut Page, window: Window, when: &str) {
        window.run(
            page,
            &format!("{BAND_LIST} list.scrollTop = list.scrollHeight; return null;"),
        );
        page.settle();
        let found = window.run(
            page,
            &format!(
                "{BAND_LIST} const last = [...list.querySelectorAll('[data-row=\"received\"]')].at(-1); \
                 return [list.scrollTop, box(list).bottom - box(last).bottom];"
            ),
        );
        let Json::Array(found) = found else {
            panic!("the end of the list: {}", found.text());
        };
        let (scrolled, room) = (number(&found[0]), number(&found[1]));
        let shows_every_row = scrolled == 0.0 && room >= 0.0;
        assert!(
            shows_every_row || room.abs() <= 1.0,
            "{window:?}, {when}: at the end of Band Activity its last row must stand at the lower edge \
             of the list, or the operator looks at empty room instead of stations: {room} px below it, \
             scrolled by {scrolled}"
        );
    }

    /// Band Activity is scrolled up to its top, as by the operator.
    #[track_caller]
    pub fn scroll_band_activity_to_its_top(page: &mut Page, window: Window) {
        window.run(
            page,
            &format!("{BAND_LIST} list.scrollTop = 0; return null;"),
        );
        page.settle();
        assert_band_activity_at_its_top(page, window, "scrolled up");
    }

    /// Band Activity is at its top: its first row stands whole in the list.
    #[track_caller]
    pub fn assert_band_activity_at_its_top(page: &mut Page, window: Window, when: &str) {
        let found = window.run(
            page,
            &format!(
                "{BAND_LIST} const first = list.querySelector('[data-row=\"received\"]'); \
                 return list.scrollTop === 0 && isInside(box(first), box(list));"
            ),
        );
        assert_eq!(
            found,
            Json::Bool(true),
            "{window:?}, {when}: Band Activity is at its top, where the best stations stand"
        );
    }

    const BAND_LIST: &str =
        "const list = doc.querySelector('[data-ui=\"station\"][data-station=\"A\"] \
        [data-part=\"band_activity\"] .list');";

    /// Where the rows of Band Activity stand in the window: the message of each, its left and its upper
    /// edge.
    pub fn row_places(page: &mut Page, window: Window) -> Vec<(String, [f64; 2])> {
        page.settle();
        let rows = window.run(
            page,
            &format!(
                "{BAND_LIST} return [...list.querySelectorAll('[data-row=\"received\"]')] \
                   .map((row) => [row.dataset.message, box(row).left, box(row).top]);"
            ),
        );
        let Json::Array(rows) = rows else {
            panic!("the rows: {}", rows.text());
        };
        assert!(rows.len() >= 40, "only {} rows", rows.len());
        rows.iter()
            .map(|row| match row {
                Json::Array(three) => match three.as_slice() {
                    [Json::String(name), left, top] => (name.clone(), [number(left), number(top)]),
                    _ => panic!("a row: {}", row.text()),
                },
                _ => panic!("a row: {}", row.text()),
            })
            .collect()
    }

    /// No row of Band Activity has moved, by half a pixel of the window.
    #[track_caller]
    pub fn assert_rows_stay(
        page: &mut Page,
        window: Window,
        before: &[(String, [f64; 2])],
        when: &str,
    ) {
        let now = row_places(page, window);
        assert_eq!(now.len(), before.len(), "{window:?}, {when}: the same rows");
        let moved: Vec<_> = now
            .iter()
            .zip(before)
            .filter(|((name, is), (name_before, was))| {
                name != name_before || (0..2).any(|side| (is[side] - was[side]).abs() > 0.5)
            })
            .collect();
        assert!(
            moved.is_empty(),
            "{window:?}, {when}: {} rows moved under the pointer, so a double-click calls another \
             station; the first: {:?}",
            moved.len(),
            moved.first()
        );
    }

    /// The height of the list of Band Activity, in pixels of the window.
    pub fn list_height(page: &mut Page, window: Window) -> f64 {
        number(&window.run(page, &format!("{BAND_LIST} return box(list).height;")))
    }

    // --- Every line and problem that can stand in the layout.

    /// External logs that are not reached, each a problem of the station.
    pub fn failed_logs(count: usize) -> StationValue {
        let target = |n| UDPTargetCondition {
            address: format!("192.168.1.{n}"),
            port: 2237,
            condition: UDPCondition::SendFailed,
        };
        StationValue::UdpConditions((10..10 + count).map(target).collect())
    }

    /// Six problems at once: the receiver, the radio with its next attempt, the slice audio, two external
    /// logs, and a failed LoTW upload with its longest text.
    pub fn give_six_problems(page: &mut Page) {
        // The longest callsign the log takes, without a station location.
        let callsign = "PJ4/KA1AB/P";
        page.shack(vec![
            ShackValue::RadioNotReady(vec![RadioNotReady::LinkMissing]),
            ShackValue::RetryAfterMs(Some(30_000)),
            ShackValue::LogsWithoutStationLocation(vec![LogWithoutStationLocation {
                callsign: callsign.into(),
                not_sent: 125,
            }]),
            ShackValue::LotwUploadFailures(vec![LoTWUploadFailure {
                callsign: callsign.into(),
                cause: LoTWUploadCause::SignedFileUnreadable,
                not_sent: 125,
            }]),
        ]);
        page.station(
            A,
            vec![
                StationValue::SliceLive(false),
                StationValue::AudioCondition(AudioCondition::AudioRefused),
                failed_logs(2),
            ],
        );
        page.settle();
    }

    /// The six problems are over.
    pub fn end_six_problems(page: &mut Page) {
        page.shack(vec![
            ShackValue::RadioNotReady(Vec::new()),
            ShackValue::RetryAfterMs(None),
            ShackValue::LogsWithoutStationLocation(Vec::new()),
            ShackValue::LotwUploadFailures(Vec::new()),
        ]);
        page.station(
            A,
            vec![
                StationValue::SliceLive(true),
                StationValue::AudioCondition(AudioCondition::AudioRunning),
                failed_logs(0),
            ],
        );
        page.settle();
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

    /// The page keeps the notice until the test advances its clock.
    pub fn logged_item(call: &str) -> wsjt_rust_ui::SourcedItem {
        sourced(StationItem::QsoKept(QSOKept { qso: logged(call) }))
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

    /// The values of station A by which each line above the lists has a text: whom it calls, what the band
    /// picture says of the reception, and the attenuator and a preamp on.
    fn values_of_the_heads() -> Vec<StationValue> {
        vec![
            StationValue::OtherCallsign(Some("K1ABC".into())),
            StationValue::HeardBy(vec!["W1AW".into(), "JA1AAA".into()]),
            StationValue::HeardByCount(Some(2)),
            StationValue::OtherStationHearing(Some(OtherStationHearing {
                callsign: "K1ABC".into(),
                condition: HearingCondition::Heard,
                spot_seconds: Some(T0 / 1000),
                snr_db: Some(-12),
            })),
            StationValue::ReceptionReportLost(true),
            StationValue::ActualAttenuatorDb(Some(20)),
            StationValue::ActualPreamp(Some(2)),
            // A contest is selected, so no strategy shows; that the continent is not known does.
            StationValue::OwnContinent(None),
        ]
    }

    /// Every line above the lists shows its text. The period that starts then comes decoded late, under a
    /// contest, with more messages than Band Activity shows at once.
    pub fn give_the_heads(page: &mut Page, start: i64) {
        let contest = contest_table().into_iter().next().expect("a contest");
        page.shack(vec![
            ShackValue::SelectedContest(Box::new(Some(contest))),
            ShackValue::ContestSelectedAt(Some("2026-12-20T11:00:00Z".into())),
        ]);
        page.station(A, values_of_the_heads());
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
        let facts = messages
            .into_iter()
            .map(|message| sourced(StationItem::RankedMessage(Box::new(message))));
        let order = sourced(StationItem::RankedList(Box::new(list)));
        page.items(A, facts.chain([order]));
    }

    /// What comes and goes beside the lists: its name, and what makes it come.
    pub type Coming = (&'static str, fn(&mut Page, Window));

    /// Every line below the buttons, a result of the station and one of the shack, and the six problems.
    pub const COMING: [Coming; 7] = [
        ("the notice of a QSO logged", |page, _| {
            page.item(A, logged_item("K1ABC"));
        }),
        // Before Auto is on, which holds the choice of the mode.
        ("a result of the station", |page, window| {
            refuse_a_mode(page, window, "Refused: a QSO runs");
        }),
        ("a result of the shack", |page, window| {
            // It stands on the page itself, in no window of a station.
            if window != Window::Detached {
                page.refuse("emergency_halt_request", 409, "notNow", "Refused once");
                halt_on_the_bar(page);
                page.wait(
                    "document.body.innerText.includes('Refused once')",
                    "the refusal shows in the ShackUI's result line",
                );
            }
        }),
        (
            "why Auto waits, the calls left and the CQ pause",
            |page, _| {
                page.station(
                    A,
                    vec![
                        StationValue::AutoOn(true),
                        StationValue::WaitReason(Some(WaitReason::CallsignOrGridUnusable)),
                        StationValue::LeaveCount(Some(LeaveCount {
                            remaining: 3,
                            staying: true,
                        })),
                        StationValue::CqPauseLeft(Some(2)),
                    ],
                );
            },
        ),
        ("the next station", |page, _| {
            // At its longest: the reason of the most words, and a callsign of 11 characters.
            let next = NextStation {
                callsign: "PJ4/KA1AB/P".into(),
                start_refusal: Some(StartRefusal::CallsignsNotSendable),
            };
            page.station(A, vec![StationValue::NextStation(Some(next))]);
        }),
        ("the limit of the Hound", |page, _| {
            page.station(A, vec![StationValue::HoundLimitReached(true)]);
        }),
        ("six problems at once", |page, _| give_six_problems(page)),
    ];

    /// The Emergency halt of the bar is pressed.
    fn halt_on_the_bar(page: &mut Page) {
        page.eval(&format!(
            "__wsjtRust.one({}).click()",
            quoted(&shack_at(&act("emergency_halt_request")))
        ));
        page.settle();
    }

    /// All of `COMING` goes again, but for the notice of the QSO logged, which goes by its time.
    pub fn end_what_came(page: &mut Page, window: Window) {
        end_six_problems(page);
        page.station(
            A,
            vec![
                StationValue::AutoOn(false),
                StationValue::WaitReason(None),
                StationValue::LeaveCount(None),
                StationValue::CqPauseLeft(None),
                StationValue::NextStation(None),
                StationValue::HoundLimitReached(false),
            ],
        );
        page.settle();
        // The next request empties a result.
        window.run(
            page,
            &format!(
                "doc.querySelector({}).click(); return null;",
                quoted(&a(&act("start_cq")))
            ),
        );
        halt_on_the_bar(page);
    }

    /// Each line has its text, and each of the six problems its entry.
    #[track_caller]
    pub fn assert_all_lines_shown(page: &mut Page, window: Window) {
        let missing = texts_of(window.run(
            page,
            "const ui = doc.querySelector('[data-ui=\"station\"][data-station=\"A\"]'); const missing = []; \
             for (const name of ['auto', 'next_station', 'hound_limit', 'logged', 'result', 'strategy', 'contest', 'late', 'heard']) { \
               const e = ui.querySelector(`[data-text=\"${name}\"]`); \
               if (!e || !shows(e) || e.textContent.trim() === '') missing.push(name); } \
             const lost = ui.querySelector('[data-value=\"reception_report_lost\"]'); \
             if (!lost || !shows(lost) || lost.textContent.trim() === '') missing.push('reception_report_lost'); \
             const told = [...ui.querySelectorAll('.problems [data-entry]')].filter(shows).map((e) => e.dataset.entry).sort().join(' '); \
             const wanted = 'audio_not_ready external_log_failed external_log_failed lotw_upload_failed radio_not_ready receiver_not_ready'; \
             if (told !== wanted) missing.push(`the six problems: ${told}`); \
             return missing;",
        ));
        assert!(missing.is_empty(), "{window:?}: not shown: {missing:?}");
    }
}
