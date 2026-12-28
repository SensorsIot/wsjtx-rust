//! TC-010-046 'The newest message of Rx Frequency stays in sight' (CL-050-09), on the page.

use crate::prelude::*;
use wsjt_rust_qso::Message;
use wsjt_rust_settings::{DisplaySettingChange, SettingChange};
use wsjt_rust_ui::StationAct;

/// More messages than the list has room for in the highest window of the test.
const MANY: u32 = 120;

/// The content of the messages received, and of the station's own.
const RECEIVED: &str = "HB9BLA K1ABC FN42";
const SENT: &str = "K1ABC HB9BLA -03";

/// How far one turn of the wheel scrolls up, in CSS pixels: several rows, and less than the list is
/// scrolled down.
const WHEEL_PX: f64 = 300.0;

/// The list of Rx Frequency as the operator sees it, in CSS pixels at full size.
#[derive(Debug)]
struct Seen {
    /// The height of the list.
    height: f64,
    /// How far it is scrolled down.
    scrolled: f64,
    /// How much further it can be scrolled down.
    below: f64,
    /// Its last row: the number of a message received, the content of one sent.
    newest: String,
    /// Whether the box of that row lies inside the box of the list, but for less than one pixel: the
    /// rows are no whole number of pixels high, and the browser scrolls by whole ones.
    is_newest_whole: bool,
}

/// The selector of the element that scrolls.
fn list() -> String {
    a(&format!("{} [role=\"list\"]", part("rx_frequency")))
}

fn look(page: &mut Page) -> Seen {
    let seen = page.eval(&format!(
        "(() => {{ const list = __wsjtRust.one({}); const row = [...list.querySelectorAll('[data-row]')].pop(); \
         const b = row.getBoundingClientRect(), o = list.getBoundingClientRect(); \
         return [list.clientHeight, list.scrollTop, list.scrollHeight - list.clientHeight - list.scrollTop, \
           b.height > 0 && b.top > o.top - 1 && b.bottom < o.bottom + 1 ? 1 : 0, \
           row.dataset.message ?? row.querySelector('[data-column=message]').textContent]; }})()",
        quoted(&list())
    ));
    let Json::Array(seen) = seen else {
        panic!("the list of Rx Frequency: {}", seen.text());
    };
    let Json::String(newest) = &seen[4] else {
        panic!("the last row of Rx Frequency: {}", seen[4].text());
    };
    Seen {
        height: number(&seen[0]),
        scrolled: number(&seen[1]),
        below: number(&seen[2]),
        is_newest_whole: number(&seen[3]) == 1.0,
        newest: newest.clone(),
    }
}

/// When the period of the message with this number began.
fn period_start_ms(number: u32) -> i64 {
    T0 + 15_000 * i64::from(number)
}

/// The message of this number that receive marked for Rx Frequency, each of its own period.
fn message(number: u32) -> StationItem {
    StationItem::DecodedMessage(Box::new(wsjt_rust_bandpicture::DecodedMessage {
        content: RECEIVED.into(),
        frequency_hz: 1500.0,
        period_start_ms: period_start_ms(number),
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

/// The list stands at its end and shows this row, its newest, in full.
#[track_caller]
fn assert_newest_in_sight(page: &mut Page, newest: &str, when: &str) -> Seen {
    let seen = look(page);
    assert_eq!(seen.newest, newest, "{when}: the last row");
    assert!(
        seen.is_newest_whole && seen.below < 1.0,
        "{when}: Rx Frequency must stand at its end and show its newest message in full, or the operator \
         misses an answer to his call: {seen:?}"
    );
    seen
}

/// The operator turns the wheel up over the list, which stands at its end, and the list has come to
/// rest: the browser scrolls smoothly, and tells by `scrollend` that nothing of the turn is left.
#[track_caller]
fn wheel_up(page: &mut Page) -> Seen {
    let before = look(page);
    let [left, top, right, bottom] = place(page, &list());
    page.eval(&format!(
        "(() => {{ window.wsjtRustTestRests = false; __wsjtRust.one({}).addEventListener('scrollend', \
         () => {{ window.wsjtRustTestRests = true; }}, {{ once: true }}); }})()",
        quoted(&list())
    ));
    let number = |n: f64| Json::Number(format!("{n}"));
    page.browser.page(
        "Input.dispatchMouseEvent",
        object(vec![
            ("type", string("mouseWheel")),
            ("x", number((left + right) / 2.0)),
            ("y", number((top + bottom) / 2.0)),
            ("deltaX", number(0.0)),
            ("deltaY", number(-WHEEL_PX)),
        ]),
    );
    page.wait(
        "window.wsjtRustTestRests",
        "the list rests after the turn of the wheel",
    );
    page.settle();
    let up = look(page);
    assert!(
        up.scrolled > 0.0 && up.scrolled < before.scrolled - 100.0 && !up.is_newest_whole,
        "the wheel scrolls the list up, away from its newest message: {up:?}, before {before:?}"
    );
    up
}

/// The operator looks at the newest message of Rx Frequency for the answer to his call. It stays in
/// sight when he makes the window lower or the waterfall higher. When he has scrolled up to read back
/// in his QSO, the list stays there until a new row comes; each new row, a message received or his own
/// transmission, brings it to its end again, else he would miss the answer and lose the QSO.
// Proves: TC-010-046
#[test]
fn rx_frequency_shows_its_newest_message_and_stays_scrolled_up_only_until_the_next_one() {
    // With height left over at full size at every step, so that the list alone becomes lower.
    let width = layout::full_size_width_px();
    let high = layout::full_size_height_px() + 400;
    let opening = Opening::new(shack_base(), station_base(A)).sized(width, high);
    let mut page = Page::open(opening);
    for number in 1..=MANY {
        page.push(&item_message(A, &sourced(message(number))));
    }
    page.settle();
    let first = assert_newest_in_sight(&mut page, &MANY.to_string(), "at first");
    assert!(first.scrolled > 0.0, "the list is full: {first:?}");

    page.resize(width, high - 150);
    let lower = assert_newest_in_sight(&mut page, &MANY.to_string(), "in the lower window");
    assert!(
        lower.height < first.height - 100.0,
        "the list became lower with the window: {lower:?}, before {first:?}"
    );
    page.item(A, sourced(message(MANY + 1)));
    let newest = (MANY + 1).to_string();
    assert_newest_in_sight(&mut page, &newest, "a message in the lower window");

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
    page.shack(vec![display_with(|d| {
        d.signal_height_px = height;
        d.tx_messages_to_rx_frequency = true;
    })]);
    page.settle();
    let after_drag = assert_newest_in_sight(&mut page, &newest, "after the drag of the divider");
    assert!(
        after_drag.height < lower.height - 40.0,
        "the list became lower with the drag: {after_drag:?}, before {lower:?}"
    );
    page.item(A, sourced(message(MANY + 2)));
    let newest = (MANY + 2).to_string();
    assert_newest_in_sight(&mut page, &newest, "a message after the drag");

    let up = wheel_up(&mut page);
    let row = a(&format!(
        "{} {}[data-message=\"{newest}\"]",
        part("rx_frequency"),
        rows_of("received")
    ));
    assert_ne!(
        page.attr(&row, "data-highlight").as_deref(),
        Some(BLACK_ON),
        "the row has no highlight yet"
    );
    let highlighted = ranked(MANY + 2, RECEIVED, period_start_ms(MANY + 2));
    page.item(
        A,
        sourced(StationItem::RankedMessage(Box::new(highlighted))),
    );
    assert_eq!(
        page.attr(&row, "data-highlight").as_deref(),
        Some(BLACK_ON),
        "the row got its highlight"
    );
    let read = look(&mut page);
    assert_eq!(
        read.scrolled, up.scrolled,
        "the highlight of a row already there must not take the operator away from what he scrolled up \
         to read: {read:?}"
    );
    page.resize(width, high - 200);
    let read = look(&mut page);
    assert!(read.height < after_drag.height, "lower again: {read:?}");
    assert_eq!(
        read.scrolled, up.scrolled,
        "nor must a lower window take him away from it: {read:?}"
    );

    page.item(A, sourced(message(MANY + 3)));
    let newest = (MANY + 3).to_string();
    assert_newest_in_sight(&mut page, &newest, "a message after he had scrolled up");

    wheel_up(&mut page);
    page.item(
        A,
        sourced(StationItem::SentMessage(Message {
            content: SENT.into(),
            frequency_hz: 1500.0,
            period_start_ms: period_start_ms(MANY + 4),
            snr_db: None,
        })),
    );
    assert_newest_in_sight(
        &mut page,
        SENT,
        "his own transmission after he had scrolled up",
    );
}
