//! The waterfall seen from outside: the rows receive gives it, the colours its canvas shows, where
//! its frequency scale lies, and the subscriptions the page sends the shack.

use crate::prelude::*;
use wsjt_rust_receive::{DetailedSpectrumRow, FreeSlot, FreeSlotStatus, SpectrumRow};

/// The slice audio's samples in a second.
pub const SAMPLES_PER_SECOND: u64 = 12_000;

/// The slice audio of a detailed row, in ms (WsjtRustReceive::DetailedSpectrumRow: 0.2 s).
pub const DETAILED_MS: u64 = 200;

/// The slice audio of a spectrum row, in ms (WsjtRustReceive::SpectrumRow: one second).
pub const THIN_MS: u64 = 1000;

/// The first sample of the rows of a test: 5 s into the base period, so that no period's start
/// line falls among them.
pub const FIRST: u64 = 5 * SAMPLES_PER_SECOND;

/// The right edge of the waterfall's scale, in Hz ('CL-050-01').
pub const SCALE_HZ: f64 = 3000.0;

/// The samples of a row of this length.
pub fn samples(ms: u64) -> u64 {
    ms * SAMPLES_PER_SECOND / 1000
}

/// A detailed row of one level over the whole width, in the base period.
pub fn detailed_row(first_sample: u64, level: u8, transmit_period: bool) -> SourcedItem {
    detailed_row_of(first_sample, level, transmit_period, T0)
}

/// The same in the period that starts then.
pub fn detailed_row_of(
    first_sample: u64,
    level: u8,
    transmit_period: bool,
    period_start_ms: i64,
) -> SourcedItem {
    sourced(StationItem::DetailedSpectrumRow(Box::new(
        DetailedSpectrumRow {
            first_sample,
            levels: [level; 1024],
            transmit_period,
            period_start_ms,
        },
    )))
}

/// A spectrum row of one level over the whole width.
pub fn thin_row(first_sample: u64, level: u8) -> SourcedItem {
    sourced(StationItem::SpectrumRow(SpectrumRow {
        first_sample,
        levels: [level; 128],
        transmit_period: false,
    }))
}

/// Receive gives `count` detailed rows of one level, each when its slice audio has passed; the
/// first sample of the next.
pub fn give_detailed(page: &mut Page, first: u64, count: u32, level: u8, transmit: bool) -> u64 {
    let mut at = first;
    for _ in 0..count {
        page.advance(DETAILED_MS);
        page.item(A, detailed_row(at, level, transmit));
        at += samples(DETAILED_MS);
    }
    at
}

/// The free slots receive gives, each (lo_hz, hi_hz).
pub fn free_slots(slots: &[(i64, i64)]) -> StationValue {
    StationValue::FreeSlotStatus(Some(FreeSlotStatus {
        slots: slots
            .iter()
            .map(|(lo_hz, hi_hz)| FreeSlot {
                lo_hz: *lo_hz,
                hi_hz: *hi_hz,
            })
            .collect(),
        grid_offsets: Vec::new(),
    }))
}

/// Station A's waterfall canvas.
pub fn canvas() -> String {
    a("[data-canvas=\"waterfall\"]")
}

/// Station A's spectrum line.
pub fn spectrum_line() -> String {
    a("[data-canvas=\"spectrum_line\"]")
}

/// Station A's Rx or Tx line.
pub fn offset_line(name: &str) -> String {
    a(&format!("[data-line=\"{name}\"]"))
}

/// The bar of a free slot.
pub fn slot(lo_hz: i64, hi_hz: i64) -> String {
    a(&format!("[data-slot=\"{lo_hz}-{hi_hz}\"]"))
}

/// The shape the pointer has at a place of the window, as the browser computes it for what lies
/// there: `pointer` is the hand.
pub fn pointer_shape(page: &mut Page, x: f64, y: f64) -> String {
    hover(page, x, y);
    match page.eval(&format!(
        "getComputedStyle(document.elementFromPoint({x}, {y})).cursor"
    )) {
        Json::String(shape) => shape,
        other => panic!("the pointer's shape: {}", other.text()),
    }
}

/// Where a frequency lies in the window, by the scale of 'CL-050-01' over the canvas's box.
pub fn x_of(page: &mut Page, hz: f64) -> f64 {
    let [left, _, right, _] = place(page, &canvas());
    left + (right - left) * hz / SCALE_HZ
}

/// The frequency at a place of the window, by the same scale, not rounded.
pub fn hz_at(page: &mut Page, x: f64) -> f64 {
    let [left, _, right, _] = place(page, &canvas());
    (x - left) / (right - left) * SCALE_HZ
}

/// A colour on the canvas.
pub type Rgb = [u8; 3];

fn rgb(json: &Json) -> Rgb {
    let Json::Array(parts) = json else {
        panic!("a colour: {}", json.text());
    };
    let mut out = [0; 3];
    for (at, part) in parts.iter().take(3).enumerate() {
        out[at] = number(part) as u8;
    }
    out
}

/// The colour waterfall.mjs gives a colour index, as the page itself imports it.
pub fn colour(page: &mut Page, index: u8) -> Rgb {
    rgb(&page.eval(&format!(
        "import('/waterfall.mjs').then(m => Array.from(m.colour({index})))"
    )))
}

/// A colour constant of waterfall.mjs: GAP_COLOUR or TRANSMIT_COLOUR.
pub fn fixed_colour(page: &mut Page, name: &str) -> Rgb {
    rgb(&page.eval(&format!(
        "import('/waterfall.mjs').then(m => Array.from(m.{name}))"
    )))
}

/// The height of a row on the canvas by rowHeight of waterfall.mjs, in CSS pixels at full size.
pub fn row_height(page: &mut Page, ms: u64, speed: f64) -> f64 {
    number(&page.eval(&format!(
        "import('/waterfall.mjs').then(m => m.rowHeight({ms}, {speed}))"
    )))
}

/// displayLevels::referenceDbfs, as words.mjs gives it.
pub fn reference_dbfs(page: &mut Page) -> f64 {
    number(
        &member(&page.words("DISPLAY_LEVELS"), "REFERENCE_DBFS")
            .cloned()
            .expect("REFERENCE_DBFS"),
    )
}

/// The colour index 'CL-054-02' gives a level: 0 at black and below, 255 at gain_db above black and
/// higher, between them the share in 255ths rounded. Black is -zero_db for a row that came while
/// flatten was on, else the level of displayLevels::referenceDbfs minus zero_db; a level L is
/// L - 120 dBFS.
pub fn expected_index(
    level: u8,
    zero_db: i64,
    gain_db: i64,
    flattened: bool,
    reference_dbfs: f64,
) -> u8 {
    let reference_level = reference_dbfs + 120.0;
    let black = if flattened {
        -(zero_db as f64)
    } else {
        reference_level - zero_db as f64
    };
    let share = (f64::from(level) - black) / gain_db as f64 * 255.0;
    share.round().clamp(0.0, 255.0) as u8
}

/// The colours of one column of the canvas from its top down, one for each CSS pixel, at this
/// share of its width. The canvas is copied onto a canvas of the test's own, so that its kind of
/// context does not matter.
pub fn column(page: &mut Page, share: f64) -> Vec<Rgb> {
    let found = page.eval(&format!(
        "(() => {{ const c = __wsjtRust.one({}); if (!c) return null; \
         const box = c.getBoundingClientRect(); \
         const o = document.createElement('canvas'); o.width = c.width; o.height = c.height; \
         const g = o.getContext('2d'); g.drawImage(c, 0, 0); \
         const x = Math.min(c.width - 1, Math.floor(c.width * {share})); \
         const d = g.getImageData(x, 0, 1, c.height).data; const per = c.height / box.height; \
         const out = []; for (let y = 0; y < Math.floor(box.height); y++) {{ \
           const i = Math.min(c.height - 1, Math.floor((y + 0.5) * per)) * 4; \
           out.push([d[i], d[i + 1], d[i + 2]]); }} return out; }})()",
        quoted(&canvas())
    ));
    let Json::Array(pixels) = found else {
        panic!("the page shows the waterfall's canvas");
    };
    pixels.iter().map(rgb).collect()
}

/// A column as runs of one colour from the top down: the colour and its height in pixels.
pub fn runs(column: &[Rgb]) -> Vec<(Rgb, usize)> {
    let mut out: Vec<(Rgb, usize)> = Vec::new();
    for pixel in column {
        match out.last_mut() {
            Some((colour, height)) if colour == pixel => *height += 1,
            _ => out.push((*pixel, 1)),
        }
    }
    out
}

/// The colours of the runs of a column from the top down, without the runs of a single pixel (the
/// thin line at a period's start, an edge between rows).
pub fn bands(column: &[Rgb]) -> Vec<Rgb> {
    let mut out: Vec<Rgb> = Vec::new();
    for (colour, height) in runs(column) {
        if height > 1 && out.last() != Some(&colour) {
            out.push(colour);
        }
    }
    out
}

/// The SaveShack an act gives, by the ShackUI's route or a StationUI's: the waterfall gives it
/// over the controls' settingsPort ('CL-006-08'), and the route is not the promise.
#[track_caller]
pub fn save_shack_of(post: &Post) -> wsjt_rust_settings::SaveShack {
    match post.station {
        None => match post.shack_act() {
            wsjt_rust_ui::ShackAct::SaveShack(save) => save,
            other => panic!("a SaveShack: {other:?}"),
        },
        Some(_) => match post.station_act() {
            wsjt_rust_ui::StationAct::SaveShack(save) => save,
            other => panic!("a SaveShack: {other:?}"),
        },
    }
}

/// The one change of a SaveShack of the display settings, given without a revision.
#[track_caller]
pub fn display_change(post: &Post) -> wsjt_rust_settings::DisplaySettingChange {
    let save = save_shack_of(post);
    assert_eq!(
        save.expected_revision, None,
        "a view change without a revision"
    );
    match save.changes.as_slice() {
        [wsjt_rust_settings::SettingChange::DisplaySetting(change)] => *change,
        other => panic!("one display setting: {other:?}"),
    }
}

/// The pointer moves to a place of the window, without a button.
pub fn hover(page: &mut Page, x: f64, y: f64) {
    page.browser.page(
        "Input.dispatchMouseEvent",
        object(vec![
            ("type", string("mouseMoved")),
            ("x", Json::Number(format!("{x}"))),
            ("y", Json::Number(format!("{y}"))),
        ]),
    );
    page.settle();
}

/// The last subscription of the spectrum rows the page sent the shack for a station: its type.
pub fn last_subscription(page: &mut Page, station: &str) -> Option<String> {
    match page.eval(&format!(
        "(() => {{ const all = __wsjtRust.records.sent.map(s => {{ try {{ return JSON.parse(s.text); }} \
         catch (e) {{ return null; }} }}).filter(m => m && String(m.type).startsWith('spectrum.') \
         && m.station === {}); return all.length ? all[all.length - 1].type : null; }})()",
        quoted(station)
    )) {
        Json::String(kind) => Some(kind),
        _ => None,
    }
}
