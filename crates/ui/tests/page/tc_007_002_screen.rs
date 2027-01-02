//! TC-007-002 'The operating screen and its readinesses' (CL-010-16), on the page.

use crate::prelude::fit::*;
use crate::prelude::*;
use wsjt_rust_qso::{HaltQSO, LeaveCount, QSOInLogAlready, StartCQ, StartRefusal, StartRefused};
use wsjt_rust_radiocontroller::{BandRefusal, ChooseBand, HaltCause};
use wsjt_rust_settings::{OperatingMode, Theme};
use wsjt_rust_transmit::TransmitterRefusal;
use wsjt_rust_ui::{
    AnswerItem, SetAuto, StationAct, StationItem, StationValueName, TransmitCondition,
};

/// The box of an element of OwnStation A's StationUI in the window it stands in.
fn place_in(page: &mut Page, window: Window, inside: &str) -> [f64; 4] {
    let found = window.run(
        page,
        &format!(
            "const b = box(doc.querySelector({})); return [b.left, b.top, b.right, b.bottom];",
            quoted(inside)
        ),
    );
    let Json::Array(numbers) = found else {
        panic!("the place of {inside}");
    };
    [0, 1, 2, 3].map(|at| number(&numbers[at]))
}

/// The wide layout has the waterfall across the top, Band Activity
/// below it with Rx Frequency to its right, the controls below the two lists.
#[track_caller]
fn assert_wide_places(page: &mut Page, window: Window) {
    let ui = place_in(page, window, "[data-ui=\"station\"][data-station=\"A\"]");
    let [waterfall, band, rx, controls] =
        ["waterfall", "band_activity", "rx_frequency", "controls"]
            .map(|name| place_in(page, window, &a(&part(name))));
    assert!(
        waterfall[3] <= band[1] + 0.5,
        "the waterfall above Band Activity"
    );
    assert!(
        waterfall[3] <= rx[1] + 0.5,
        "the waterfall above Rx Frequency"
    );
    assert!(
        waterfall[2] - waterfall[0] >= 0.9 * (ui[2] - ui[0]),
        "the waterfall across the width"
    );
    assert!(
        band[2] <= rx[0] + 0.5,
        "Rx Frequency to the right of Band Activity"
    );
    assert!(
        controls[1] + 0.5 >= band[3].max(rx[3]),
        "the controls below the lists"
    );
}

/// The page in this window, no TouchDevice, with a period of more messages than Band Activity shows
/// at once: everything stands whole in its place, and a click on each control meets it.
#[track_caller]
fn shown_whole(window: Window) -> Page {
    let mut page = window.open();
    give_many_rows(&mut page, T0);
    assert_wide_places(&mut page, window);
    assert_all_whole(&mut page, window, "no line shown");
    assert_each_control_met_by_its_click(&mut page, window);
    page.assert_no_post();
    page
}

// The operator must be able to reach the intended control in the whole operating window.
// Proves: TC-007-002
#[test]
fn a_wide_window_shows_the_four_parts_in_their_places_without_scrolling() {
    let mut page = shown_whole(Window::Wide);
    assert_eq!(
        page.shown_text(&format!("{}[data-station=\"A\"]", control("tab"))),
        "A · 20m · Tx on"
    );
    assert_eq!(page.attr("body", "data-theme").as_deref(), Some("dark"));
    assert!(!page.visible(&a(&line("not_ready"))), "receive is ready");
}

// At full size every control must remain visible and respond where it is drawn.
// Proves: TC-007-002
#[test]
fn a_window_of_the_full_size_shows_everything_whole_at_full_size() {
    let mut page = shown_whole(Window::Roomy);
    let fraction = fraction(&mut page);
    assert!((fraction - 1.0).abs() < 1e-6, "{fraction} of full size");
}

// Narrowing the window must leave each control under its own click target.
// Proves: TC-007-002
#[test]
fn a_window_narrower_than_the_least_wide_shows_everything_side_by_side() {
    shown_whole(Window::Narrower);
}

/// Everything stands whole, and text and controls are smaller than at full size, all in the same
/// measure.
#[track_caller]
fn assert_whole_and_smaller(window: Window) {
    let full = full_size();
    let mut page = shown_whole(window);
    let share = share_of(&heights(&mut page, window), &full);
    assert!(share < 0.99, "{window:?}: {share} of full size");
}

// In a small window the operator must still be able to hit the intended control.
// Proves: TC-007-002
#[test]
fn a_small_window_shows_everything_whole_and_smaller() {
    assert_whole_and_smaller(Window::Small);
}

// At the smallest size a click must still reach the control the operator sees.
// Proves: TC-007-002
#[test]
fn the_smallest_window_shows_everything_whole_and_smaller() {
    assert_whole_and_smaller(Window::Smallest);
}

// A detached OwnStation must remain operable when its window shrinks.
// Proves: TC-007-002
#[test]
fn the_window_of_a_detached_station_ui_shows_everything_whole_and_smaller() {
    assert_whole_and_smaller(Window::Detached);
}

/// Every line, result and problem comes, one after the other, and goes again: no row of Band Activity
/// moves and everything keeps its size, the lists alone become lower. With all of them there each stands
/// whole and each control is met by its click. Else the operator calls another OtherStation than
/// the one he aims at, or cannot halt.
#[track_caller]
fn assert_all_lines_change_no_size(window: Window) {
    let mut page = window.open();
    give_many_rows(&mut page, T0);
    let before = heights(&mut page, window);
    give_the_heads(&mut page, T0 + 30_000);
    scroll_band_activity(&mut page, window);
    let rows = row_places(&mut page, window);
    let height = list_height(&mut page, window);
    for (what, comes) in COMING {
        comes(&mut page, window);
        assert_rows_stay(&mut page, window, &rows, what);
        let now = heights(&mut page, window);
        assert_same_size(&now, &before, format!("{window:?}, with {what}"));
    }
    assert_all_lines_shown(&mut page, window);
    assert_all_whole(&mut page, window, "every line and six problems shown");
    let lower = list_height(&mut page, window);
    assert!(
        lower < height,
        "{window:?}: the list gives the room: {lower} of {height}"
    );
    // With Auto off every control that Auto holds can be pressed too.
    page.own_station(A, vec![StationValue::AutoOn(false)]);
    page.settle();
    page.eval("__wsjtRust.records.posts.length = 0");
    assert_each_control_met_by_its_click(&mut page, window);
    page.assert_no_post();

    end_what_came(&mut page, window);
    let logged = |page: &mut Page| {
        let line = quoted(&a(&line("logged")));
        window.run(
            page,
            &format!("return doc.querySelector({line}).innerText.trim();"),
        )
    };
    page.advance(page_constant("MESSAGE_LINES", "LOGGED_SECONDS") as u64 * 1000 - 1);
    assert_eq!(logged(&mut page), string("✓ Logged K1ABC"), "{window:?}");
    page.advance(1);
    assert_eq!(logged(&mut page), string(""), "{window:?}: gone again");
    assert_rows_stay(&mut page, window, &rows, "all gone again");
    let after = heights(&mut page, window);
    assert_same_size(&after, &before, format!("{window:?}, all gone again"));
    let again = list_height(&mut page, window);
    assert!(
        (again - height).abs() <= 0.5,
        "{window:?}: the list has its room again: {again} of {height}"
    );
    assert_rows_stay_at_the_end(&mut page, window);
}

/// The operator has scrolled Band Activity to its end while a line or the problems stand. As they go the
/// list becomes higher and no row moves, else his DoubleClick calls another OtherStation. The empty
/// room this leaves below the last row is gone once he scrolls up and down again, and at the next
/// period.
#[track_caller]
fn assert_rows_stay_at_the_end(page: &mut Page, window: Window) {
    let leave_count = |page: &mut Page, count| {
        page.own_station(A, vec![StationValue::LeaveCount(count)]);
        page.settle();
    };
    let four_left = LeaveCount { remaining: 4 };

    let height = list_height(page, window);
    leave_count(page, Some(four_left));
    let rows = rows_at_the_end(page, window, height, "with the calls left");
    leave_count(page, None);
    assert_rows_stay(page, window, &rows, "the calls left gone, at the end");

    page.items(A, period(T0 + 60_000, many_messages(T0 + 60_000, 201)));
    assert_band_activity_at_its_top(page, window, "at the next period");
    scroll_band_activity_to_its_end(page, window, "at the next period");

    let height = list_height(page, window);
    give_six_problems(page);
    let rows = rows_at_the_end(page, window, height, "with six problems");
    end_six_problems(page);
    assert_rows_stay(page, window, &rows, "the six problems gone, at the end");

    scroll_band_activity_to_its_top(page, window);
    scroll_band_activity_to_its_end(page, window, "scrolled up and down again");
}

/// Something has come that takes room from the list, which was this high: the places of the rows with
/// the list scrolled to its end.
#[track_caller]
fn rows_at_the_end(
    page: &mut Page,
    window: Window,
    height: f64,
    when: &str,
) -> Vec<(String, [f64; 2])> {
    let lower = list_height(page, window);
    assert!(
        lower < height,
        "{window:?}, {when}: the list gives the room: {lower} of {height}"
    );
    scroll_band_activity_to_its_end(page, window, when);
    row_places(page, window)
}

// Showing all status lines must leave the controls under the pointer in a wide window.
// Proves: TC-007-002
#[test]
fn every_line_shown_in_a_wide_window_changes_the_size_of_nothing() {
    assert_all_lines_change_no_size(Window::Wide);
}

// At full size new status lines must leave room for the operator to read the rows.
// Proves: TC-007-002
#[test]
fn every_line_shown_in_a_window_of_the_full_size_changes_the_size_of_nothing() {
    assert_all_lines_change_no_size(Window::Roomy);
}

// In a narrow window a new status must not shift a control during a click.
// Proves: TC-007-002
#[test]
fn every_line_shown_in_a_narrower_window_changes_the_size_of_nothing() {
    assert_all_lines_change_no_size(Window::Narrower);
}

// The operator needs the same targets when more status lines appear in a small window.
// Proves: TC-007-002
#[test]
fn every_line_shown_in_a_small_window_changes_the_size_of_nothing() {
    assert_all_lines_change_no_size(Window::Small);
}

// At the smallest size the operator must still see each status without losing a control.
// Proves: TC-007-002
#[test]
fn every_line_shown_in_the_smallest_window_changes_the_size_of_nothing() {
    assert_all_lines_change_no_size(Window::Smallest);
}

// A detached OwnStation needs steady controls while its status changes.
// Proves: TC-007-002
#[test]
fn every_line_shown_in_a_detached_window_changes_the_size_of_nothing() {
    assert_all_lines_change_no_size(Window::Detached);
}

// On a TouchDevice status updates must leave the intended target under the finger.
// Proves: TC-007-002
#[test]
fn every_line_shown_on_a_touch_device_changes_the_size_of_nothing() {
    assert_all_lines_change_no_size(Window::TouchAtMin);
}

// The operator must be able to distinguish a repeated contact from a new log entry.
// Proves: TC-007-002
#[test]
fn a_qso_in_a_row_shows_that_the_station_is_in_the_log_already_and_not_that_it_was_logged() {
    let mut page = open_base();
    let told = QSOInLogAlready {
        other_callsign: "W9XYZ".into(),
    };
    page.item(A, sourced(StationItem::QsoInLogAlready(told)));
    let logged = a(&line("logged"));
    let stands_ms = page_constant("MESSAGE_LINES", "LOGGED_SECONDS") as u64 * 1000;
    // The whole line: no '✓ Logged' stands in it.
    assert_eq!(page.shown_text(&logged), "W9XYZ is in the log already");
    assert!(page.visible(&logged), "the operator sees the line");
    page.advance(stands_ms - 1);
    assert_eq!(page.shown_text(&logged), "W9XYZ is in the log already");
    page.advance(1);
    assert_eq!(page.text(&logged).unwrap_or_default(), "", "gone again");
}

/// The first rows of Band Activity, and in them the cells, each with its text.
const FIRST_ROWS: &str = "\
    const list = doc.querySelector('[data-ui=\"station\"][data-station=\"A\"] [data-part=\"band_activity\"]'); \
    const rows = [...list.querySelectorAll('[data-row=\"received\"]')].slice(0, 5); \
    const cells = (row) => [...row.querySelectorAll('[data-column]')]; \
    const textBox = (e) => { const range = doc.createRange(); range.selectNodeContents(e); return range.getBoundingClientRect(); };";

/// Where each cell of the first rows and its text stand.
fn cell_places(page: &mut Page, window: Window) -> Vec<String> {
    let places = window.run(
        page,
        &format!(
            "{FIRST_ROWS} const at = (b) => [b.left, b.top, b.right, b.bottom].map((n) => n.toFixed(1)).join(' '); \
             return rows.flatMap((row) => cells(row).map((e) => \
               `${{row.dataset.message}} ${{e.dataset.column}}: ${{at(box(e))}}, text ${{at(textBox(e))}}`));"
        ),
    );
    let places = texts_of(places);
    assert_eq!(places.len(), 5 * 8, "{window:?}: five rows of eight cells");
    places
}

// A hearing report must not hide a callsign or move a row under the pointer.
// Proves: TC-007-002
#[test]
fn a_mark_that_comes_or_goes_moves_and_cuts_no_field_of_a_row_in_any_window() {
    for window in [
        Window::Wide,
        Window::Roomy,
        Window::Narrower,
        Window::Small,
        Window::Smallest,
        Window::Detached,
        Window::Phone,
        Window::TouchAtMin,
        Window::TouchLow,
        Window::TouchNarrow,
    ] {
        let mut page = window.open();
        let mut messages = many_messages(T0, 1);
        // The first row has a text of the greatest length in each column.
        let longest = &mut messages[0];
        longest.decoded_message.content = "<PJ4/K1ABC> <W9XYZ/P> R 570001 IO91NP".into();
        longest.decoded_message.a_priori = Some(7);
        longest.decoded_message.low_confidence = true;
        let entity = longest.dxcc_entity.as_mut().expect("a DXCC entity");
        entity.shown_name = "Saint Peter and Saint Paul Rocks Islands".into();
        longest.grid_distance.as_mut().expect("a distance").km = 19_999;
        page.items(A, period(T0, messages));
        let before = cell_places(&mut page, window);

        // All rows are in FN42: one receiver marks each, and the OtherStation of row 2 is a
        // receiver itself.
        let heard = |callsign: &str| wsjt_rust_bandpicture::SpotReceiver {
            callsign: callsign.into(),
            grid_square: Some("FN42".into()),
            spot_seconds: T0 / 1000,
            snr_db: Some(-12),
        };
        let receivers = vec![heard("W1AW"), heard("K2AA")];
        page.own_station(A, vec![StationValue::HeardByReceivers(receivers)]);
        page.settle();
        let wrong = window.run(
            &mut page,
            &format!(
                "{FIRST_ROWS} const wrong = []; const kinds = []; \
                 for (const row of rows) {{ \
                   const mark = row.querySelector('[data-column=\"heard_mark\"]'); kinds.push(mark.dataset.heard); \
                   if (!shows(mark)) wrong.push(`${{nameOf(row)}}: no place for the mark`); \
                   const by = cuts(mark, box(mark), false); if (by) wrong.push(`${{nameOf(mark)}} cut by ${{by}}`); \
                   for (const e of cells(row)) {{ if (e === mark || e.textContent.trim() === '') continue; \
                     if (overlap(box(mark), box(e)) || overlap(box(mark), textBox(e))) wrong.push(`the mark covers ${{nameOf(e)}}`); \
                     if (cuts(e, textBox(e), false)) wrong.push(`the text of ${{nameOf(e)}} is cut`); }} }} \
                 const wanted = 'surroundings station surroundings surroundings surroundings'; \
                 if (kinds.join(' ') !== wanted) wrong.push(`the marks: ${{kinds.join(' ')}}`); \
                 return wrong;"
            ),
        );
        let wrong = texts_of(wrong);
        assert!(wrong.is_empty(), "{window:?}: {wrong:#?}");
        assert_eq!(
            cell_places(&mut page, window),
            before,
            "{window:?}: a mark that comes moves a field of its row"
        );

        page.own_station(A, vec![StationValue::HeardByReceivers(Vec::new())]);
        page.settle();
        assert_eq!(
            cell_places(&mut page, window),
            before,
            "{window:?}: a mark that goes moves a field of its row"
        );
    }
}

// Opening a panel must leave its controls aligned with the rest of the scaled page.
// Proves: TC-007-002
#[test]
fn an_open_overlay_is_smaller_in_the_same_measure_and_changes_the_size_of_nothing() {
    let window = Window::Smallest;
    let mut page = window.open();
    let before = fraction(&mut page);
    assert!(before < 0.99, "smaller than at full size");
    page.click(&shack_at(&control("settings")));
    page.wait(
        "document.querySelector('[data-overlay]') !== null",
        "Settings opens",
    );
    page.settle();
    let wrong = window.run(
        &mut page,
        &format!(
            "const overlay = doc.querySelector('[data-overlay]'); const panel = overlay.firstElementChild; const wrong = []; \
             if (!isInside(box(panel), {{ left: 0, top: 0, right: win.innerWidth, bottom: win.innerHeight }})) wrong.push('beyond the window'); \
             const all = [...overlay.querySelectorAll('button')].filter(shows); if (all.length < 5) wrong.push(`${{all.length}} buttons`); \
             for (const e of all) if (Math.abs(box(e).width / e.offsetWidth - {before}) > 0.02) wrong.push(nameOf(e)); \
             return wrong;"
        ),
    );
    assert_eq!(texts_of(wrong), Vec::<String>::new());
    assert_eq!(fraction(&mut page), before, "the size of the rest");
}

// The page must use the available room so the operator can read the controls.
// Proves: TC-007-002
#[test]
fn everything_becomes_no_smaller_than_it_must_to_fit() {
    let full = full_size();
    let (width, height) = Window::Small.size();
    let mut page = Window::Small.open();
    let share = share_of(&heights(&mut page, Window::Small), &full);
    let share_in = |part_of_it: f64| {
        let px = |length: u32| (f64::from(length) / share * part_of_it).ceil() as u32;
        let opening = Opening::new(shack_base(), station_base(A)).sized(px(width), px(height));
        let mut page = Page::open(opening);
        share_of(&heights(&mut page, Window::Small), &full)
    };
    let with_room = share_in(1.0);
    // Both windows are whole pixels wide, and the share is a mean of heights of a few pixels.
    assert!(with_room > 0.998, "{with_room} at 1/{share} of the window");
    let without = share_in(0.95);
    assert!(without < 0.99, "{without} in a window 5 % smaller");
}

// Extra window space must preserve the working scale of the controls.
// Proves: TC-007-002
#[test]
fn a_window_larger_than_the_full_size_shows_nothing_larger() {
    let full = full_size();
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).sized(
        layout::full_size_width_px() + 640,
        layout::full_size_height_px() + 400,
    ));
    give_many_rows(&mut page, T0);
    let larger = heights(&mut page, Window::Roomy);
    assert_same_size(&larger, &full, "in a larger window");
}

// Long refusals, a burst of logged contacts and very many problems must remain readable in full. Only
// where the lists have no more room to give may the page become smaller, and only as long as they stand.
// Proves: TC-007-002
#[test]
fn a_line_that_needs_more_room_than_is_kept_is_shown_whole_too() {
    let long = "The station keeps its mode while its QSO runs. ".repeat(24);
    for window in [Window::Wide, Window::Smallest] {
        let mut page = window.open();
        let before = heights(&mut page, window);
        refuse_a_mode(&mut page, window, long.trim());
        assert_all_whole(&mut page, window, "a long result line");
        page.click(&a(&act("start_cq")));
        page.wait(
            &format!("__wsjtRust.text({}) === ''", quoted(&result_a())),
            "the next request empties the line",
        );
        page.settle();
        let after = heights(&mut page, window);
        assert_same_size(&after, &before, "with the line gone");

        page.items(A, (0..120).map(|n| logged_item(&format!("K{n}LOGGED"))));
        let notices = page.shown_text(&a(&line("logged")));
        assert!(notices.contains("K0LOGGED") && notices.contains("K119LOGGED"));
        assert_all_whole(&mut page, window, "many QSOs logged");
        page.advance(page_constant("MESSAGE_LINES", "LOGGED_SECONDS") as u64 * 1000);

        let not_logged = (10..40).map(|n| logged(&format!("K{n}ABC"))).collect();
        page.shack(vec![ShackValue::NotLoggedQsos(not_logged)]);
        page.own_station(A, vec![failed_logs(30)]);
        page.settle();
        assert_eq!(page.count(&a(".problems [data-entry]")), 60);
        assert_all_whole(&mut page, window, "very many problems");
        page.shack(vec![ShackValue::NotLoggedQsos(Vec::new())]);
        page.own_station(A, vec![failed_logs(0)]);
        page.settle();
        let after = heights(&mut page, window);
        assert_same_size(&after, &before, "with the problems gone");
    }
}

// A phone user must be able to reach every part without searching sideways.
// Proves: TC-007-002
#[test]
fn a_window_of_a_phone_stacks_the_parts_and_never_scrolls_sideways() {
    let mut page = Window::Phone.open();
    assert_stacked(&mut page);
}

// At the touch boundary all parts must fit so the operator can still see the rows.
// Proves: TC-007-002
#[test]
fn a_touch_device_of_the_least_size_shows_the_parts_side_by_side() {
    let window = Window::TouchAtMin;
    let mut page = window.open();
    give_many_rows(&mut page, T0);
    assert_eq!(page.attr("body", "data-layout").as_deref(), Some("wide"));
    assert_wide_places(&mut page, window);
    assert_all_whole(&mut page, window, "no line shown");
    assert_eq!(fraction(&mut page), 1.0, "nothing is smaller");
}

/// The setting signalHeightPx of the waterfall.
fn high_waterfall(px: i64) -> ShackValue {
    display_with(|d| d.signal_height_px = Some(px))
}

// With a tall waterfall the operator must still be able to scroll to an OtherStation.
// Proves: TC-007-002
#[test]
fn a_waterfall_that_leaves_no_row_makes_the_page_of_a_touch_device_scroll() {
    let window = Window::TouchAtMin;
    let mut page = window.open();
    give_many_rows(&mut page, T0);
    let mut scrolls_at = |px: i64| {
        page.shack(vec![high_waterfall(px)]);
        page.settle();
        page.eval("__wsjtRust.scrollsDown()") == Json::Bool(true)
    };
    // The highest that does not scroll the page lies from `low` on and below `high`.
    let (mut low, mut high) = (1, 2_000);
    assert!(!scrolls_at(low) && scrolls_at(high));
    while high - low > 1 {
        let middle = (low + high) / 2;
        if scrolls_at(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    for px in [low, high, 2_000] {
        page.shack(vec![high_waterfall(px)]);
        page.settle();
        assert_no_part_covers_another(&mut page, window);
        assert_wide_places(&mut page, window);
        assert_eq!(page.eval("__wsjtRust.scrollsSideways()"), Json::Bool(false));
        if px == low {
            let seen = rows_seen(&mut page, window);
            assert!(seen >= 1, "{seen} rows beside a waterfall of {px} px");
            assert_all_whole(&mut page, window, "the highest waterfall with a row");
        }
    }
}

/// The parts stack: Rx Frequency below Band Activity, and the page scrolls up and down, never
/// sideways.
#[track_caller]
fn assert_stacked(page: &mut Page) {
    assert_eq!(page.attr("body", "data-layout").as_deref(), Some("stacked"));
    let band = place(page, &a(&part("band_activity")));
    let rx = place(page, &a(&part("rx_frequency")));
    assert!(rx[1] + 0.5 >= band[3], "Rx Frequency below Band Activity");
    assert_eq!(
        page.eval("__wsjtRust.scrollsDown()"),
        Json::Bool(true),
        "the page scrolls up and down"
    );
    assert_eq!(page.eval("__wsjtRust.scrollsSideways()"), Json::Bool(false));
}

// Just below the touch width limit the operator must retain access to each part.
// Proves: TC-007-002
#[test]
fn a_touch_device_one_pixel_narrower_than_the_least_wide_stacks_the_parts() {
    let mut page = Window::TouchNarrow.open();
    assert_stacked(&mut page);
}

// Just below the touch height limit the operator must retain access to each part.
// Proves: TC-007-002
#[test]
fn a_touch_device_one_pixel_lower_than_the_least_high_stacks_the_parts() {
    let mut page = Window::TouchLow.open();
    assert_stacked(&mut page);
}

// A receive fault must explain itself without suggesting other failures of the OwnStation.
// Proves: TC-007-002
#[test]
fn receive_not_ready_shows_with_its_reason_and_no_other_readiness_follows() {
    let mut page = open(base_with(StationValue::ReceiveReady(false)));
    assert_eq!(
        page.shown_text(&a(&line("not_ready"))),
        "Receive not ready · no slice audio",
        "the operator sees that his OwnStation hears nothing"
    );
    for other in ["receiver_not_ready", "audio_not_ready", "tx_refused"] {
        assert!(
            !page.exists(&a(&entry(other))),
            "no {other} follows from it"
        );
    }
}

// Missing readiness must not lead the operator to believe receive is ready.
// Proves: TC-007-002
#[test]
fn a_readiness_not_given_yet_shows_as_not_known_and_never_as_ready() {
    let values = without_station(station_base(A), StationValueName::ReceiveReady);
    let mut page = open(values);
    let shown = page.shown_text(&a(&value("receive_ready")));
    assert!(shown.contains("not known"), "not known: {shown}");
    assert!(
        !page.visible(&a(&line("not_ready"))) || {
            let text = page.shown_text(&a(&line("not_ready")));
            !text.starts_with("Receive not ready")
        }
    );
}

/// The band selector of OwnStation A.
fn band_selector() -> String {
    a(&act("choose_band"))
}

/// The one request the page gave: a ChooseBand of OwnStation A, as the operator link reads it.
#[track_caller]
fn assert_one_choose_band(page: &mut Page, band: &str, dial_frequency_hz: i64) {
    let post = page.one_post();
    assert_eq!(post.own_station.as_deref(), Some("A"));
    let expected = ChooseBand {
        band: Some(band.into()),
        dial_frequency_hz: Some(dial_frequency_hz),
    };
    assert_eq!(post.station_act(), StationAct::ChooseBand(expected));
}

/// What the closed choice of the band shows. The select that opens the list lies over it and must
/// itself stay unseen, or its entry shows there too.
#[track_caller]
fn closed_band(page: &mut Page) -> String {
    let opacity = page.eval(&format!(
        "getComputedStyle(__wsjtRust.one({})).opacity",
        quoted(&band_selector())
    ));
    assert_eq!(opacity, string("0"), "only the band is seen, not the entry");
    page.shown_text(&a("[data-closed=\"band\"]"))
}

/// The field of the DialFrequency of OwnStation A.
fn dial_field() -> String {
    a("[data-act=\"choose_band\"][data-choice=\"dial_frequency\"]")
}

/// What the field of the DialFrequency shows, in MHz.
#[track_caller]
fn dial_shown(page: &mut Page) -> String {
    let field = dial_field();
    control_value(page, &field).unwrap_or_else(|| panic!("the page shows {field}"))
}

/// The radio reports this DialFrequency, and the page has taken it.
fn radio_goes_to(page: &mut Page, dial_hz: f64) {
    report(page, vec![StationValue::ActualDialFrequency(Some(dial_hz))]);
}

/// The operator clicks into the field of the DialFrequency and types this in place of what stands
/// there.
#[track_caller]
fn type_dial(page: &mut Page, text: &str) {
    let field = dial_field();
    page.click(&field);
    page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); e.select(); \
         document.execCommand({} ? 'insertText' : 'delete', false, {}); }})()",
        quoted(&field),
        !text.is_empty(),
        quoted(text)
    ));
    page.settle();
    assert_eq!(dial_shown(page), text, "the text typed stands in the field");
}

fn press_enter(page: &mut Page) {
    page.press_key("Enter", "Enter", 13);
}

/// The acts the page gave are these DialFrequencies typed for OwnStation A, each without a band.
#[track_caller]
fn assert_dials_sent(page: &mut Page, dials_hz: &[i64], when: &str) {
    page.settle();
    let posts = page.posts();
    let sent: Vec<StationAct> = posts.iter().map(|post| post.station_act()).collect();
    let typed = |&dial_hz: &i64| {
        StationAct::ChooseBand(ChooseBand {
            band: None,
            dial_frequency_hz: Some(dial_hz),
        })
    };
    let expected: Vec<StationAct> = dials_hz.iter().map(typed).collect();
    assert_eq!(sent, expected, "what the radio is asked for {when}");
    let of_a = posts
        .iter()
        .all(|post| post.own_station.as_deref() == Some("A"));
    assert!(of_a, "asked for OwnStation A: {posts:?}");
}

// The operator's Enter sends the frequency he typed, to the Hz and once, and a report of the radio
// does not change it under his hands: else the radio goes where he did not send it. While he types
// nothing, the field shows where the radio is.
// Proves: TC-007-002
#[test]
fn a_frequency_typed_is_sent_once_by_enter_and_no_report_of_the_radio_overwrites_it() {
    let mut page = open_base();
    assert_eq!(dial_shown(&mut page), "14.074000");
    page.click(&dial_field());
    radio_goes_to(&mut page, 14_075_000.0);
    assert_eq!(
        dial_shown(&mut page),
        "14.075000",
        "the field entered and nothing typed: it follows the radio"
    );

    type_dial(&mut page, "14.080");
    radio_goes_to(&mut page, 14_076_000.0);
    assert_eq!(dial_shown(&mut page), "14.080", "what is typed stays");
    assert_dials_sent(&mut page, &[], "before Enter");
    press_enter(&mut page);
    assert_dials_sent(&mut page, &[14_080_000], "at Enter");
    assert_eq!(
        dial_shown(&mut page),
        "14.076000",
        "the radio's frequency until it reports another"
    );
    press_enter(&mut page);
    assert_dials_sent(&mut page, &[14_080_000], "at a second Enter");
    radio_goes_to(&mut page, 14_080_000.0);
    assert_eq!(dial_shown(&mut page), "14.080000");

    type_dial(&mut page, "14.346466");
    press_enter(&mut page);
    assert_dials_sent(&mut page, &[14_080_000, 14_346_466], "to the Hz");
}

// Escape and leaving the field drop what was typed: else the radio moves without being asked, or the
// operator reads a frequency his radio does not have.
// Proves: TC-007-002
#[test]
fn escape_or_leaving_the_field_sends_nothing_and_brings_back_the_radios_frequency() {
    for (key, windows_code) in [("Escape", 27), ("Tab", 9)] {
        let mut page = open_base();
        type_dial(&mut page, "14.080");
        page.press_key(key, key, windows_code);
        assert_eq!(dial_shown(&mut page), "14.074000", "after {key}");
        assert_dials_sent(&mut page, &[], &format!("after {key}"));
        page.click(&dial_field());
        press_enter(&mut page);
        let when = format!("at Enter after {key}");
        assert_dials_sent(&mut page, &[], &when);
    }
}

// A text that is no number sends nothing and the page says what it needs, and a frequency refused
// shows why: else the operator believes his OwnStation is where it is not.
// Proves: TC-007-002
#[test]
fn a_frequency_not_taken_says_why_and_the_field_shows_the_radios() {
    let mut page = open_base();
    for text in ["abc", ""] {
        type_dial(&mut page, text);
        press_enter(&mut page);
        let said = result_of(&mut page, A);
        assert!(
            said.contains("number") && said.contains("MHz"),
            "'{text}': the page says that it needs a number in MHz: {said}"
        );
        assert_dials_sent(&mut page, &[], &format!("at Enter on '{text}'"));
        assert_eq!(dial_shown(&mut page), "14.074000", "after '{text}'");
    }

    type_dial(&mut page, "14.349");
    press_enter(&mut page);
    assert_dials_sent(&mut page, &[14_349_000], "at Enter");
    give_refusal(&mut page, A, Some(BandRefusal::OutsideBand));
    let words = refusal_words(&mut page, "outside_band");
    assert_ne!(words, "outside_band", "in words");
    assert_eq!(result_of(&mut page, A), words);
    assert_eq!(dial_shown(&mut page), "14.074000", "after the refusal");
    assert_eq!(closed_band(&mut page), "20m");
}

// The closed choice shows the band alone and the field beside it the radio's frequency, both only as
// the slice confirms them: else the operator reads a band or a frequency his radio does not have.
// Proves: TC-007-002
#[test]
fn a_band_chosen_asks_the_slice_twin_and_shows_the_band_only_once_given() {
    let mut page = open_base();
    assert_eq!(closed_band(&mut page), "20m", "without its frequency");
    assert_eq!(
        option_texts(&mut page, &band_selector()),
        [ENTRY_40M, ENTRY_20M, ENTRY_15M],
        "in the open list a band that stands there once shows its frequency too"
    );
    pick(&mut page, &band_selector(), ENTRY_40M);
    assert_one_choose_band(&mut page, "40m", 7_074_000);
    assert_eq!(chosen_text(&mut page, &band_selector()), ENTRY_20M);
    assert_eq!(closed_band(&mut page), "20m", "until the slice twin has it");
    let offers = vec![
        desired(offer("40m", 7_074_000)),
        offer("20m", 14_074_000),
        offer("15m", 21_074_000),
    ];
    page.own_station(
        A,
        vec![
            StationValue::Band(Some("40m".into())),
            StationValue::BandOffers(offers),
        ],
    );
    radio_goes_to(&mut page, 7_074_000.0);
    assert_eq!(chosen_text(&mut page, &band_selector()), ENTRY_40M);
    assert_eq!(closed_band(&mut page), "40m");
    assert_eq!(dial_shown(&mut page), "7.074000", "where the radio is now");
    assert!(
        page.text(&result_a()).unwrap_or_default().is_empty(),
        "nothing more in the result line"
    );
}

/// The OwnStation on 20 m with two offers of 20 m and of 40 m and one of 15 m, in an order that is
/// neither that of the frequencies nor that of the bands; the offer of this dial is desired.
fn several_offers(desired_hz: i64) -> StationValue {
    let offers = [
        ("40m", 7_074_000),
        ("40m", 7_047_500),
        ("15m", 21_074_000),
        ("20m", 14_074_000),
        ("20m", 14_090_000),
    ];
    let own = |(band, dial_hz): (&str, i64)| match offer(band, dial_hz) {
        own if dial_hz == desired_hz => desired(own),
        own => own,
    };
    StationValue::BandOffers(offers.map(own).to_vec())
}

/// Three decimals at least, and a fourth where the frequency has it.
const SEVERAL_ENTRIES: [&str; 5] = [
    ENTRY_40M,
    "40m · 7.0475 MHz",
    ENTRY_15M,
    ENTRY_20M,
    "20m · 14.090 MHz",
];

// Choosing among frequencies on one band must request the exact dial the operator selected.
// Proves: TC-007-002
#[test]
fn a_frequency_chosen_asks_the_slice_twin_and_shows_as_selected_only_once_given() {
    let mut page = open(base_with(several_offers(14_074_000)));
    assert_eq!(option_texts(&mut page, &band_selector()), SEVERAL_ENTRIES);
    let before = chosen_text(&mut page, &band_selector());
    assert_eq!(before, ENTRY_20M);
    assert_eq!(closed_band(&mut page), "20m", "without its frequency");
    assert_eq!(dial_shown(&mut page), "14.074000", "the dial to the Hz");
    pick(&mut page, &band_selector(), "20m · 14.090 MHz");
    assert_one_choose_band(&mut page, "20m", 14_090_000);
    assert_eq!(chosen_text(&mut page, &band_selector()), before);
    // The offer desired decides, not the dial the slice still has.
    page.own_station(A, vec![several_offers(14_090_000)]);
    page.settle();
    assert_eq!(chosen_text(&mut page, &band_selector()), "20m · 14.090 MHz");
    assert_eq!(option_texts(&mut page, &band_selector()), SEVERAL_ENTRIES);
    assert!(
        page.text(&result_a()).unwrap_or_default().is_empty(),
        "nothing more in the result line"
    );
}

// Without a desired offer the operator must still be able to choose any offered frequency.
// Proves: TC-007-002
#[test]
fn with_no_offer_desired_the_band_shows_alone_and_every_entry_can_be_chosen() {
    let one = StationValue::BandOffers(vec![offer("40m", 7_047_500), offer("20m", 14_074_000)]);
    let one_entries = ["40m · 7.0475 MHz", ENTRY_20M];
    let several = several_offers(0);
    let rows: [(StationValue, &[&str], &str, &str, i64); 2] = [
        (several, &SEVERAL_ENTRIES, ENTRY_20M, "20m", 14_074_000),
        (one, &one_entries, one_entries[0], "40m", 7_047_500),
    ];
    for (offers, entries, chosen, band, dial_hz) in rows {
        let mut page = open(base_with(offers));
        assert_eq!(chosen_text(&mut page, &band_selector()), "20m");
        assert_eq!(
            control_value(&mut page, &band_selector()).as_deref(),
            Some(""),
            "none of the entries is selected"
        );
        let shown = option_texts(&mut page, &band_selector());
        assert_eq!(shown[0], "20m", "the band alone");
        assert_eq!(shown[1..], *entries);
        let at = |n: usize| format!("{} option:nth-child({n})", band_selector());
        assert_eq!(page.disabled(&at(1)), Some(true), "it is no entry");
        for n in 2..=entries.len() + 1 {
            assert_eq!(page.disabled(&at(n)), Some(false), "entry {n}");
        }
        page.choose(&band_selector(), chosen);
        assert_one_choose_band(&mut page, band, dial_hz);
        assert_eq!(chosen_text(&mut page, &band_selector()), "20m");
    }
}

// A refused frequency must leave the known choice in place and explain the refusal.
// Proves: TC-007-002
#[test]
fn a_frequency_refused_leaves_the_entry_before_and_shows_why_in_words() {
    for (refusal, literal) in [
        (BandRefusal::OutsideRadio, "outside_radio"),
        (BandRefusal::NoWorkingFrequency, "no_working_frequency"),
    ] {
        let mut page = open(base_with(several_offers(14_074_000)));
        pick(&mut page, &band_selector(), "20m · 14.090 MHz");
        assert_one_choose_band(&mut page, "20m", 14_090_000);
        page.own_station(A, vec![StationValue::BandRefusal(Some(refusal))]);
        page.settle();
        let words = in_words(&mut page, "band_refusal", literal);
        assert_ne!(words, literal);
        assert_eq!(page.shown_text(&result_a()), words);
        assert_eq!(chosen_text(&mut page, &band_selector()), ENTRY_20M);
    }
}

// The operator must see the confirmed mode while a mode request is pending.
// Proves: TC-007-002
#[test]
fn an_operating_mode_chosen_asks_the_station_and_shows_only_once_given() {
    let mut page = open_base();
    page.choose(&a(&act("set_operating_mode")), "ft4");
    let post = page.one_post();
    assert_eq!(post.name, "set_operating_mode");
    assert_eq!(body_text(&post, "operating_mode").as_deref(), Some("ft4"));
    assert_eq!(
        control_value(&mut page, &a(&act("set_operating_mode"))).as_deref(),
        Some("ft8")
    );
    page.own_station(A, vec![StationValue::OperatingMode(OperatingMode::Ft4)]);
    page.settle();
    assert_eq!(
        control_value(&mut page, &a(&act("set_operating_mode"))).as_deref(),
        Some("ft4")
    );
}

// A band refusal must remain readable until the operator makes another request.
// Proves: TC-007-002
#[test]
fn a_band_refused_shows_in_words_in_the_result_line_until_the_next_request() {
    let mut page = open_base();
    page.choose(&a(&act("choose_band")), ENTRY_40M);
    page.own_station(
        A,
        vec![StationValue::BandRefusal(Some(BandRefusal::QsoActive))],
    );
    page.settle();
    let refusal = page.shown_text(&result_a());
    assert!(
        !refusal.is_empty() && !refusal.contains("qsoActive"),
        "in words: {refusal}"
    );
    assert_eq!(
        control_value(&mut page, &a(&act("choose_band"))).as_deref(),
        Some(ENTRY_20M)
    );
    page.choose(&a(&act("set_operating_mode")), "ft4");
    page.wait("__wsjtRust.records.posts.length == 2", "the next request");
    assert!(
        page.text(&result_a()).unwrap_or_default().is_empty(),
        "gone at the next request"
    );
}

/// The operator chooses this entry of the band list in the StationUI of the OwnStation.
fn choose_band(page: &mut Page, own_station: StationLetter, entry: &str) {
    page.choose(&at(own_station, &act("choose_band")), entry);
}

/// The result line of an OwnStation's StationUI, empty where it shows nothing.
fn result_of(page: &mut Page, own_station: StationLetter) -> String {
    page.text(&at(own_station, &line("result")))
        .unwrap_or_default()
}

/// The slice twin of the OwnStation gives its refusal, or none.
fn give_refusal(page: &mut Page, own_station: StationLetter, refusal: Option<BandRefusal>) {
    page.own_station(own_station, vec![StationValue::BandRefusal(refusal)]);
    page.settle();
}

fn refusal_words(page: &mut Page, literal: &str) -> String {
    in_words(page, "band_refusal", literal)
}

// Repeating a refused band choice must still tell the operator why it failed.
// Proves: TC-007-002
#[test]
fn a_band_refused_again_for_the_same_reason_shows_it_again() {
    let mut page = open_base();
    let words = refusal_words(&mut page, "qso_active");
    choose_band(&mut page, A, ENTRY_40M);
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_eq!(result_of(&mut page, A), words);
    page.eval("__wsjtRust.answer('choose_band', { hold: true })");
    choose_band(&mut page, A, ENTRY_15M);
    assert_eq!(result_of(&mut page, A), "", "the next request empties it");
    release(&mut page);
    assert_eq!(result_of(&mut page, A), words, "shown again");
    assert_eq!(page.posts().len(), 2);
}

// An accepted band change must clear the old reason so it cannot be mistaken for a failure.
// Proves: TC-007-002
#[test]
fn a_band_taken_after_a_refusal_leaves_the_result_line_empty() {
    let mut page = open_base();
    choose_band(&mut page, A, ENTRY_40M);
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_ne!(result_of(&mut page, A), "");
    choose_band(&mut page, A, ENTRY_15M);
    let taken = vec![
        StationValue::BandRefusal(None),
        StationValue::Band(Some("15m".into())),
    ];
    page.own_station(A, taken);
    page.settle();
    assert_eq!(result_of(&mut page, A), "");
}

// A delayed band outcome must reach the operator while it still concerns the last request.
// Proves: TC-007-002
#[test]
fn the_result_line_follows_the_band_refusal_until_the_next_request() {
    let mut page = open_base();
    choose_band(&mut page, A, ENTRY_40M);
    let changes = [
        (Some(BandRefusal::QsoActive), "qso_active"),
        (Some(BandRefusal::OutsideRadio), "outside_radio"),
        (None, ""),
        (
            Some(BandRefusal::NoWorkingFrequency),
            "no_working_frequency",
        ),
    ];
    for (refusal, literal) in changes {
        give_refusal(&mut page, A, refusal);
        let expected = match refusal {
            Some(_) => refusal_words(&mut page, literal),
            None => String::new(),
        };
        assert_eq!(result_of(&mut page, A), expected, "{literal}");
    }
    page.click(&a(&act("start_cq")));
    assert_eq!(result_of(&mut page, A), "", "gone at the next request");
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_eq!(result_of(&mut page, A), "", "no answer to a ChooseBand");
}

// A choice made elsewhere must not look like a refusal of this operator's last action.
// Proves: TC-007-002
#[test]
fn a_band_refusal_without_a_band_chosen_here_shows_nothing() {
    let mut page = open_base();
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_eq!(result_of(&mut page, A), "");
}

// If the link refuses a band request its explanation must take precedence over an old radio refusal.
// Proves: TC-007-002
#[test]
fn a_choose_band_the_link_refuses_shows_the_links_message_and_no_band_refusal() {
    let refusal = StationValue::BandRefusal(Some(BandRefusal::QsoActive));
    let mut page = open(base_with(refusal));
    page.refuse("choose_band", 404, "notFound", "Look and choose again");
    choose_band(&mut page, A, ENTRY_40M);
    assert_eq!(result_of(&mut page, A), "Look and choose again");
    give_refusal(&mut page, A, Some(BandRefusal::OutsideRadio));
    assert_eq!(result_of(&mut page, A), "Look and choose again");
}

/// The page loses its socket, opens a new one and is given this opening on it.
fn on_a_new_socket(page: &mut Page, opening: &Opening) {
    page.eval("__wsjtRust.lose()");
    page.advance(60_000);
    let opened = "__wsjtRust.records.sockets.length >= 2";
    page.wait(opened, "the page opens a new socket");
    page.eval("__wsjtRust.open()");
    page.give_opening(opening);
}

// Reconnecting must not present a stale band refusal as an answer to a fresh action.
// Proves: TC-007-002
#[test]
fn at_a_new_socket_the_line_is_empty_until_the_next_band_chosen_there() {
    let mut page = open_base();
    let words = refusal_words(&mut page, "qso_active");
    let stands = StationValue::BandRefusal(Some(BandRefusal::QsoActive));
    choose_band(&mut page, A, ENTRY_40M);
    page.own_station(A, vec![stands.clone()]);
    page.settle();
    assert_eq!(result_of(&mut page, A), words);
    let opening = Opening::new(shack_base(), base_with(stands));
    on_a_new_socket(&mut page, &opening);
    assert_eq!(result_of(&mut page, A), "", "though the refusal stands");
    give_refusal(&mut page, A, Some(BandRefusal::OutsideRadio));
    assert_eq!(result_of(&mut page, A), "");
    choose_band(&mut page, A, ENTRY_15M);
    let words = refusal_words(&mut page, "outside_radio");
    assert_eq!(result_of(&mut page, A), words);
}

// The operator must keep the last refusal until the incoming state is complete.
// Proves: TC-007-002
#[test]
fn the_band_refusal_stands_over_a_loss_until_the_whole_opening_has_come() {
    let mut page = open_base();
    let words = refusal_words(&mut page, "qso_active");
    choose_band(&mut page, A, ENTRY_40M);
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_eq!(result_of(&mut page, A), words);

    page.eval("__wsjtRust.lose()");
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "the socket is lost");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "a new socket");
    page.push(&status_message(crate::server::PAGE_BUILD));
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "after station.status");
    let other = StationValue::BandRefusal(Some(BandRefusal::OutsideRadio));
    page.shack(shack_base());
    page.own_station(A, base_with(other));
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "after the first values");
    page.push(&bare_message("values.whole"));
    page.settle();
    assert_eq!(result_of(&mut page, A), "", "the whole opening has come");
}

// A request at one OwnStation must not erase the reason another OwnStation refused a call.
// Proves: TC-007-002
#[test]
fn two_station_uis_on_a_page_have_each_its_own_result_line() {
    const B: StationLetter = StationLetter::B;
    let letters = ShackValue::AttachedLetters(vec!["A".into(), "B".into()]);
    let mut opening = Opening::new(with_shack(shack_base(), letters), station_base(A));
    opening.own_stations.push((B, station_base(B), Vec::new()));
    let mut page = Page::open(opening);
    let of_a = refusal_words(&mut page, "qso_active");
    let of_b = refusal_words(&mut page, "outside_radio");
    choose_band(&mut page, A, ENTRY_40M);
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    give_refusal(&mut page, B, Some(BandRefusal::OutsideRadio));
    assert_eq!(result_of(&mut page, A), of_a);
    assert_eq!(result_of(&mut page, B), "", "nothing was asked in B");
    choose_band(&mut page, B, ENTRY_40M);
    assert_eq!(result_of(&mut page, B), of_b);
    assert_eq!(result_of(&mut page, A), of_a, "a request in B is none of A");
    choose_band(&mut page, B, ENTRY_15M);
    give_refusal(&mut page, B, None);
    assert_eq!(result_of(&mut page, B), "");
    assert_eq!(result_of(&mut page, A), of_a);
}

fn start_refused(reason: StartRefusal) -> AnswerItem {
    AnswerItem::StartRefused(StartRefused { reason })
}

/// The first received row of Band Activity.
fn first_row() -> String {
    let rows = rows_of("received");
    a(&format!(
        "{} {rows}[data-message=\"1\"]",
        part("band_activity")
    ))
}

/// The page with a period of CQs; asks for a start by CQ, or by a DoubleClick in Band Activity.
fn start_page() -> Page {
    let cqs = three_cqs(T0, 1);
    Page::open(Opening::new(shack_base(), station_base(A)).items(period(T0, cqs)))
}

fn press_cq(page: &mut Page) {
    page.click(&a(&act("start_cq")));
}

fn double_click_row(page: &mut Page) {
    page.double_click(&first_row());
}

/// The name of an act, and the operator's way to give it.
type Start = (&'static str, fn(&mut Page));

const STARTS: [Start; 2] = [("start_cq", press_cq), ("station_chosen", double_click_row)];

// A refused CQ or row selection must tell the operator why the call did not start.
// Proves: TC-007-002
#[test]
fn a_start_refused_shows_its_reason_in_words_in_the_result_line() {
    for (name, start) in STARTS {
        let mut page = start_page();
        let refused = start_refused(StartRefusal::NoQsoExchange);
        answer_with(&mut page, name, &refused);
        start(&mut page);
        let shown = result_of(&mut page, A);
        assert_eq!(Some(shown.as_str()), refused.message().as_deref(), "{name}");
        assert!(shown.contains(' ') && !shown.contains("noQSOExchange"));
        choose_band(&mut page, A, ENTRY_40M);
        assert_eq!(result_of(&mut page, A), "", "until the next request");
    }
}

// The operator needs the reason again if another attempt to start a call fails.
// Proves: TC-007-002
#[test]
fn a_start_refused_again_for_the_same_reason_shows_it_again() {
    for (name, start) in STARTS {
        let mut page = start_page();
        let refused = start_refused(StartRefusal::SliceNotLive);
        answer_with(&mut page, name, &refused);
        start(&mut page);
        let message = refused.message().expect("its words");
        assert_eq!(result_of(&mut page, A), message, "{name}");
        hold_with(&mut page, name, &refused);
        start(&mut page);
        assert_eq!(result_of(&mut page, A), "", "{name}: at the request");
        release(&mut page);
        assert_eq!(result_of(&mut page, A), message, "{name}: shown again");
    }
}

// A mode refusal must explain why the OwnStation kept its operating mode.
// Proves: TC-007-002
#[test]
fn an_operating_mode_refused_shows_its_refusal_in_the_result_line() {
    let mut page = open_base();
    page.refuse(
        "set_operating_mode",
        409,
        "operatingModeRefused",
        "A QSO runs: the mode stays",
    );
    page.choose(&a(&act("set_operating_mode")), "ft4");
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&result_a())),
        "the refusal shows",
    );
    assert_eq!(page.shown_text(&result_a()), "A QSO runs: the mode stays");
    assert_eq!(
        control_value(&mut page, &a(&act("set_operating_mode"))).as_deref(),
        Some("ft8")
    );
}

/// The reason shown when Auto disables a control.
const AUTO_TITLE: &str = "Auto is on: switch Auto off first";

// Auto must prevent conflicting manual actions while leaving the operator able to stop it.
// Proves: TC-007-002
#[test]
fn with_auto_on_the_refused_controls_are_disabled_and_the_halts_and_auto_off_stay() {
    let mut page = open(base_with(StationValue::AutoOn(true)));
    for refused in [
        "start_cq",
        "choose_band",
        "set_operating_mode",
        "set_tx_offset",
    ] {
        let selector = a(&act(refused));
        assert_eq!(page.disabled(&selector), Some(true), "{refused} disabled");
        assert_eq!(
            page.help(&selector).as_deref(),
            Some(AUTO_TITLE),
            "{refused} titled"
        );
    }
    let field = dial_field();
    assert_eq!(
        page.disabled(&field),
        Some(true),
        "no frequency can be typed: it would take the dial away from Auto's caller"
    );
    assert_eq!(page.help(&field).as_deref(), Some(AUTO_TITLE));
    for stays in [
        "halt_qso",
        "set_auto",
        "emergency_halt_request",
        "move_to_free_slot",
    ] {
        assert_eq!(page.disabled(&a(&act(stays))), Some(false), "{stays} stays");
    }
    let cq = a(&act("start_cq"));
    page.click(&cq);
    page.assert_no_post();

    report(&mut page, vec![StationValue::CallsCq(true)]);
    assert_eq!(
        look_of(&mut page, "start_cq").background,
        look_of(&mut page, "set_auto").background,
        "the CQ button is filled as Auto on while Auto calls CQ"
    );
    assert_eq!(page.attr(&cq, "aria-pressed").as_deref(), Some("true"));
    assert_eq!(page.disabled(&cq), Some(true), "the filled button disabled");
    assert_eq!(page.help(&cq).as_deref(), Some(AUTO_TITLE));
    page.click(&cq);
    page.assert_no_post();
}

/// How a button is drawn.
#[derive(Debug, Clone, PartialEq)]
struct Look {
    background: String,
    text_color: String,
    border: String,
    /// A line drawn inside or outside the border.
    second_line: String,
    opacity: String,
    /// The mark around the control the keyboard has reached.
    has_mark: bool,
}

/// The look of the button of OwnStation A that gives this act.
#[track_caller]
fn look_of(page: &mut Page, name: &str) -> Look {
    let shown = page.eval(&format!(
        "(() => {{ const s = getComputedStyle(__wsjtRust.one({})); \
         return [s.backgroundColor, s.color, s.border, s.boxShadow, s.opacity, \
           String(s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0)]; }})()",
        quoted(&a(&act(name)))
    ));
    let [background, text_color, border, second_line, opacity, has_mark] =
        <[String; 6]>::try_from(texts_of(shown)).expect("the six texts of a look");
    Look {
        background,
        text_color,
        border,
        second_line,
        opacity,
        has_mark: has_mark == "true",
    }
}

/// The OwnStation reports these values, and the page has shown them.
fn report(page: &mut Page, values: Vec<StationValue>) {
    page.own_station(A, values);
    page.settle();
}

// The operator must see at a glance whether Auto or a Tune tone is on and whether the SWRFault
// lasts, or a transmitter runs that he does not expect; a mark left by a click must not pass for on.
// Proves: TC-007-002
#[test]
fn auto_and_tune_are_filled_only_while_on_and_a_click_leaves_no_mark() {
    const MOST_TABS: usize = 200;
    let set_auto = |on| StationAct::SetAuto(SetAuto { on });
    let auto = a(&act("set_auto"));
    let mut page = open_base();
    let off = look_of(&mut page, "halt_qso");
    let red = look_of(&mut page, "emergency_halt_request").background;
    assert_ne!(off.background, red, "a button that is off is not red");
    assert_eq!(
        off.second_line, "none",
        "a button that is off has one border"
    );
    assert!(!off.has_mark, "a button nobody reached has no mark");
    assert_eq!(look_of(&mut page, "set_auto"), off, "Auto off at first");

    page.click(&auto);
    assert_eq!(page.one_post().station_act(), set_auto(true));
    assert_eq!(
        look_of(&mut page, "set_auto"),
        off,
        "Auto clicked looks off until the OwnStation reports it on"
    );
    report(&mut page, vec![StationValue::AutoOn(true)]);
    let on = look_of(&mut page, "set_auto");
    assert_ne!(on.background, off.background, "Auto on is filled");
    assert_ne!(on.background, red, "Auto on does not look like a halt");
    assert_eq!(on.second_line, "none", "Auto on has no second border");
    assert!(!on.has_mark, "Auto switched on by a click has no mark");
    page.press_key("Shift", "ShiftLeft", 16);
    assert_eq!(
        look_of(&mut page, "set_auto"),
        on,
        "a further key after the click brings no mark"
    );

    page.click(&auto);
    let posts = page.posts();
    assert_eq!(posts.len(), 2, "one act for each click: {posts:?}");
    assert_eq!(posts[1].station_act(), set_auto(false));
    assert_eq!(
        look_of(&mut page, "set_auto"),
        on,
        "Auto stays filled until the OwnStation reports it off"
    );
    report(&mut page, vec![StationValue::AutoOn(false)]);
    assert_eq!(look_of(&mut page, "set_auto"), off, "Auto off again");
    page.press_key("Shift", "ShiftLeft", 16);
    assert_eq!(
        look_of(&mut page, "set_auto"),
        off,
        "a further key makes Auto off look no different"
    );

    // The click left the focus on Auto: Tab leaves it and comes round to it.
    let has_focus = format!(
        "document.activeElement === __wsjtRust.one({})",
        quoted(&auto)
    );
    let mut tabs = 0;
    loop {
        page.press_key("Tab", "Tab", 9);
        tabs += 1;
        if page.eval(&has_focus) == Json::Bool(true) {
            break;
        }
        assert!(tabs < MOST_TABS, "Tab reaches Auto");
    }
    assert!(tabs > 1, "Tab left Auto before it came back");
    let marked = |look: &Look| Look {
        has_mark: true,
        ..look.clone()
    };
    assert_eq!(
        look_of(&mut page, "set_auto"),
        marked(&off),
        "Auto off, reached with Tab, has the mark and no filling"
    );
    report(&mut page, vec![StationValue::AutoOn(true)]);
    assert_eq!(
        look_of(&mut page, "set_auto"),
        marked(&on),
        "Auto on, reached with Tab, has the mark and its filling"
    );
    report(&mut page, vec![StationValue::AutoOn(false)]);

    page.click(&a(&act("set_tune")));
    page.press_key("Shift", "ShiftLeft", 16);
    assert_eq!(
        look_of(&mut page, "set_auto"),
        off,
        "a click on Tune takes the mark from Auto"
    );
    assert_eq!(
        look_of(&mut page, "set_tune"),
        off,
        "Tune clicked, still off"
    );
    report(&mut page, vec![StationValue::TuneOn(true)]);
    assert_eq!(
        look_of(&mut page, "set_tune"),
        on,
        "Tune on is filled as Auto on"
    );
    report(&mut page, vec![StationValue::TuneOn(false)]);
    assert_eq!(look_of(&mut page, "set_tune"), off, "Tune off again");

    report(
        &mut page,
        vec![
            StationValue::TransmitCondition(TransmitCondition::Halted),
            StationValue::EmergencyHaltCause(Some(HaltCause::SwrFault)),
            StationValue::TransmitterRefusal(Some(TransmitterRefusal::SwrFaultLasts)),
        ],
    );
    for tune_on in [false, true, false] {
        report(&mut page, vec![StationValue::TuneOn(tune_on)]);
        assert_eq!(
            look_of(&mut page, "set_tune").background,
            red,
            "Tune is red while the SWR fault lasts, Tune on: {tune_on}"
        );
    }
}

/// The CQ button of OwnStation A looks like this and is `pressed` to a screen reader.
#[track_caller]
fn assert_cq_shown(page: &mut Page, look: &Look, pressed: &str, when: &str) {
    assert_eq!(&look_of(page, "start_cq"), look, "the CQ button {when}");
    assert_eq!(
        page.attr(&a(&act("start_cq")), "aria-pressed").as_deref(),
        Some(pressed),
        "the CQ button to a screen reader {when}"
    );
}

// The operator must see at the CQ button that his OwnStation calls CQ, and stop the calls there, or
// it calls without his noticing.
// Proves: TC-007-002
#[test]
fn cq_is_filled_as_auto_only_while_the_station_calls_cq_and_a_press_then_ends_it() {
    let mut page = open_base();
    let off = look_of(&mut page, "set_auto");
    report(&mut page, vec![StationValue::AutoOn(true)]);
    let on = look_of(&mut page, "set_auto");
    assert_ne!(on.background, off.background, "Auto on is filled");
    report(&mut page, vec![StationValue::AutoOn(false)]);
    assert_cq_shown(&mut page, &off, "false", "without a CQ");

    press_cq(&mut page);
    assert_eq!(page.one_post().station_act(), StationAct::StartCq(StartCQ));
    assert_cq_shown(&mut page, &off, "false", "until the CQ is reported");
    report(&mut page, vec![StationValue::CallsCq(true)]);
    assert_cq_shown(&mut page, &on, "true", "while the OwnStation calls CQ");

    press_cq(&mut page);
    let posts = page.posts();
    assert_eq!(posts.len(), 2, "one act for each press: {posts:?}");
    assert_eq!(
        posts[1].station_act(),
        StationAct::HaltQso(HaltQSO),
        "a press on the filled button ends the CQ"
    );
    assert_cq_shown(&mut page, &on, "true", "until its end is reported");
    report(&mut page, vec![StationValue::CallsCq(false)]);
    assert_cq_shown(&mut page, &off, "false", "after the CQ");
}

/// OwnStation A with one row in Rx Frequency and one period in Band Activity.
fn with_rows() -> Page {
    let cqs = three_cqs(T0, 1);
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(period(T0, cqs)));
    let heard = wsjt_rust_bandpicture::DecodedMessage {
        content: "HB9BLA K1ABC FN42".into(),
        frequency_hz: 1500.0,
        period_start_ms: T0,
        snr_db: -3,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: 4,
        for_rx_frequency: true,
    };
    page.item(A, sourced(StationItem::DecodedMessage(Box::new(heard))));
    assert!(page.exists(&a(&format!(
        "{} {}",
        part("rx_frequency"),
        rows_of("received")
    ))));
    page
}

// A single Erase must leave the OtherStations available for selection in Band Activity.
// Proves: TC-007-002
#[test]
fn erase_empties_rx_frequency_alone() {
    let mut page = with_rows();
    let before = page.count(&a(&format!(
        "{} {}",
        part("band_activity"),
        rows_of("received")
    )));
    page.click(&a(&control("erase")));
    assert_eq!(
        page.count(&a(&format!("{} [data-row]", part("rx_frequency")))),
        0
    );
    assert_eq!(
        page.count(&a(&format!(
            "{} {}",
            part("band_activity"),
            rows_of("received")
        ))),
        before
    );
    page.assert_no_post();
}

// A double Erase must clear both local lists without sending a command to the OwnStation.
// Proves: TC-007-002
#[test]
fn a_double_click_on_erase_empties_band_activity_too() {
    let mut page = with_rows();
    page.double_click(&a(&control("erase")));
    assert_eq!(
        page.count(&a(&format!("{} [data-row]", part("rx_frequency")))),
        0
    );
    assert_eq!(
        page.count(&a(&format!("{} [data-row]", part("band_activity")))),
        0
    );
    page.assert_no_post();
}

/// The text of the tab of OwnStation A: '<letter> · <band> · <whether it may transmit>'.
fn tab_label(condition: TransmitCondition, cause: Option<HaltCause>) -> String {
    let mut values = base_with(StationValue::TransmitCondition(condition));
    values = with_station(values, StationValue::EmergencyHaltCause(cause));
    let mut page = open(values);
    page.shown_text(&format!("{}[data-station=\"A\"]", control("tab")))
}

// The operator needs to see which OwnStation has Auto and transmit permission.
// Proves: TC-007-002
#[test]
fn the_tab_label_shows_tx_on_auto() {
    let shown = tab_label(TransmitCondition::OnAuto, None);
    assert_eq!(shown, "A · 20m · Tx on · Auto");
}

// The tab must warn the operator when an OwnStation cannot transmit.
// Proves: TC-007-002
#[test]
fn the_tab_label_shows_tx_off() {
    let shown = tab_label(TransmitCondition::Off, None);
    assert_eq!(shown, "A · 20m · Tx off");
}

// The tab must tell that the OwnStation is halted; the cause stands once, in the field of problems.
// Proves: TC-007-002
#[test]
fn the_tab_label_shows_halted_without_its_cause() {
    let shown = tab_label(TransmitCondition::Halted, Some(HaltCause::OperatorAsked));
    assert_eq!(shown, "A · 20m · Tx off · halted");
}

// The tab must distinguish an OwnStation without a receiver from one ready to transmit.
// Proves: TC-007-002
#[test]
fn the_tab_label_shows_receiver_not_ready() {
    let shown = tab_label(TransmitCondition::SliceNotLive, None);
    assert_eq!(shown, "A · 20m · Tx off · receiver not ready");
}

fn theme_shown(theme: Theme) -> Option<String> {
    let mut page = open_shack(with_shack(shack_base(), crate::give::theme(theme)));
    page.attr("body", "data-theme")
}

// The operator's daylight choice must apply to the page for use in bright light.
// Proves: TC-007-002
#[test]
fn the_theme_day_is_the_setting_day() {
    assert_eq!(theme_shown(Theme::Day).as_deref(), Some("day"));
}

// The operator's night choice must apply to the page for use in low light.
// Proves: TC-007-002
#[test]
fn the_theme_night_is_the_setting_night() {
    assert_eq!(theme_shown(Theme::Night).as_deref(), Some("night"));
}
