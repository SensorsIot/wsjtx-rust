//! TC-057-001 'A new period at once' (CL-057-01), in Band Activity. The page's clock is the TestFake
//! of the clock: it moves only where a test advances it, so a row that shows has shown without a
//! timer.

use crate::prelude::*;

/// The messages of Band Activity, top first.
fn messages(page: &mut Page) -> Vec<String> {
    page.texts(&a(&format!(
        "{} {} [data-column=\"message\"]",
        part("band_activity"),
        rows_of("received")
    )))
}

/// All that Band Activity shows, for the message of a failure: its messages, its header and each of
/// its rows, whatever their kind; and the errors the page did not catch.
fn shown(page: &mut Page) -> String {
    let band = part("band_activity");
    let messages = messages(page);
    let header = page.text(&a(&format!("{band} {}", line("header"))));
    let kinds = ["[data-row]", "[data-empty]", "[data-text=\"divider\"]"];
    let rows = page.texts(&kinds.map(|kind| a(&format!("{band} {kind}"))).join(", "));
    let uncaught = page.uncaught();
    format!(
        "Band Activity shows the messages {messages:?}, the header {header:?}, the rows {rows:?}; \
         errors not caught: {uncaught:?}"
    )
}

/// The base run: a whole period shows at its RankedList, before any time has passed; time alone
/// changes nothing.
// Proves: TC-057-001-P
#[test]
fn a_period_shows_whole_at_its_ranked_list() {
    let mut page = open_base();
    for item in period(T0, three_cqs(T0, 1)) {
        page.push(&item_message(A, &item));
    }
    page.settle();
    assert_eq!(
        messages(&mut page),
        vec!["CQ K1ABC FN42", "CQ DL1XYZ JO62", "CQ JA1AAA PM95"],
        "{}",
        shown(&mut page)
    );
    page.advance(15_000);
    assert_eq!(
        messages(&mut page).len(),
        3,
        "nothing on a timer: {}",
        shown(&mut page)
    );
}

/// The period's RankedMessages have come and its RankedList has not: nothing of the period shows,
/// neither at once nor after time has passed; at its RankedList it shows whole.
// Proves: TC-057-001-P
// Factor: arrival=beforeRankedList
#[test]
fn before_its_ranked_list_nothing_of_the_period_shows() {
    let mut page = open_base();
    let mut items = period(T0, three_cqs(T0, 1));
    let list = items.pop().expect("the RankedList of the period");
    for item in &items {
        page.push(&item_message(A, item));
    }
    page.settle();
    assert_eq!(
        messages(&mut page),
        Vec::<String>::new(),
        "before the RankedList"
    );
    page.advance(15_000);
    assert_eq!(
        messages(&mut page),
        Vec::<String>::new(),
        "nothing on a timer"
    );
    page.push(&item_message(A, &list));
    page.settle();
    assert_eq!(
        messages(&mut page),
        vec!["CQ K1ABC FN42", "CQ DL1XYZ JO62", "CQ JA1AAA PM95"],
        "whole at its RankedList"
    );
}
