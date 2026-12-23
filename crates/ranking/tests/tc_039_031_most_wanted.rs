//! TC-039-031 'The Most Wanted rank of a DXCCEntity by its ADIF number', verifying CL-039-10.
//!
//! Base run: the strategy orders by mostWanted; the settings give a MostWantedList on which
//! Japan (ADIF 339) has rank 7; a weaker CQ of Japan and a stronger one of Germany.

mod common;

use common::*;
use wsjt_rust_ranking::settings::QSOValueCriterion;
use wsjt_rust_ranking::{RankedList, SettingsAttribute, WhyText};

fn mark(rank: u32) -> String {
    format!("{}{rank}", WhyText::MOST_WANTED_MARK)
}

fn base() -> Setup {
    let mut setup = Setup::default();
    setup.keys.order = vec![QSOValueCriterion::MostWanted];
    setup.most_wanted = Some(most_wanted(&[(7, 339)]));
    setup
}

fn messages() -> Vec<wsjt_rust_ranking::band_picture::DecodedMessage> {
    vec![
        cq("DL1ABC", Some("JO51")).snr(-5),
        cq("JA1XYZ", Some("PM95")).snr(-15),
    ]
}

fn contents(list: &RankedList) -> Vec<String> {
    list.ranked_messages
        .iter()
        .map(|r| r.decoded_message.content.clone())
        .collect()
}

fn why(list: &RankedList, content: &str) -> String {
    ranked(list, content).why.clone().unwrap_or_default()
}

fn assert_no_mark(list: &RankedList) {
    for r in &list.ranked_messages {
        assert!(
            !r.why
                .clone()
                .unwrap_or_default()
                .contains(WhyText::MOST_WANTED_MARK),
            "{r:#?}"
        );
    }
}

// Proves: TC-039-031-P
#[test]
fn dxcc_entity_on_the_list_has_its_most_wanted_rank() {
    let mut bench = Bench::start(base());
    let list = bench.period(messages());
    assert_eq!(contents(&list), vec!["CQ JA1XYZ PM95", "CQ DL1ABC JO51"]);
    assert!(why(&list, "CQ JA1XYZ PM95").ends_with(&mark(7)));
    assert!(!why(&list, "CQ DL1ABC JO51").contains(WhyText::MOST_WANTED_MARK));
}

// Factor: listGiven=false, listedEntity=notRanked
// Proves: TC-039-031-P
#[test]
fn without_a_list_no_dxcc_entity_has_a_most_wanted_rank() {
    let mut setup = base();
    setup.most_wanted = None;
    let mut bench = Bench::start(setup);
    let list = bench.period(messages());
    assert_eq!(contents(&list), vec!["CQ DL1ABC JO51", "CQ JA1XYZ PM95"]);
    assert_no_mark(&list);
}

// Factor: listedEntity=notRanked
// Proves: TC-039-031-P
#[test]
fn dxcc_entity_whose_number_no_row_carries_has_none() {
    let mut setup = base();
    setup.most_wanted = Some(most_wanted(&[(7, 999)]));
    let mut bench = Bench::start(setup);
    let list = bench.period(messages());
    assert_eq!(contents(&list), vec!["CQ DL1ABC JO51", "CQ JA1XYZ PM95"]);
    assert_no_mark(&list);
}

// Factor: listedEntity=a DXCCEntity without an ADIF number
// Proves: TC-039-031-E
#[test]
fn dxcc_entity_without_a_number_has_none() {
    let mut bench = Bench::start(Setup {
        most_wanted: Some(most_wanted(&[(9, 339)])),
        ..base()
    });
    let list = bench.period(vec![
        cq("4U1VIC", None).snr(-5),
        cq("JA1XYZ", Some("PM95")).snr(-15),
    ]);
    assert_eq!(contents(&list), vec!["CQ JA1XYZ PM95", "CQ 4U1VIC"]);
    assert!(!why(&list, "CQ 4U1VIC").contains(WhyText::MOST_WANTED_MARK));
}

// Factor: mostWantedListChanged=true
// Proves: TC-039-031-P
#[test]
fn changed_list_is_in_use_from_the_moment_the_settings_give_it() {
    let mut bench = Bench::start(base());
    bench.period(messages());
    bench.settings(SettingsAttribute::MostWantedListInUse, |s| {
        s.most_wanted_list_in_use = Some(most_wanted(&[(2, 230)]));
    });
    let list = bench.period(messages());
    assert_eq!(contents(&list), vec!["CQ DL1ABC JO51", "CQ JA1XYZ PM95"]);
    assert!(why(&list, "CQ DL1ABC JO51").ends_with(&mark(2)));
    assert!(!why(&list, "CQ JA1XYZ PM95").contains(WhyText::MOST_WANTED_MARK));
}

// Factor: listedEntity=both on the list
// Proves: TC-039-031-E
#[test]
fn lower_most_wanted_rank_comes_first() {
    let mut setup = base();
    setup.most_wanted = Some(most_wanted(&[(7, 339), (2, 230)]));
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![
        cq("DL1ABC", Some("JO51")).snr(-15),
        cq("JA1XYZ", Some("PM95")).snr(-5),
    ]);
    assert_eq!(contents(&list), vec!["CQ DL1ABC JO51", "CQ JA1XYZ PM95"]);
}
