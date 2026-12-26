//! TC-055-006 'Band Activity in ranking's order' (CL-055-04). The page's clock is the TestFake
//! of the clock: it moves only where a test advances it, so a row that shows has shown without a
//! timer.

use crate::prelude::*;
use wsjt_rust_ranking::RankedMessage;

/// The messages of Band Activity, top first.
fn messages(page: &mut Page) -> Vec<String> {
    page.texts(&a(&format!(
        "{} {} [data-column=\"message\"]",
        part("band_activity"),
        rows_of("received")
    )))
}

/// All that Band Activity shows, for the message of a failure: its messages, its header and each of
/// its rows, whatever their kind.
fn shown(page: &mut Page) -> String {
    let band = part("band_activity");
    let messages = messages(page);
    let header = page.text(&a(&format!("{band} {}", line("header"))));
    let kinds = ["[data-row]", "[data-empty]", "[data-text=\"divider\"]"];
    let rows = page.texts(&kinds.map(|kind| a(&format!("{band} {kind}"))).join(", "));
    format!(
        "Band Activity shows the messages {messages:?}, the header {header:?}, the rows {rows:?}"
    )
}

/// Three CQs that come in the order K1ABC, DL1XYZ, JA1AAA, and that ranking ranks JA1AAA,
/// K1ABC, DL1XYZ: an order that is neither theirs, nor of Freq, nor of dB, nor of the callsigns.
fn arrived() -> (Vec<RankedMessage>, Vec<RankedMessage>) {
    let mut messages = three_cqs(T0, 1);
    for (message, (rank, snr)) in messages.iter_mut().zip([(2, -3), (3, -20), (1, -11)]) {
        message.rank = Some(rank);
        message.decoded_message.snr_db = snr;
    }
    let ranked = vec![
        messages[2].clone(),
        messages[0].clone(),
        messages[1].clone(),
    ];
    (messages, ranked)
}

/// The page with these RankedMessages come one by one, and the RankedList if it has come.
fn given(list_come: bool) -> Page {
    let (messages, ranked) = arrived();
    let mut items: Vec<SourcedItem> = messages
        .into_iter()
        .map(|m| sourced(StationItem::RankedMessage(Box::new(m))))
        .collect();
    if list_come {
        items.push(sourced(StationItem::RankedList(Box::new(ranked_list(
            T0, ranked,
        )))));
    }
    Page::open(Opening::new(shack_base(), station_base(A)).items(items))
}

const RANKED: [&str; 3] = ["CQ JA1AAA PM95", "CQ K1ABC FN42", "CQ DL1XYZ JO62"];

/// The base run: once the RankedList has come, the period stands in its order.
// Proves: TC-055-006-P
#[test]
fn a_period_stands_in_the_order_of_its_ranked_list() {
    let mut page = given(true);
    assert_eq!(messages(&mut page), RANKED);
}

/// The period's RankedMessages have come and its RankedList has not: nothing of the period shows.
// Proves: TC-055-006-P
// Factor: ranked=notCome
#[test]
fn until_the_ranked_list_comes_nothing_of_the_period_shows() {
    let mut page = given(false);
    assert_eq!(messages(&mut page), Vec::<String>::new());
}

/// A whole period shows at its RankedList, before any time has passed; time alone changes nothing.
// Proves: TC-055-006-P
// Factor: ranked=come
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
    page.advance_with_heartbeats(15_000);
    assert_eq!(
        messages(&mut page).len(),
        3,
        "nothing on a timer: {}",
        shown(&mut page)
    );
}

/// The period's RankedMessages have come and its RankedList has not: nothing of the period shows,
/// neither at once nor after time has passed; at its RankedList it shows whole.
// Proves: TC-055-006-P
// Factor: ranked=notCome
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
    page.advance_with_heartbeats(15_000);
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

/// A RankedList with complete false, then the period's RankedList with complete true: the first
/// shows in its order, the second takes its place in its own order.
// Proves: TC-055-006-P
// Factor: ranked=partialThenComplete
#[test]
fn a_partial_ranked_list_shows_in_its_order_and_the_complete_one_takes_its_place() {
    let (messages_come, ranked) = arrived();
    // The partial attempt has decoded K1ABC and DL1XYZ and ranks DL1XYZ first: the reverse of
    // their order in the complete RankedList.
    let partial_ranked: Vec<RankedMessage> = [(1usize, 1u32), (0, 2)]
        .iter()
        .map(|&(at, rank)| {
            let mut m = messages_come[at].clone();
            m.rank = Some(rank);
            m
        })
        .collect();
    let mut partial = ranked_list(T0, partial_ranked);
    partial.period_decoded.complete = false;
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)));
    for m in &messages_come[..2] {
        page.item(A, sourced(StationItem::RankedMessage(Box::new(m.clone()))));
    }
    page.item(A, sourced(StationItem::RankedList(Box::new(partial))));
    assert_eq!(
        messages(&mut page),
        ["CQ DL1XYZ JO62", "CQ K1ABC FN42"],
        "the partial RankedList in its order"
    );
    page.item(
        A,
        sourced(StationItem::RankedMessage(Box::new(
            messages_come[2].clone(),
        ))),
    );
    page.item(
        A,
        sourced(StationItem::RankedList(Box::new(ranked_list(T0, ranked)))),
    );
    assert_eq!(
        messages(&mut page),
        RANKED,
        "the complete RankedList in its place, in its own order"
    );
}

/// Marks the header of a column of Band Activity, found by its text, for a click.
fn mark_header(page: &mut Page, text: &str) -> bool {
    page.eval(&format!(
        "(() => {{ const part = __wsjtRust.one({}); \
         const e = [...part.querySelectorAll('*')].find(x => !x.closest('[data-row]') \
         && x.children.length === 0 && x.textContent.trim() === {}); \
         if (!e) return false; e.setAttribute('data-test-header', ''); return true; }})()",
        quoted(&a(&part("band_activity"))),
        quoted(text)
    )) == Json::Bool(true)
}

// Proves: TC-055-006-N
// Factor: headerClicked=true
#[test]
fn a_click_on_a_column_header_sorts_nothing() {
    let mut page = given(true);
    for header in ["UTC", "dB", "DT", "Freq", "Message"] {
        assert!(mark_header(&mut page, header), "the header {header}");
        page.click("[data-test-header]");
        page.double_click("[data-test-header]");
        page.eval("__wsjtRust.one('[data-test-header]').removeAttribute('data-test-header')");
        page.settle();
        assert_eq!(messages(&mut page), RANKED, "after a click on {header}");
    }
    page.assert_no_post();
}
