//! Band Activity shows one receive period, the last one, and a transmission takes nothing from it.
//! Why: the operator looks for whom to call. Every row is fresh, and the top line is the station
//! Auto calls; an older period beside it would give a second order.

use crate::prelude::*;
use wsjt_rust_auto::{DropNextStation, NextStation};
use wsjt_rust_shacklog::DXCallGiven;
use wsjt_rust_ui::{
    ActAnswer, ActId, LinksSeam, SourcedItem, StationAct, StationLinksSeam, StationOwnersSeam,
    StationUI, StationUISeams,
};

const PERIOD_MS: i64 = 15_000;

/// The period of this number after T0, with one CQ of its own station, or without a decode.
fn give(page: &mut Page, number: u32, callsign: Option<&str>) {
    let content = callsign.map(|call| format!("CQ {call} FN42"));
    let heard: Vec<_> = content.iter().map(|cq| (number + 1, cq.as_str())).collect();
    give_ranked(page, number, &heard);
}

/// The period of this number after T0 with these messages, each with its message number, in the
/// order of the RankedList. By themselves they come before it, in the order of their decoding.
fn give_ranked(page: &mut Page, number: u32, heard: &[(u32, &str)]) {
    let start = T0 + PERIOD_MS * i64::from(number);
    let mut list = Vec::new();
    for (rank, (message_number, content)) in (1..).zip(heard) {
        let mut message = ranked(*message_number, content, start);
        message.rank = Some(rank);
        list.push(message);
    }
    let mut decoded = list.clone();
    decoded.sort_by_key(|message| message.decoded_message.message_number);
    for message in decoded {
        page.item(A, sourced(StationItem::RankedMessage(Box::new(message))));
    }
    let list = ranked_list(start, list);
    page.item(A, sourced(StationItem::RankedList(Box::new(list))));
    page.settle();
}

/// The station transmits in the period of this number.
fn transmits(page: &mut Page, number: u32) {
    let mut list = ranked_list(T0 + PERIOD_MS * i64::from(number), Vec::new());
    list.period_decoded.transmit_period = true;
    page.item(A, sourced(StationItem::RankedList(Box::new(list))));
    page.settle();
}

/// The rows of a kind in Band Activity.
fn rows(kind: &str) -> String {
    a(&format!("{} {}", part("band_activity"), rows_of(kind)))
}

#[track_caller]
fn assert_shown(page: &mut Page, message: &str, transmitted: usize) {
    assert_all_shown(page, &[message], transmitted);
}

/// These messages from the top down, and no other.
#[track_caller]
fn assert_all_shown(page: &mut Page, messages: &[&str], transmitted: usize) {
    let shown = page.texts(&format!("{} [data-column=\"message\"]", rows("received")));
    assert_eq!(
        shown, messages,
        "Band Activity shows the last receive period alone, in the order of its RankedList"
    );
    let sent = page.count(&rows("tx_period"));
    assert_eq!(
        sent, transmitted,
        "Band Activity shows whether the station transmitted since"
    );
}

/// The messages whose stations the double-clicks so far asked to call.
fn called(page: &mut Page) -> Vec<u32> {
    let posts = page.posts();
    let chosen = posts.iter().filter(|post| post.name == "station_chosen");
    let number = |post: &Post| match post.station_act() {
        StationAct::StationChosen(chosen) => chosen.ranked_message.message_number,
        other => panic!("a StationChosen: {other:?}"),
    };
    chosen.map(number).collect()
}

// Proves: TC-010-044
#[test]
fn band_activity_shows_the_last_receive_period_alone_also_through_a_transmission() {
    let mut page = open_base();
    for (number, call) in ["K1ABC", "DL1XYZ", "JA1AAA", "G4XYZ"]
        .into_iter()
        .enumerate()
    {
        give(&mut page, number as u32, Some(call));
        assert_shown(&mut page, &format!("CQ {call} FN42"), 0);
    }
    transmits(&mut page, 4);
    assert_shown(&mut page, "CQ G4XYZ FN42", 1);
    page.double_click(&rows("received"));
    assert_eq!(called(&mut page), [4], "its rows can still be clicked");
    give(&mut page, 5, Some("F5AAA"));
    assert_shown(&mut page, "CQ F5AAA FN42", 0);
    transmits(&mut page, 6);
    give(&mut page, 7, None);
    transmits(&mut page, 8);
    assert_eq!(page.count(&rows("received")), 0);
    let text = page.shown_text(&a(&part("band_activity")));
    assert!(
        text.contains("No stations decoded"),
        "a period without a decode says so: {text}"
    );
    // The top line is the first of the RankedList, the station Auto calls, not the first decoded.
    let heard = [
        (12, "CQ DL1XYZ JO62"),
        (10, "CQ K1ABC FN42"),
        (11, "CQ JA1AAA PM95"),
    ];
    let in_order = heard.map(|(_, message)| message);
    give_ranked(&mut page, 9, &heard);
    assert_all_shown(&mut page, &in_order, 0);
    transmits(&mut page, 10);
    assert_all_shown(&mut page, &in_order, 1);
}

/// Why: a new period comes every 15 s, also between the two clicks. The operator would call a
/// station he never chose.
// Proves: TC-010-044
#[test]
fn a_double_click_calls_the_station_of_its_first_click_when_a_new_period_comes_between() {
    let mut page = open_base();
    give(&mut page, 0, Some("K1ABC"));
    let [left, top, right, bottom] = place(&mut page, &rows("received"));
    let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
    page.click_at(x, y, "left", 0);
    give(&mut page, 1, Some("DL1XYZ"));
    page.second_click_at(x, y);
    assert_eq!(
        called(&mut page),
        [1],
        "the station of the first click is called"
    );
}

/// Why: with Auto on a double-click still means "call him". The operator must see that his choice
/// waits and be able to take it back, and a mere click must start nothing.
// Proves: TC-010-044
#[test]
fn with_auto_on_a_click_starts_nothing_a_double_click_chooses_once_and_cancel_drops_him_once() {
    let mut page = open(base_with(StationValue::AutoOn(true)));
    let text = a(&value("next_station"));
    let cancel = a(&act("drop_next_station"));
    assert!(!page.visible(&cancel), "nobody waits");
    give(&mut page, 0, Some("K1ABC"));
    page.click(&rows("received"));
    let posts = page.posts();
    assert_eq!(posts.len(), 1, "a click gives the DX call alone: {posts:?}");
    let expected = StationAct::DxCallGiven(DXCallGiven {
        station_letter: "A".into(),
        callsign: "K1ABC".into(),
    });
    assert_eq!(posts[0].station_act(), expected);

    give(&mut page, 1, Some("DL1XYZ"));
    let [left, top, right, bottom] = place(&mut page, &rows("received"));
    let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
    page.click_at(x, y, "left", 0);
    give(&mut page, 2, Some("JA1AAA"));
    page.second_click_at(x, y);
    assert_eq!(
        called(&mut page),
        [2],
        "the station of the first click is chosen, once"
    );

    let next = |callsign: &str| NextStation {
        callsign: callsign.into(),
        start_refusal: None,
    };
    page.station(A, vec![StationValue::NextStation(Some(next("DL1XYZ")))]);
    page.settle();
    assert_eq!(page.shown_text(&text), "Next: DL1XYZ");
    assert!(page.visible(&cancel), "a Cancel beside the next station");
    let before = page.posts().len();
    page.click(&cancel);
    let posts = page.posts().split_off(before);
    assert_eq!(posts.len(), 1, "Cancel drops him once: {posts:?}");
    let drop = StationAct::DropNextStation(DropNextStation);
    assert_eq!(posts[0].station_act(), drop);

    page.station(A, vec![StationValue::NextStation(None)]);
    page.settle();
    assert!(!page.visible(&text), "nobody waits any more");
    assert!(!page.visible(&cancel), "no Cancel without a next station");
}

/// Takes what a StationUI gives and drops it: only what it kept counts here.
struct Nobody;

impl StationOwnersSeam for Nobody {
    fn request(&mut self, _: ActId, _: StationAct) {}
}

impl LinksSeam<StationValue> for Nobody {
    fn shown_value(&mut self, _: &StationValue) {}
    fn act_answer(&mut self, _: ActId, _: ActAnswer) {}
}

impl StationLinksSeam for Nobody {
    fn shown_item(&mut self, _: &SourcedItem) {}
}

/// Why: a page opened or connected again in the middle of a QSO would be empty until the next
/// period. The empty list is the one ranking gives again when a new source has begun; it looks like
/// a period without a decode and is none.
// Proves: TC-010-044
#[test]
fn a_page_opened_later_shows_the_last_receive_period_through_an_empty_list_and_a_transmission() {
    let mut station = StationUI::new(StationUISeams {
        owners: Box::new(Nobody),
        links: Box::new(Nobody),
    });
    for item in period(T0, vec![ranked(1, "CQ K1ABC FN42", T0)]) {
        station.item(item.item);
    }
    station.new_source();
    let again = ranked_list(T0, Vec::new());
    station.item(StationItem::RankedList(Box::new(again.clone())));
    let mut sent = ranked_list(T0 + PERIOD_MS, Vec::new());
    sent.period_decoded.transmit_period = true;
    station.item(StationItem::RankedList(Box::new(sent)));
    let items = station.shown().1.into_iter().cloned().collect();
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(items));
    assert_shown(&mut page, "CQ K1ABC FN42", 1);
    let mut given_again = sourced(StationItem::RankedList(Box::new(again)));
    given_again.source = Some(2);
    page.item(A, given_again);
    page.settle();
    assert_shown(&mut page, "CQ K1ABC FN42", 1);
}
