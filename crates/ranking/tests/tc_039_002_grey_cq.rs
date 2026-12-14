//! TC-039-002 'Directed CQs and the station's continent', verifying CL-039-03.
//!
//! Base run: a CQ without CQ directive of K1ABC (NA) while the station's continent, from the
//! shack's callsign HB9BLA, is EU.

mod common;

use common::*;
use wstx_ranking::band_picture::DecodedMessage;
use wstx_ranking::qso::Activity;
use wstx_ranking::{RankedMessage, RankingResultKind, SettingsAttribute, WhyText};

fn rank(setup: Setup, message: DecodedMessage) -> RankedMessage {
    let mut bench = Bench::start(setup);
    let content = message.content.clone();
    let list = bench.period(vec![message]);
    ranked(&list, &content).clone()
}

fn grey_why(directive: &str, continent: &str) -> String {
    format!(
        "{}{directive}{}{continent}",
        WhyText::CQ_PREFIX,
        WhyText::NOT_FOR
    )
}

fn assert_for_the_station(r: &RankedMessage) {
    assert!(!r.grey, "{r:#?}");
    assert_eq!(r.rank, Some(0), "{r:#?}");
}

fn assert_grey(r: &RankedMessage, why: &str) {
    assert!(r.grey, "{r:#?}");
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(r.why.as_deref(), Some(why), "{r:#?}");
}

/// The station's continent unknown: no setting, a callsign without DXCCEntity, no grid.
fn unknown_continent() -> Setup {
    Setup {
        callsign: "ZZ9ZZ".into(),
        grid_locator: String::new(),
        ..Setup::default()
    }
}

// Proves: TC-039-002-P
#[test]
fn cq_without_directive_is_for_the_station() {
    assert_for_the_station(&rank(Setup::default(), cq("K1ABC", Some("FN42"))));
}

// Factor: cqDirectiveCarried=dx
// Proves: TC-039-002-P
#[test]
fn cq_dx_from_another_continent_is_for_the_station() {
    assert_for_the_station(&rank(
        Setup::default(),
        cq_word("DX", "K1ABC", Some("FN42")),
    ));
}

// Factor: cqDirectiveCarried=shackWord
// Proves: TC-039-002-P
#[test]
fn cq_with_a_shack_cq_word_is_for_the_station() {
    let setup = Setup {
        cq_words: vec!["POTA".into()],
        ..Setup::default()
    };
    assert_for_the_station(&rank(setup, cq_word("POTA", "K1ABC", Some("FN42"))));
}

// Factor: cqDirectiveCarried=rankingKeysWord
// Proves: TC-039-002-P
#[test]
fn cq_with_an_included_word_of_the_strategy_is_for_the_station() {
    let mut setup = Setup::default();
    setup.keys.cq_directives.included = vec!["SOTA".into()];
    assert_for_the_station(&rank(setup, cq_word("SOTA", "K1ABC", Some("FN42"))));
}

// Factor: cqDirectiveCarried=contestWordUnderContest
// Proves: TC-039-002-P
#[test]
fn under_a_contest_its_cq_word_is_for_the_station_whatever_the_continents() {
    for setup in [Setup::default(), unknown_continent()] {
        let setup = Setup {
            contest: Some(contest(&["20m"])),
            ..setup
        };
        let r = rank(setup, cq_word("TEST", "DL1ABC", Some("JO51")));
        assert!(!r.grey, "{r:#?}");
        assert_eq!(r.rank, Some(0), "{r:#?}");
    }
}

// Factor: cqDirectiveCarried=otherWord
// Proves: TC-039-002-P
#[test]
fn cq_with_any_other_word_leaves_the_station_out() {
    let r = rank(Setup::default(), cq_word("ASIA", "K1ABC", Some("FN42")));
    assert_grey(&r, &grey_why("ASIA", "EU"));
    assert_eq!(r.result_kind, None);
}

// Factor: stationContinent=continentUnknown, otherStationContinent=notDiffering
// Proves: TC-039-002-P
#[test]
fn cq_without_directive_is_for_the_station_with_its_continent_unknown() {
    assert_for_the_station(&rank(unknown_continent(), cq("DL1ABC", Some("JO51"))));
}

// Factor: otherStationContinent=notDiffering
// Proves: TC-039-002-P
#[test]
fn cq_without_directive_from_the_same_continent_is_for_the_station() {
    assert_for_the_station(&rank(Setup::default(), cq("DL1ABC", Some("JO51"))));
}

// Factor: cqDirectiveCarried=dx, otherStationContinent=notDiffering
// Proves: TC-039-002-E
#[test]
fn cq_dx_from_the_same_continent_or_none_leaves_the_station_out() {
    for callsign in ["DL1ABC", "ZZ1ABC"] {
        let r = rank(Setup::default(), cq_word("DX", callsign, None));
        assert_grey(&r, &grey_why("DX", "EU"));
    }
}

// Factor: cqDirectiveCarried=dx, stationContinent=continentUnknown,
// otherStationContinent=notDiffering
// Proves: TC-039-002-E
#[test]
fn cq_dx_while_the_stations_continent_is_unknown_names_this_station() {
    let r = rank(unknown_continent(), cq_word("DX", "K1ABC", Some("FN42")));
    assert_grey(&r, &grey_why("DX", WhyText::THIS_STATION));
}

// Factor: cqDirectiveCarried=a contest's word under an operating strategy
// Proves: TC-039-002-N
#[test]
fn under_a_strategy_a_contests_word_and_the_special_activity_add_no_cq_word() {
    // A contest held by the settings but not selected.
    let setup = Setup {
        activity: Activity::FieldDay,
        ..Setup::default()
    };
    let mut bench = Bench::start(setup);
    bench.settings(SettingsAttribute::Contests, |s| {
        s.contests = vec![contest(&["20m"])]
    });
    let list = bench.period(vec![
        cq_word("TEST", "K1ABC", Some("FN42")),
        cq_word("FD", "W1AW", Some("FN31")),
    ]);
    assert_grey(ranked(&list, "CQ TEST K1ABC FN42"), &grey_why("TEST", "EU"));
    assert_grey(ranked(&list, "CQ FD W1AW FN31"), &grey_why("FD", "EU"));
}

// Factor: cqDirectiveCarried=otherWord, under a contest
// Proves: TC-039-002-E
#[test]
fn grey_under_every_selection() {
    let setup = Setup {
        contest: Some(contest(&["20m"])),
        ..Setup::default()
    };
    let r = rank(setup, cq_word("ASIA", "K1ABC", Some("FN42")));
    assert_grey(&r, &grey_why("ASIA", "EU"));
}

// Factor: a message that is no CQ
// Proves: TC-039-002-N
#[test]
fn message_that_is_no_cq_is_never_grey() {
    let mut setup = Setup::default();
    setup.keys.calling_stations_first = true;
    let r = rank(setup, std_msg(SHACK_CALL, "DL1ABC", exch_report(-10)));
    assert!(!r.grey);
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
}
