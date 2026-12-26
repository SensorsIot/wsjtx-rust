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
