//! TC-010-047 'Band Activity stays where the operator scrolled it' (CL-113-01), on the page.

use crate::prelude::fit::{give_many_rows, many_messages, Window};
use crate::prelude::*;

/// The number of the message whose row the operator taps, one near the top of the period.
const TAPPED: u32 = 5;

/// A highlight other than the one the fixtures give.
const OTHER_HIGHLIGHT: &str = "#66ccff";

/// How far down the page is scrolled, in CSS pixels.
fn scrolled(page: &mut Page) -> f64 {
    number(&page.eval("window.scrollY"))
}

/// Whether the row itself has the focus.
fn has_focus(page: &mut Page, row: &str) -> bool {
    let script = format!("document.activeElement === __wsjtRust.one({})", quoted(row));
    page.eval(&script) == Json::Bool(true)
}

/// On a phone the operator taps a row of Band Activity and scrolls on to another one. When the
/// tapped row, now out of sight, gets another highlight, the page stays under his finger; else he
/// would tap, and call, a station he did not choose. The row keeps the focus, so that he does not lose
/// his place at a keyboard.
// Proves: TC-010-047
#[test]
fn on_a_phone_the_page_stays_when_the_tapped_row_scrolled_out_of_sight_changes() {
    let mut page = Window::Phone.open();
    give_many_rows(&mut page, T0);
    let row = a(&format!(
        "{} {}[data-message=\"{TAPPED}\"]",
        part("band_activity"),
        rows_of("received")
    ));
    page.eval(&format!(
        "__wsjtRust.one({}).scrollIntoView({{ block: 'center', inline: 'center' }})",
        quoted(&row)
    ));
    page.settle();
    let [left, top, right, bottom] = place(&mut page, &row);
    page.tap_at((left + right) / 2.0, (top + bottom) / 2.0);
    assert!(has_focus(&mut page, &row), "the tapped row has the focus");

    page.eval("window.scrollBy(0, window.innerHeight)");
    page.settle();
    let before = scrolled(&mut page);
    let [_, _, _, bottom] = place(&mut page, &row);
    assert!(before > 0.0, "the page is scrolled down: {before}");
    assert!(
        bottom < -100.0,
        "the tapped row is well above the window: its lower edge at {bottom}"
    );
    assert!(
        has_focus(&mut page, &row),
        "the tapped row has the focus out of sight too"
    );
    assert_ne!(
        page.attr(&row, "data-highlight").as_deref(),
        Some(OTHER_HIGHLIGHT),
        "the highlight is still the one before"
    );

    let mut changed = many_messages(T0, 1)
        .into_iter()
        .find(|message| message.decoded_message.message_number == TAPPED)
        .expect("the message of the tapped row");
    changed.highlight = Some(OTHER_HIGHLIGHT.into());
    page.item(A, sourced(StationItem::RankedMessage(Box::new(changed))));

    assert_eq!(
        page.attr(&row, "data-highlight").as_deref(),
        Some(OTHER_HIGHLIGHT),
        "the tapped row shows its new highlight"
    );
    assert!(
        has_focus(&mut page, &row),
        "the tapped row must keep the focus as it changes, or the operator at the keyboard loses his place"
    );
    let after = scrolled(&mut page);
    assert_eq!(
        after, before,
        "the page must stay where the operator scrolled it when the row he tapped before changes out of \
         sight, or it moves under his finger and he calls a station he did not choose"
    );
}
