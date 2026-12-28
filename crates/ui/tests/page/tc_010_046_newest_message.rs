//! TC-010-046 'The newest message of Rx Frequency stays in sight' (CL-050-09), on the page.

use crate::prelude::*;
use wsjt_rust_settings::{DisplaySettingChange, SettingChange};
use wsjt_rust_ui::StationAct;

/// More messages than the list has room for in the highest window of the test.
const MANY: u32 = 120;

/// The list of Rx Frequency as the operator sees it, in CSS pixels at full size.
#[derive(Debug)]
struct Seen {
    /// The height of the list.
    height: f64,
    /// How far it is scrolled down.
    scrolled: f64,
    /// How much further it can be scrolled down.
    below: f64,
    /// The number of the message in its last row.
    newest: f64,
    /// Whether the box of that row lies inside the box of the list.
    is_newest_whole: bool,
}

fn look(page: &mut Page) -> Seen {
    let list = a(&format!("{} [role=\"list\"]", part("rx_frequency")));
    let seen = page.eval(&format!(
        "(() => {{ const list = __wsjtRust.one({}); const row = [...list.querySelectorAll('[data-row]')].pop(); \
         const b = row.getBoundingClientRect(), o = list.getBoundingClientRect(); \
         return [list.clientHeight, list.scrollTop, list.scrollHeight - list.clientHeight - list.scrollTop, \
           Number(row.dataset.message), b.height > 0 && b.top >= o.top - 0.5 && b.bottom <= o.bottom + 0.5 ? 1 : 0]; }})()",
        quoted(&list)
    ));
    let Json::Array(seen) = seen else {
        panic!("the list of Rx Frequency: {}", seen.text());
    };
    Seen {
        height: number(&seen[0]),
        scrolled: number(&seen[1]),
        below: number(&seen[2]),
        newest: number(&seen[3]),
        is_newest_whole: number(&seen[4]) == 1.0,
    }
}

/// The message of this number that receive marked for Rx Frequency, each of its own period.
fn message(number: u32) -> StationItem {
    StationItem::DecodedMessage(Box::new(wsjt_rust_bandpicture::DecodedMessage {
        content: "HB9BLA K1ABC FN42".into(),
        frequency_hz: 1500.0,
        period_start_ms: T0 + 15_000 * i64::from(number),
        snr_db: -3,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: number,
        for_rx_frequency: true,
    }))
}

/// The list shows the message of this number, its newest, in full.
#[track_caller]
fn assert_newest_in_sight(page: &mut Page, number: u32, when: &str) -> Seen {
    let seen = look(page);
    assert_eq!(seen.newest, f64::from(number), "{when}: the last row");
    assert!(
        seen.is_newest_whole,
        "{when}: Rx Frequency must show its newest message in full, or the operator misses an answer \
         to his call: {seen:?}"
    );
    seen
}

/// The operator looks at the newest message of Rx Frequency for the answer to his call. It stays in
/// sight when he makes the window lower or the waterfall higher, and so does each message that comes
/// afterwards; else he would miss the answer and lose the QSO. Once he has scrolled up to read, the
/// list stays where he scrolled it.
// Proves: TC-010-046
#[test]
fn rx_frequency_follows_its_newest_message_when_its_list_becomes_lower_unless_scrolled_up() {
    // With height left over at full size at every step, so that the list alone becomes lower.
    let width = layout::full_size_width_px();
    let high = layout::full_size_height_px() + 400;
    let opening = Opening::new(shack_base(), station_base(A)).sized(width, high);
    let mut page = Page::open(opening);
    for number in 1..=MANY {
        page.push(&item_message(A, &sourced(message(number))));
    }
    page.settle();
    let first = assert_newest_in_sight(&mut page, MANY, "at first");
    assert!(first.scrolled > 0.0, "the list is full: {first:?}");
    assert!(first.below < 1.0, "it stands at its end: {first:?}");

    page.resize(width, high - 150);
    let lower = look(&mut page);
    assert!(
        lower.height < first.height - 100.0,
        "the list became lower with the window: {lower:?}, before {first:?}"
    );
    assert_newest_in_sight(&mut page, MANY, "in the lower window");
    page.item(A, sourced(message(MANY + 1)));
    assert_newest_in_sight(&mut page, MANY + 1, "a message in the lower window");

    let [left, top, right, bottom] = place(&mut page, &a(&control("divider")));
    page.drag_down((left + right) / 2.0, (top + bottom) / 2.0, 10.0, 8);
    let StationAct::SaveShack(saved) = page.one_post().station_act() else {
        panic!("the drag of the divider gives a SaveShack");
    };
    let [SettingChange::DisplaySetting(DisplaySettingChange::SignalHeightPx(height))] =
        saved.changes[..]
    else {
        panic!("the height of the waterfall alone: {:?}", saved.changes);
    };
    page.shack(vec![display_with(|d| d.signal_height_px = height)]);
    page.settle();
    let after_drag = look(&mut page);
    assert!(
        after_drag.height < lower.height - 40.0,
        "the list became lower with the drag: {after_drag:?}, before {lower:?}"
    );
    assert_newest_in_sight(&mut page, MANY + 1, "after the drag of the divider");
    page.item(A, sourced(message(MANY + 2)));
    let at_end = assert_newest_in_sight(&mut page, MANY + 2, "a message after the drag");

    let up = (at_end.scrolled / 2.0).floor();
    page.eval(&format!(
        "__wsjtRust.one({}).scrollTop = {up}",
        quoted(&a(&format!("{} [role=\"list\"]", part("rx_frequency"))))
    ));
    page.settle();
    assert_eq!(look(&mut page).scrolled, up, "the operator scrolled up");
    page.item(A, sourced(message(MANY + 3)));
    let read = look(&mut page);
    assert_eq!(read.newest, f64::from(MANY + 3), "the message has come");
    assert_eq!(
        read.scrolled, up,
        "a message must not take the operator away from what he scrolled up to read: {read:?}"
    );
    page.resize(width, high - 200);
    let read = look(&mut page);
    assert!(read.height < after_drag.height, "lower again: {read:?}");
    assert_eq!(
        read.scrolled, up,
        "nor must a lower window take him away from it: {read:?}"
    );
}
