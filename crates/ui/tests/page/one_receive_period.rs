//! Band Activity shows on top who waits for an answer, below them one receive period, the last one,
//! and a transmission takes nothing from it.
//! Why: the operator looks for whom to call. The top line is the OtherStation Auto calls; an older
//! period beside it would give a second order.

use crate::links::{opened_now, ForThePage, Nobody};
use crate::prelude::*;
use wsjt_rust_ranking::{ContestTally, RankedMessage, RankingClass, RankingResultKind};
use wsjt_rust_settings::contest_table;
use wsjt_rust_shacklog::DXCallGiven;
use wsjt_rust_ui::{StationAct, StationUI, StationUISeams};

const PERIOD_MS: i64 = 15_000;

/// The period of this number after T0, with one CQ of its own OtherStation, or without a decode.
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
    for (rank, (message_number, content)) in (0..).zip(heard) {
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

/// The OwnStation transmits in the period of this number.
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
        "Band Activity shows whether the OwnStation transmitted since"
    );
}

/// The messages whose OtherStations the DoubleClicks so far asked to call.
fn called(page: &mut Page) -> Vec<u32> {
    let posts = page.posts();
    let chosen = posts.iter().filter(|post| post.name == "station_chosen");
    let number = |post: &Post| match post.station_act() {
        StationAct::StationChosen(chosen) => chosen.ranked_message.message_number,
        other => panic!("a StationChosen: {other:?}"),
    };
    chosen.map(number).collect()
}

// The operator needs the last receive period in Auto's order even while the OwnStation transmits.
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
    // The top line is the first of the RankedList, the OtherStation Auto calls, not the first
    // decoded.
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

// A new period between clicks must not redirect the call to the OtherStation now under the pointer.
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
        "the OtherStation of the first click is called"
    );
}

// With Auto on the operator can choose one call without a single click starting a QSO.
// Proves: TC-010-044
#[test]
fn with_auto_on_a_click_starts_nothing_and_a_double_click_chooses_once() {
    let mut page = open(base_with(StationValue::AutoOn(true)));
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
        "the OtherStation of the first click is chosen, once"
    );
}

/// "HB9BLA <callsign> <tail>" of the period of this number, from a caller who waits, on top.
fn caller(message_number: u32, callsign: &str, number: u32) -> RankedMessage {
    let start = T0 + PERIOD_MS * i64::from(number);
    let mut message = ranked(message_number, &format!("HB9BLA {callsign} FN42"), start);
    message.ranking_class = Some(RankingClass::CallsUs);
    message.result_kind = Some(RankingResultKind::CallsOwnCallsign);
    message
}

/// "CQ <callsign> JO62" of the period of this number, below the callers.
fn cq(message_number: u32, callsign: &str, number: u32) -> RankedMessage {
    let start = T0 + PERIOD_MS * i64::from(number);
    ranked(message_number, &format!("CQ {callsign} JO62"), start)
}

/// Ranking gives the StationUI the list of the period of this number, in this order, and before it
/// each message of that period by itself.
fn ranks(own_station: &mut StationUI, number: u32, list: &[RankedMessage]) {
    let start = T0 + PERIOD_MS * i64::from(number);
    let of_the_period = |m: &&RankedMessage| m.decoded_message.period_start_ms == start;
    for message in list.iter().filter(of_the_period) {
        own_station.item(StationItem::RankedMessage(Box::new(message.clone())));
    }
    ranks_again(own_station, number, list);
}

/// The list of the period of this number alone, its ranks counted from the top.
fn ranks_again(own_station: &mut StationUI, number: u32, list: &[RankedMessage]) {
    let mut messages = list.to_vec();
    for (rank, message) in (0..).zip(&mut messages) {
        message.rank = Some(rank);
    }
    let start = T0 + PERIOD_MS * i64::from(number);
    let decoded = messages.iter().map(|m| &m.decoded_message);
    let of_the_period = decoded.filter(|m| m.period_start_ms == start);
    let first = of_the_period.map(|m| m.message_number).min();
    let mut list = ranked_list(start, messages);
    // The callers of earlier periods are not counted in it.
    list.period_decoded.first_number = first.unwrap_or(list.period_decoded.next_number);
    own_station.item(StationItem::RankedList(Box::new(list)));
}

/// These messages from the top down, and of them those marked as of an earlier period.
#[track_caller]
fn assert_waiting(page: &mut Page, messages: &[&str], earlier: &[&str]) {
    assert_all_shown(page, messages, 0);
    let marked = "[data-row=\"received\"][data-earlier] [data-column=\"message\"]";
    let marked = page.texts(&a(&format!("{} {marked}", part("band_activity"))));
    assert_eq!(marked, earlier, "the callers heard before the period shown");
}

// Whoever called and has no answer must stay in sight, and the operator must see that he was not
// heard just now. Once answered he must be gone, or he is called twice.
// Proves: TC-010-044
#[test]
fn a_caller_of_an_earlier_period_stays_on_top_and_marked_until_he_is_answered() {
    let given = ForThePage::default();
    let mut own_station = given.own_station(station_base(A));
    let mut page = open_base();

    ranks(
        &mut own_station,
        0,
        &[caller(1, "K1ABC", 0), cq(2, "DL1XYZ", 0)],
    );
    given.hand_on(&mut page);
    let now = ["HB9BLA K1ABC FN42", "CQ DL1XYZ JO62"];
    assert_waiting(&mut page, &now, &[]);

    // The next period brings a caller of a higher rank and a CQ; K1ABC is not heard again.
    let second = [
        caller(3, "W9XYZ", 2),
        caller(1, "K1ABC", 0),
        cq(4, "JA1AAA", 2),
    ];
    ranks(&mut own_station, 2, &second);
    given.hand_on(&mut page);
    let three = ["HB9BLA W9XYZ FN42", "HB9BLA K1ABC FN42", "CQ JA1AAA JO62"];
    assert_waiting(&mut page, &three, &["HB9BLA K1ABC FN42"]);

    // A period without a decode takes neither away.
    ranks(
        &mut own_station,
        4,
        &[caller(3, "W9XYZ", 2), caller(1, "K1ABC", 0)],
    );
    given.hand_on(&mut page);
    let two = ["HB9BLA W9XYZ FN42", "HB9BLA K1ABC FN42"];
    assert_waiting(&mut page, &two, &two);

    ranks_again(&mut own_station, 4, &[caller(1, "K1ABC", 0)]);
    given.hand_on(&mut page);
    let last = ["HB9BLA K1ABC FN42"];
    assert_waiting(&mut page, &last, &last);
    ranks_again(&mut own_station, 4, &[]);
    given.hand_on(&mut page);
    assert_waiting(&mut page, &[], &[]);
}

// A caller of the period shown who has his answer must not keep the top line: the operator would call
// him again.
// Proves: TC-010-044
#[test]
fn the_last_caller_who_leaves_the_period_shown_stands_behind_a_station_auto_may_call() {
    let given = ForThePage::default();
    let mut own_station = given.own_station(station_base(A));
    let mut page = open_base();
    let busy = of_class(3, "G4XYZ F5AAA -10", RankingClass::Wait);
    let list = [caller(1, "K1ABC", 0), cq(2, "DL1XYZ", 0), busy];
    ranks(&mut own_station, 0, &list);
    given.hand_on(&mut page);
    let all = ["HB9BLA K1ABC FN42", "CQ DL1XYZ JO62", "G4XYZ F5AAA -10"];
    assert_waiting(&mut page, &all, &[]);

    // He has left, and ranking has dropped the messages of the period.
    ranks_again(&mut own_station, 0, &[]);
    given.hand_on(&mut page);
    let shown = page.texts(&format!("{} [data-column=\"message\"]", rows("received")));
    assert_eq!(shown.len(), 3, "the period keeps its rows: {shown:?}");
    assert_eq!(
        shown[0], all[1],
        "the OtherStation Auto calls stands above his"
    );
}

/// A message of the first period whose OtherStation Auto does not call, in this class.
fn of_class(message_number: u32, content: &str, class: RankingClass) -> RankedMessage {
    let mut message = ranked(message_number, content, T0);
    message.ranking_class = Some(class);
    message.result_kind = None;
    (message.highlight, message.highlight_class) = (None, None);
    message
}

// The operator wants to see everybody on the band, also whom Auto does not call, and to tell at a
// glance with whom a QSO brings nothing.
// Proves: TC-010-044
#[test]
fn every_decoded_station_has_its_row_and_only_those_ranking_gives_grey_are_grey() {
    let mut page = open_base();
    let grey = |number, content, class| {
        let mut message = of_class(number, content, class);
        message.grey = true;
        message
    };
    let list = [
        caller(8, "K1ABC", 0),
        cq(7, "DL1XYZ", 0),
        ranked(6, "G4XYZ F5AAA RR73", T0),
        of_class(5, "G4ABC JA1AAA -10", RankingClass::Wait),
        of_class(4, "CQ W9XYZ EN37", RankingClass::WorkedBefore),
        grey(3, "CQ N5KO EM12", RankingClass::Confirmed),
        grey(2, "CQ AS VK3ABC QF22", RankingClass::NotSuitable),
        grey(1, "CQ PY2ABC GG66", RankingClass::Ignored),
    ];
    let contents = list
        .each_ref()
        .map(|m| m.decoded_message.content.to_owned());
    page.items(A, period(T0, list.into()));
    page.settle();
    assert_all_shown(&mut page, &contents.each_ref().map(String::as_str), 0);
    let grey = page.texts(&format!(
        "{}[data-grey] [data-column=\"message\"]",
        rows("received")
    ));
    assert_eq!(grey, contents[5..], "the grey rows");
}

// After receive began anew two rows can have the same message number: the DoubleClick must call the
// OtherStation of the row clicked, not the other one.
// Proves: TC-010-044
#[test]
fn a_double_click_names_the_row_clicked_where_two_sources_gave_the_same_message_number() {
    let given = ForThePage::default();
    let mut own_station = given.own_station(station_base(A));
    let mut page = open_base();
    ranks(&mut own_station, 0, &[caller(1, "K1ABC", 0)]);
    own_station.new_source();
    ranks(
        &mut own_station,
        2,
        &[caller(1, "K1ABC", 0), cq(1, "DL1XYZ", 2)],
    );
    given.hand_on(&mut page);
    let both = ["HB9BLA K1ABC FN42", "CQ DL1XYZ JO62"];
    assert_waiting(&mut page, &both, &[both[0]]);
    let earlier = format!("{}[data-earlier]", rows("received"));
    let now = format!("{}:not([data-earlier])", rows("received"));
    page.double_click(&earlier);
    page.double_click(&now);
    let posts = page.posts();
    let chosen = posts.iter().filter(|post| post.name == "station_chosen");
    let named = chosen.map(|post| match post.station_act() {
        StationAct::StationChosen(chosen) => {
            let row = chosen.ranked_message;
            (row.source, row.message_number)
        }
        other => panic!("a StationChosen: {other:?}"),
    });
    assert_eq!(named.collect::<Vec<_>>(), [(1, 1), (2, 1)]);
}

// A later page needs the same OtherStations to call after an empty update and a transmission.
// Proves: TC-010-044
#[test]
fn a_page_opened_later_shows_the_last_receive_period_through_an_empty_list_and_a_transmission() {
    let mut own_station = StationUI::new(StationUISeams {
        owners: Box::new(Nobody),
        links: Box::new(Nobody),
    });
    for item in period(T0, vec![ranked(1, "CQ K1ABC FN42", T0)]) {
        own_station.item(item.item);
    }
    own_station.new_source();
    let again = ranked_list(T0, Vec::new());
    own_station.item(StationItem::RankedList(Box::new(again.clone())));
    let mut sent = ranked_list(T0 + PERIOD_MS, Vec::new());
    sent.period_decoded.transmit_period = true;
    own_station.item(StationItem::RankedList(Box::new(sent)));
    let items = own_station.shown().1.into_iter().cloned().collect();
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(items));
    assert_shown(&mut page, "CQ K1ABC FN42", 1);
    let mut given_again = sourced(StationItem::RankedList(Box::new(again)));
    given_again.source = Some(2);
    page.item(A, given_again);
    page.settle();
    assert_shown(&mut page, "CQ K1ABC FN42", 1);
}

/// The page shows the tally of the contest, so many received rows, and the late mark or not.
#[track_caller]
fn assert_contest_shown(page: &mut Page, which: &str, received: usize, late: bool) {
    let tally = page.shown_text(&a(&line("contest")));
    assert!(
        tally.contains("17 QSOs · 9 multipliers · score 306"),
        "{which} shows the tally: {tally}"
    );
    let shown = page.count(&rows("received"));
    assert_eq!(shown, received, "{which}: the rows of Band Activity");
    let text = page.shown_text("body");
    assert_eq!(
        text.contains("Decoding fell behind"),
        late,
        "{which}: the late mark goes with its period: {text}"
    );
}

// The score must not seem lost, nor a warning stand over an empty list, when the band changes.
// Proves: TC-010-044
#[test]
fn after_a_change_of_band_in_a_contest_an_open_and_a_new_page_show_the_tally_alone() {
    let contest = Box::new(contest_table().into_iter().next());
    let selected_at = Some("2026-12-20T11:00:00Z".into());
    let shack = with_shack(shack_base(), ShackValue::SelectedContest(contest));
    let shack = with_shack(shack, ShackValue::ContestSelectedAt(selected_at));
    let given = ForThePage::default();
    let mut own_station = given.own_station(station_base(A));
    let mut open = Page::open(Opening::new(shack.clone(), station_base(A)));

    let heard = ranked(1, "CQ K1ABC FN42", T0);
    let mut list = ranked_list(T0, vec![heard.clone()]);
    list.period_decoded.decoded_late = true;
    list.tally = Some(ContestTally {
        qsos: 17,
        multipliers: 9,
        points: 34,
        score: 306,
    });
    own_station.item(StationItem::RankedMessage(Box::new(heard)));
    own_station.item(StationItem::RankedList(Box::new(list)));
    given.hand_on(&mut open);
    assert_contest_shown(&mut open, "the open page before the change", 1, true);

    own_station.value(StationValue::Band(Some("40m".into())));
    given.hand_on(&mut open);
    assert_contest_shown(&mut open, "the open page", 0, false);

    let mut new = opened_now(shack, &own_station);
    assert_contest_shown(&mut new, "a page opened now", 0, false);
}
