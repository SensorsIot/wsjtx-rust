//! TC-055-006 'Band Activity in ranking's order' (CL-055-04).

use crate::prelude::*;
use wstx_ranking::RankedMessage;

/// The messages of Band Activity, top first.
fn messages(page: &mut Page) -> Vec<String> {
    page.texts(&a(&format!(
        "{} {} [data-column=\"message\"]",
        part("band_activity"),
        rows_of("received")
    )))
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
const ARRIVED: [&str; 3] = ["CQ K1ABC FN42", "CQ DL1XYZ JO62", "CQ JA1AAA PM95"];

/// The base run: once the RankedList has come, the period stands in its order.
// Proves: TC-055-006-P
#[test]
fn a_period_stands_in_the_order_of_its_ranked_list() {
    let mut page = given(true);
    assert_eq!(messages(&mut page), RANKED);
}

// Proves: TC-055-006-P
// Factor: ranked=notCome
#[test]
fn until_the_ranked_list_comes_the_messages_stand_in_the_order_ranking_gave_them() {
    let mut page = given(false);
    assert_eq!(messages(&mut page), ARRIVED);
}

/// Marks the header of a column of Band Activity, found by its text, for a click.
fn mark_header(page: &mut Page, text: &str) -> bool {
    page.eval(&format!(
        "(() => {{ const part = __wstx.one({}); \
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
        page.eval("__wstx.one('[data-test-header]').removeAttribute('data-test-header')");
        page.settle();
        assert_eq!(messages(&mut page), RANKED, "after a click on {header}");
    }
    page.assert_no_post();
}
