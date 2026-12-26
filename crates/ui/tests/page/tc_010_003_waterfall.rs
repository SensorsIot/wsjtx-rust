//! TC-010-003: the waterfall, its rows and its marks ('CL-006-08'). Receive's rows, free slots and
//! level come over the socket as the shack gives them; what the waterfall draws is read from its
//! canvas, its marks by the names page.mjs gives them.

use crate::prelude::fit::*;
use crate::prelude::*;
use crate::spectrum::*;
use wsjt_rust_receive::{LevelMark, ReceiveNotReady};
use wsjt_rust_settings::{DisplaySettingChange, OperatingMode, Theme, WaterfallRows};

/// The levels of the tests, and their colour indexes at the base display (Zero 0, Gain 50,
/// flatten on): 10 is 51, 30 is 153.
const OLDER: u8 = 10;
const NEWER: u8 = 30;

/// The colour of a level at the base display.
fn colour_of(page: &mut Page, level: u8) -> Rgb {
    let reference = reference_dbfs(page);
    colour(
        page,
        expected_index(
            level,
            wsjt_rust_settings::DisplaySettings::ZERO_DB,
            wsjt_rust_settings::DisplaySettings::GAIN_DB,
            true,
            reference,
        ),
    )
}

/// The count of runs of this colour in a column.
fn runs_of(column: &[Rgb], colour: Rgb) -> Vec<usize> {
    runs(column)
        .into_iter()
        .filter(|(c, _)| *c == colour)
        .map(|(_, height)| height)
        .collect()
}

/// The order of these colours in a column from the top down, each run once, whatever its height:
/// a gap row is one row high, at the base speed less than two pixels, so `bands` would drop it.
/// Pixels of any other colour (the thin line of a period, an edge between rows) are passed over.
fn order_of(column: &[Rgb], colours: &[Rgb]) -> Vec<Rgb> {
    let mut out: Vec<Rgb> = Vec::new();
    for (colour, _) in runs(column) {
        if colours.contains(&colour) && out.last() != Some(&colour) {
            out.push(colour);
        }
    }
    out
}

/// The self-test of `order_of`: a one-pixel run counts, other colours are passed over.
#[test]
fn order_of_keeps_one_pixel_runs_of_its_colours() {
    let (n, g, o, line) = ([1, 1, 1], [2, 2, 2], [3, 3, 3], [9, 9, 9]);
    let column = [n, n, line, n, g, n, n, o, o, line];
    assert_eq!(order_of(&column, &[n, g, o]), [n, g, n, o]);
    assert_eq!(bands(&column), [n, o], "bands drops the gap");
}

/// The base: the setting detailed, rows in their time, the same source, free slots, a normal level,
/// no spectrum line, no drag. The page asks for detailed rows; the newest rows stand on top, each
/// level in its own colour, without a gap; the pointer reads the frequency and the level under it;
/// each free slot is a bar of FREE_SLOT_MARKS.BAR_HEIGHT_PX directly above the waterfall over its
/// range, without text; the receive level stands beside it without a mark and nothing says receive
/// is not ready; the strip lies below; the span fits the width.
// Proves: TC-010-003-P
// Factor: base
#[test]
fn the_detailed_rows_stand_newest_on_top_with_their_marks() {
    let mut page = open(base_with(free_slots(&[(800, 850), (1500, 1550)])));
    assert_eq!(
        last_subscription(&mut page, "A").as_deref(),
        Some("spectrum.detail")
    );
    let at = give_detailed(&mut page, FIRST, 5, OLDER, false);
    give_detailed(&mut page, at, 5, NEWER, false);
    let older = colour_of(&mut page, OLDER);
    let newer = colour_of(&mut page, NEWER);
    let gap = fixed_colour(&mut page, "GAP_COLOUR");
    for share in [0.1, 0.5, 0.9] {
        let column = column(&mut page, share);
        let shown = bands(&column);
        let at_newer = shown.iter().position(|c| *c == newer);
        let at_older = shown.iter().position(|c| *c == older);
        assert_eq!(at_newer, Some(0), "the newest rows on top: {shown:?}");
        assert!(
            at_older.is_some_and(|o| o > 0),
            "the older rows below: {shown:?}"
        );
        assert!(!column.contains(&gap), "no gap between rows in their time");
    }

    let [left, top, right, bottom] = place(&mut page, &canvas());
    let x = x_of(&mut page, 1000.0) + 0.4;
    hover(&mut page, x, top + 2.0);
    let expected_hz = hz_at(&mut page, x).round();
    let pointer = a("[data-pointer]");
    let read_hz: f64 = page
        .attr(&pointer, "data-hz")
        .expect("the pointer's frequency")
        .parse()
        .expect("a number of Hz");
    assert_eq!(read_hz, expected_hz);
    assert_eq!(
        page.attr(&pointer, "data-level").as_deref(),
        Some(NEWER.to_string().as_str())
    );

    let bar_height = number(
        &member(&page.words("FREE_SLOT_MARKS"), "BAR_HEIGHT_PX")
            .cloned()
            .expect("BAR_HEIGHT_PX"),
    ) * fraction(&mut page);
    for (lo, hi) in [(800, 850), (1500, 1550)] {
        let [bar_left, bar_top, bar_right, bar_bottom] = place(&mut page, &slot(lo, hi));
        assert!(
            (bar_bottom - bar_top - bar_height).abs() < 0.5,
            "{lo}-{hi} high"
        );
        assert!((bar_bottom - top).abs() <= 1.0, "{lo}-{hi} directly above");
        let lo_x = x_of(&mut page, lo as f64);
        let hi_x = x_of(&mut page, hi as f64);
        assert!((bar_left - lo_x).abs() <= 1.0, "{lo}-{hi} from its lo_hz");
        assert!((bar_right - hi_x).abs() <= 1.0, "{lo}-{hi} to its hi_hz");
        assert_eq!(page.shown_text(&slot(lo, hi)), "", "a bar carries no text");
    }

    let level = page.shown_text(&a(&line("receive_level")));
    assert!(level.contains("30"), "the receive level in dB: {level}");
    assert!(!level.contains("Audio level low") && !level.contains("Audio overdriven"));
    assert!(!page.visible(&a(&line("not_ready"))));
    assert!(!page.visible(&spectrum_line()));

    let [_, strip_top, _, _] = place(&mut page, &a(&control("rx_offset")));
    assert!(strip_top >= bottom - 1.0, "the strip below the waterfall");
    let width = number(&page.eval("window.innerWidth"));
    assert!(left >= 0.0 && right <= width, "the span fits the width");
}

// Proves: TC-010-003-P
// Factor: rows=thin
#[test]
fn thin_asks_for_the_spectrum_rows_and_draws_them() {
    let mut page = open_base();
    page.shack(vec![rows(WaterfallRows::Thin)]);
    page.settle();
    assert_eq!(
        last_subscription(&mut page, "A").as_deref(),
        Some("spectrum.thin")
    );
    let mut at = FIRST;
    for _ in 0..4 {
        page.advance(THIN_MS);
        page.item(A, thin_row(at, NEWER));
        at += samples(THIN_MS);
    }
    let newer = colour_of(&mut page, NEWER);
    let column = column(&mut page, 0.5);
    assert_eq!(bands(&column).first(), Some(&newer));
}

// Proves: TC-010-003-P
// Factor: rows=off
#[test]
fn off_asks_for_no_rows_and_shows_neither_rows_nor_free_slots() {
    let mut page = open(base_with(free_slots(&[(800, 850)])));
    give_detailed(&mut page, FIRST, 5, NEWER, false);
    page.shack(vec![rows(WaterfallRows::Off)]);
    page.settle();
    assert_eq!(
        last_subscription(&mut page, "A").as_deref(),
        Some("spectrum.off")
    );
    assert_eq!(
        page.count(&a("[data-slot]")),
        0,
        "the rows off remove the bars"
    );
    let newer = colour_of(&mut page, NEWER);
    if page.visible(&canvas()) {
        assert!(!column(&mut page, 0.5).contains(&newer), "no row is shown");
    }
}

// Proves: TC-010-003-P
// Factor: rowFlow=gap
#[test]
fn a_row_not_given_in_its_time_is_one_grey_gap() {
    assert_one_gap(open_base());
}

/// A row that is not given leaves one gap of its height between the rows on either side of it.
#[track_caller]
fn assert_one_gap(mut page: Page) {
    let at = give_detailed(&mut page, FIRST, 3, NEWER, false);
    page.advance(DETAILED_MS);
    give_detailed(&mut page, at + samples(DETAILED_MS), 3, NEWER, false);
    let gap = fixed_colour(&mut page, "GAP_COLOUR");
    let newer = colour_of(&mut page, NEWER);
    let height = detailed_height(&mut page);
    let column = column(&mut page, 0.5);
    let gaps = runs_of(&column, gap);
    assert_eq!(gaps.len(), 1, "one gap: {:?}", runs(&column));
    assert!((gaps[0] as f64 - height).abs() <= 1.0, "one row high");
    let shown = order_of(&column, &[newer, gap]);
    assert_eq!(shown, [newer, gap, newer], "between the rows");
}

/// The height of a detailed row at the base speed in pixels of the window.
fn detailed_height(page: &mut Page) -> f64 {
    let speed = wsjt_rust_settings::DisplaySettings::SPEED;
    row_height(page, DETAILED_MS, speed) * fraction(page)
}

/// The base station in the smallest window, where a detailed row is lower than a pixel.
#[track_caller]
fn open_smallest() -> Page {
    let mut page = Window::Smallest.open();
    let height = detailed_height(&mut page);
    assert!(height < 1.0, "a row of {height} px");
    page
}

/// A gap shows also where a row is lower than a pixel, wherever it falls between two pixels: the
/// rows that come after it move it down by a part of a pixel each.
// Proves: TC-010-003-E
// Factor: rowFlow=gap; in a window of 800x600, from the requirement
#[test]
fn in_the_smallest_window_a_gap_shows_wherever_it_falls() {
    let mut page = open_smallest();
    let gap = fixed_colour(&mut page, "GAP_COLOUR");
    let newer = colour_of(&mut page, NEWER);
    let at = give_detailed(&mut page, FIRST, 6, NEWER, false);
    page.advance(DETAILED_MS);
    let mut at = at + samples(DETAILED_MS);
    for after in 1..=12 {
        at = give_detailed(&mut page, at, 1, NEWER, false);
        let column = column(&mut page, 0.5);
        let gaps = runs_of(&column, gap);
        assert_eq!(gaps.len(), 1, "{after} rows after it: {:?}", runs(&column));
        // Until the rows above it fill a pixel the gap may be the first that shows.
        let shown = order_of(&column, &[newer, gap]);
        assert!(shown.ends_with(&[gap, newer]), "{after}: {shown:?}");
    }
}

/// The thin line at a period's start shows also where a row is lower than a pixel, wherever it falls.
// Proves: TC-010-003-E
// Factor: rowFlow=continuous; the line of a period in a window of 800x600, from the requirement
#[test]
fn in_the_smallest_window_the_line_of_a_period_shows_wherever_it_falls() {
    let mut page = open_smallest();
    let newer = colour_of(&mut page, NEWER);
    // The last second of the base period.
    let mut at = give_detailed(&mut page, 14 * SAMPLES_PER_SECOND, 5, NEWER, false);
    let before = column(&mut page, 0.5);
    let ground = *before.last().expect("the empty waterfall below the rows");
    let lines = |column: &[Rgb]| -> usize {
        runs(column)
            .iter()
            .filter(|(colour, _)| *colour != newer && *colour != ground)
            .count()
    };
    assert_eq!(lines(&before), 0, "no period has started: {before:?}");
    for after in 0..12 {
        page.advance(DETAILED_MS);
        page.item(A, detailed_row_of(at, NEWER, false, T0 + 15_000));
        at += samples(DETAILED_MS);
        let now = column(&mut page, 0.5);
        assert_eq!(lines(&now), 1, "{after} rows after it: {:?}", runs(&now));
    }
}

// Proves: TC-010-003-P
// Factor: rowFlow=transmitRun
#[test]
fn a_run_of_transmit_rows_is_one_dark_red_band_in_every_theme() {
    let mut page = open_base();
    let at = give_detailed(&mut page, FIRST, 3, OLDER, false);
    let at = give_detailed(&mut page, at, 4, NEWER, true);
    give_detailed(&mut page, at, 3, OLDER, false);
    let transmit = fixed_colour(&mut page, "TRANSMIT_COLOUR");
    let gap = fixed_colour(&mut page, "GAP_COLOUR");
    let older = colour_of(&mut page, OLDER);
    let newer = colour_of(&mut page, NEWER);
    let dark = column(&mut page, 0.5);
    assert_eq!(runs_of(&dark, transmit).len(), 1, "one band");
    assert!(
        !dark.contains(&newer),
        "the transmit rows' levels are not drawn"
    );
    assert!(!dark.contains(&gap), "a transmit run is no gap");
    assert_eq!(&bands(&dark)[..3], &[older, transmit, older]);

    page.shack(vec![theme(Theme::Day)]);
    page.settle();
    assert_eq!(
        column(&mut page, 0.5),
        dark,
        "the dark ground and the dark red stay in the day theme"
    );
}

// Proves: TC-010-003-P
// Factor: source=bandOrOperatingMode
#[test]
fn a_new_band_or_operating_mode_begins_an_empty_waterfall() {
    let mut page = open_base();
    let newer = colour_of(&mut page, NEWER);
    give_detailed(&mut page, FIRST, 5, NEWER, false);
    page.station(A, vec![StationValue::Band(Some("40m".into()))]);
    page.settle();
    assert!(
        !column(&mut page, 0.5).contains(&newer),
        "empty after the band"
    );

    give_detailed(&mut page, FIRST + samples(10_000), 5, NEWER, false);
    page.station(A, vec![StationValue::OperatingMode(OperatingMode::Ft4)]);
    page.settle();
    assert!(
        !column(&mut page, 0.5).contains(&newer),
        "empty after the OperatingMode"
    );
}

/// The station goes to another working frequency of its band: the rows stay as they are, and the
/// next rows come on top of them without a gap.
// Proves: TC-010-003-E
#[test]
fn another_dial_on_the_same_band_leaves_the_rows() {
    let mut page = open_base();
    let at = give_detailed(&mut page, FIRST, 5, OLDER, false);
    let older = colour_of(&mut page, OLDER);
    let newer = colour_of(&mut page, NEWER);
    let gap = fixed_colour(&mut page, "GAP_COLOUR");
    let before = column(&mut page, 0.5);
    assert!(before.contains(&older), "the rows show");
    page.station(A, dial_on_the_same_band());
    page.settle();
    let dial = page.shown_text(&a(&value("actual_dial_frequency")));
    assert!(dial.contains("14.090000"), "the new dial shows: {dial}");
    assert_eq!(column(&mut page, 0.5), before, "the rows stay");
    give_detailed(&mut page, at, 5, NEWER, false);
    let after = column(&mut page, 0.5);
    assert_eq!(order_of(&after, &[newer, gap, older]), [newer, older]);
}

// Proves: TC-010-003-P
// Factor: source=afterLoss
#[test]
fn after_a_loss_of_the_slice_audio_the_rows_stay_with_one_gap_row() {
    let mut page = open_base();
    let at = give_detailed(&mut page, FIRST, 3, OLDER, false);
    page.station(
        A,
        vec![
            StationValue::ReceiveReady(false),
            StationValue::NotReadyReason(Some(ReceiveNotReady::NoSliceAudio)),
        ],
    );
    page.advance(2000);
    page.station(
        A,
        vec![
            StationValue::ReceiveReady(true),
            StationValue::NotReadyReason(None),
        ],
    );
    give_detailed(&mut page, at + samples(2000), 3, NEWER, false);
    let gap = fixed_colour(&mut page, "GAP_COLOUR");
    let older = colour_of(&mut page, OLDER);
    let newer = colour_of(&mut page, NEWER);
    let height = detailed_height(&mut page);
    let column = column(&mut page, 0.5);
    let gaps = runs_of(&column, gap);
    assert_eq!(gaps.len(), 1, "one gap for the loss: {:?}", runs(&column));
    assert!((gaps[0] as f64 - height).abs() <= 1.0, "one row high");
    assert_eq!(
        order_of(&column, &[newer, gap, older]),
        [newer, gap, older],
        "the rows stay"
    );
}

// Proves: TC-010-003-P
// Factor: freeSlots=touching
#[test]
fn two_touching_free_slots_show_a_gap_between_their_bars() {
    let mut page = open(base_with(free_slots(&[(800, 850), (850, 900)])));
    let [_, _, first_right, _] = place(&mut page, &slot(800, 850));
    let [second_left, _, _, _] = place(&mut page, &slot(850, 900));
    assert!(first_right < second_left, "a gap between the bars");
}

// Proves: TC-010-003-P
// Factor: freeSlots=none
#[test]
fn no_free_slot_status_or_one_without_slots_removes_the_bars() {
    let mut page = open(base_with(free_slots(&[(800, 850)])));
    assert!(page.exists(&slot(800, 850)));
    page.station(A, vec![StationValue::FreeSlotStatus(None)]);
    page.settle();
    assert_eq!(page.count(&a("[data-slot]")), 0, "none removes them");

    page.station(A, vec![free_slots(&[(800, 850)])]);
    page.settle();
    assert!(page.exists(&slot(800, 850)), "each status redraws them");
    page.station(A, vec![free_slots(&[])]);
    page.settle();
    assert_eq!(page.count(&a("[data-slot]")), 0, "a status without slots");
}

// Proves: TC-010-003-P
// Factor: level=low
#[test]
fn a_low_level_mark_says_audio_level_low() {
    let mut page = open(base_with(StationValue::LevelMark(Some(LevelMark::Low))));
    let level = page.shown_text(&a(&line("receive_level")));
    assert!(level.contains("Audio level low"), "{level}");
}

// Proves: TC-010-003-P
// Factor: level=high
#[test]
fn a_high_level_mark_says_audio_overdriven() {
    let mut page = open(base_with(StationValue::LevelMark(Some(LevelMark::High))));
    let level = page.shown_text(&a(&line("receive_level")));
    assert!(level.contains("Audio overdriven"), "{level}");
}

// Proves: TC-010-003-P
// Factor: level=notReady
#[test]
fn receive_not_ready_shows_why() {
    let mut page = open(with_station(
        base_with(StationValue::ReceiveReady(false)),
        StationValue::NotReadyReason(Some(ReceiveNotReady::NoSliceAudio)),
    ));
    let reason = in_words(&mut page, "not_ready_reason", "no_slice_audio");
    assert_eq!(
        page.shown_text(&a(&line("not_ready"))),
        format!("Receive not ready · {reason}")
    );
}

// Proves: TC-010-003-P
// Factor: spectrumLine=true
#[test]
fn the_spectrum_line_stands_above_the_waterfall_while_it_is_on() {
    let mut page = open_shack(with_shack(
        shack_base(),
        display_with(|d| d.spectrum_line = true),
    ));
    give_detailed(&mut page, FIRST, 3, NEWER, false);
    assert!(page.visible(&spectrum_line()));
    let [line_left, _, line_right, line_bottom] = place(&mut page, &spectrum_line());
    let [left, top, right, _] = place(&mut page, &canvas());
    assert!(line_bottom <= top + 1.0, "above the waterfall");
    assert!((line_left - left).abs() <= 1.0 && (line_right - right).abs() <= 1.0);
}

// Proves: TC-010-003-P
// Factor: dividerDragged=true
#[test]
fn a_drag_of_the_divider_gives_one_save_shack_of_the_height_at_its_end() {
    let mut page = open_base();
    let [_, top, _, bottom] = place(&mut page, &canvas());
    page.drag(&a(&control("divider")), 60.0);
    let post = page.one_post();
    let DisplaySettingChange::SignalHeightPx(Some(height)) = display_change(&post) else {
        panic!("one signalHeightPx: {post:?}");
    };
    // The setting is the height at full size.
    let expected = (bottom - top + 60.0) / fraction(&mut page);
    assert!(
        (height as f64 - expected).abs() <= 2.0,
        "{height} px after a drag of 60 px from {} px, not {expected}",
        bottom - top
    );
}

/// While the button is down the divider stays under the pointer, everything keeps its size and the
/// page does not scroll. Once the settings give the height, the waterfall has it at full size and
/// everything is smaller, whole and at once.
// Proves: TC-010-003-P, TC-010-003-E
// Factor: window=smallest, dividerDragged=true
#[test]
fn in_the_smallest_window_a_drag_holds_the_size_and_gives_the_height_at_full_size() {
    let window = Window::Smallest;
    let mut page = window.open();
    give_many_rows(&mut page, T0);
    let before = heights(&mut page, window);
    let fraction_before = fraction(&mut page);
    let divider = a(&control("divider"));
    let middle = |page: &mut Page| {
        let [left, top, right, bottom] = place(page, &divider);
        ((left + right) / 2.0, (top + bottom) / 2.0)
    };
    let (x, y) = middle(&mut page);
    page.press_at(x, y, "left", 0);
    for down in [20.0, 60.0, 45.0] {
        page.move_held_to(x, y + down);
        page.settle();
        let (_, now) = middle(&mut page);
        assert!(
            (now - y - down).abs() <= 1.0,
            "{down} px down: the divider stands at {now}, pressed at {y}"
        );
        assert_same_size(&heights(&mut page, window), &before, "during the drag");
        assert_eq!(page.eval("__wsjtRust.scrollsDown()"), Json::Bool(false));
        page.assert_no_post();
    }
    let [_, top, _, bottom] = place(&mut page, &canvas());
    let released = (bottom - top) / fraction_before;
    page.release_at(x, y + 45.0, "left", 0);
    let post = page.one_post();
    let DisplaySettingChange::SignalHeightPx(Some(height)) = display_change(&post) else {
        panic!("one signalHeightPx: {post:?}");
    };
    // A half for the rounding to whole pixels, and a half for the box's own.
    assert!(
        (height as f64 - released).abs() <= 1.0,
        "{height} px for {released} px at full size"
    );
    page.shack(vec![display_with(|d| d.signal_height_px = Some(height))]);
    page.settle();
    let after = share_of(&heights(&mut page, window), &before);
    assert!(after < 1.0, "a higher waterfall needs room: {after}");
    assert_all_whole(&mut page, window, "after the drag");
    let [_, top, _, bottom] = place(&mut page, &canvas());
    let shown = (bottom - top) / fraction(&mut page);
    assert!(
        (shown - height as f64).abs() <= 1.0,
        "{shown} px at full size, set {height}"
    );
}
