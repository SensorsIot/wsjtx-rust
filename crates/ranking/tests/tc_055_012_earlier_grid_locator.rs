//! TC-055-012 'A grid locator sent earlier places the station for the mark and changes nothing in
//! ranking', verifying CL-055-02.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{QSOValueCriterion, RankingKeys};
use wsjt_rust_ranking::{RankedList, RankedMessage, StationAttribute};

/// A message by which this station ends a QSO with another one.
fn ends_qso(from: &str, word: &str) -> DecodedMessage {
    std_fields(call("DL5XX"), call(from), exch_roger(word))
}

/// Ranking by new grid squares and by distance, where the end of a QSO counts as a CQ: a square that
/// leaked into ranking would change the order here.
fn by_grid_and_distance() -> Setup {
    Setup {
        keys: RankingKeys {
            treat73_as_cq: Some(true),
            order: vec![
                QSOValueCriterion::NotWorkedBeforeGrid,
                QSOValueCriterion::Distance,
            ],
            ..strategy_keys()
        },
        ..Setup::default()
    }
}

/// What ranking gives for a period in which most stations send no grid locator, after an earlier one
/// in which they called CQ with a grid locator or, else, without one. Between the two the operator
/// changes the band, which begins a new source.
fn later_period(with_locators: bool) -> (RankedList, Vec<RankedMessage>) {
    let mut bench = Bench::start(by_grid_and_distance());
    let sent = |locator| with_locators.then_some(locator);
    bench.period(vec![
        cq("K1ABC", sent("FN31")),
        cq("K2DEF", sent("FN20")),
        cq("K3GHI", sent("EM10")),
        ends_qso("W9XYZ", "RR73"),
    ]);
    // K1ABC sends another one: the last one counts.
    bench.period(vec![cq("K1ABC", sent("FN42"))]);
    bench.station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    bench.new_source();
    bench.out.borrow_mut().band_activity_messages.clear();
    let list = bench.period(vec![
        ends_qso("K1ABC", "RR73"),
        cq("K2DEF", None),
        ends_qso("K3GHI", "73"),
        ends_qso("W9XYZ", "RR73"),
        cq("K1ABC/P", None),
        cq("DL1ABC", Some("JO51")),
        cq("JA1XYZ", Some("PM95")),
    ]);
    let alone = bench.out.borrow().band_activity_messages.clone();
    (list, alone)
}

/// Each message with the grid square it was given.
fn squares(messages: &[RankedMessage]) -> Vec<(&str, Option<&str>)> {
    let mut squares: Vec<_> = messages
        .iter()
        .map(|m| (m.decoded_message.content.as_str(), m.grid_square.as_deref()))
        .collect();
    squares.sort_unstable();
    squares
}

/// The messages without their grid squares: everything Auto and the operator go by.
fn all_else(messages: &[RankedMessage]) -> Vec<RankedMessage> {
    let without = |m: &RankedMessage| RankedMessage {
        grid_square: None,
        ..m.clone()
    };
    messages.iter().map(without).collect()
}

/// A station that ends its QSO with RR73 is still marked by the square it sent before. That square must
/// change nothing else, or Auto calls another station than the one the operator's strategy chooses.
// Proves: TC-055-012
#[test]
fn a_locator_sent_earlier_gives_the_square_alone_and_leaves_facts_rank_and_order() {
    let (list, alone) = later_period(true);
    let (list_without, alone_without) = later_period(false);

    let expected = [
        ("CQ DL1ABC JO51", Some("JO51")),
        ("CQ JA1XYZ PM95", Some("PM95")),
        ("CQ K1ABC/P", None),
        ("CQ K2DEF", Some("FN20")),
        ("DL5XX K1ABC RR73", Some("FN42")),
        ("DL5XX K3GHI 73", Some("EM10")),
        ("DL5XX W9XYZ RR73", None),
    ];
    for (given, messages) in [("alone", &alone), ("in the list", &list.ranked_messages)] {
        assert_eq!(
            squares(messages),
            expected,
            "{given}: the square of the message, else the last one the same callsign sent; RR73 is none, \
             and K1ABC/P is another station than K1ABC"
        );
    }

    let ranked_first = &list_without.ranked_messages[0].decoded_message.content;
    assert!(
        ranked_first.ends_with("PM95") || ranked_first.ends_with("JO51"),
        "a new square ranks first, so that a leak would show: {ranked_first}"
    );
    for messages in [&list.ranked_messages, &alone] {
        for m in messages.iter().filter(|m| {
            let content = &m.decoded_message.content;
            !content.ends_with("JO51") && !content.ends_with("PM95")
        }) {
            assert_eq!(
                m.grid_distance, None,
                "no distance to a square not in the message: {m:#?}"
            );
        }
    }
    assert_eq!(
        all_else(&list.ranked_messages),
        all_else(&list_without.ranked_messages),
        "a locator sent earlier must leave the facts, the ranks and the order as they are without it, or \
         Auto calls another station"
    );
    assert_eq!(
        all_else(&alone),
        all_else(&alone_without),
        "a locator sent earlier must leave what the row shows as it is without it"
    );
}
