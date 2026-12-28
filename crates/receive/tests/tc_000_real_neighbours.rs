//! The share of Receive in TC-000-001 (a QSO carried on). Receive runs with the real BandPicture,
//! Ranking, ShackTime and Settings (shack/mod.rs), from the slice audio to what the parts that are
//! not built are given. Those parts and their steps are missing, so no test here proves its case as
//! a whole.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs and the part of it a test
//! shows; "from the requirement" marks what the case does not list.

mod common;
mod shack;

use common::signal::*;
use common::*;
use shack::{Given, Shack};
use wsjt_rust_ranking::RankedList;
use wsjt_rust_receive::OperatingMode::Ft8;

fn contents(list: &RankedList) -> Vec<String> {
    let messages = list.ranked_messages.iter();
    messages
        .map(|m| m.decoded_message.content.clone())
        .collect()
}

// ---------------------------------------------------------------------------------------------
// TC-000-001.

// Factor: base run, from the audio to the messages the QSO counts and the list the operator
// chooses from
// Proves: TC-000-001-P
#[test]
fn stations_heard_in_two_periods_reach_the_qso_and_the_ranked_list_of_their_period() {
    let (first, second) = (cqs(3), vec![cq(3), cq(4)]);
    let mut s = Shack::start(false);
    s.b.feed(&period(Ft8, &first, 1));
    s.b.feed(&period(Ft8, &second, 2));

    let mut given = s.parts.given_to_ranking().into_iter();
    assert_eq!(given.next(), Some(Given::RankingNewSource));
    let (mut numbers, mut ends) = (Vec::new(), Vec::new());
    for item in given {
        match item {
            Given::RankingMessage(m) => numbers.push(m.message_number),
            Given::RankingPeriodDecoded(p) => {
                ends.push((p.period_start_ms, p.first_number, p.next_number));
                assert_eq!(p.next_number, numbers.len() as u32, "after its messages");
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(numbers, [0, 1, 2, 3, 4]);
    assert_eq!(ends, [(T0, 0, 3), (T0 + 15_000, 3, 5)]);

    let decoded = s.parts.decoded_messages();
    let to_qso: Vec<_> = s
        .parts
        .given()
        .into_iter()
        .filter_map(|g| match g {
            Given::Qso(m) => Some(m),
            _ => None,
        })
        .collect();
    assert_eq!(to_qso, decoded);

    let lists = s.parts.ranked_lists();
    let listed: Vec<Vec<String>> = lists.iter().map(|l| sorted(contents(l))).collect();
    assert_eq!(listed, [said(&first), said(&second)]);
}
