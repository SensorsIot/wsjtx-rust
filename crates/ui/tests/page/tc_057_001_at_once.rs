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
        vec!["CQ K1ABC FN42", "CQ DL1XYZ JO62", "CQ JA1AAA PM95"]
    );
    page.advance(15_000);
    assert_eq!(messages(&mut page).len(), 3, "nothing on a timer");
}

// Proves: TC-057-001-P
// Factor: arrival=beforeRankedList
#[test]
fn a_ranked_message_shows_as_soon_as_ranking_gives_it() {
    let mut page = open_base();
    let first = ranked(1, "CQ K1ABC FN42", T0);
    page.push(&item_message(
        A,
        &sourced(StationItem::RankedMessage(Box::new(first))),
    ));
    page.settle();
    assert_eq!(messages(&mut page), vec!["CQ K1ABC FN42"]);
}
