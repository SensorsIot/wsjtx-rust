//! TC-055-011 'The highlight by its list, its selection and its occasion', verifying CL-055-07.
//!
//! Base run: a CQ of JA1XYZ from PM95 given on the band 20m under an operating strategy with the
//! shipped highlights; the shack log holds HL1ABC (AS, CQ zone 25 as Japan) and JD1ABC (AS, ITU
//! zone 45 as Japan) on 20m, so the continent and the zones are worked on the band and the
//! DXCCEntity is not.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{Contest, HighlightClass as H, HighlightEntry, MultiplierRule};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_ranking::{RankedMessage, SettingsAttribute, StationAttribute};

const CQ_JA: &str = "CQ JA1XYZ PM95";
/// Backgrounds no list ships; values of the test.
const OTHER: &str = "#123456";
const ANOTHER: &str = "#654321";

/// The continent and the zones of Japan worked on the band, the DXCCEntity not.
fn records() -> Vec<ShackLogRecord> {
    vec![
        rec("HL1ABC", Some("20m"), "20250101", "120000"),
        rec("JD1ABC", Some("20m"), "20250101", "130000"),
    ]
}

fn base() -> Setup {
    Setup {
        records: records(),
        ..Setup::default()
    }
}

/// The base run with these changes of the strategy's highlights.
fn with_highlights(change: impl FnOnce(&mut Vec<HighlightEntry>)) -> Setup {
    let mut setup = base();
    change(&mut setup.highlights);
    setup
}

/// The base run under the test contest, whose count holds DL1ABC from JO51 on 20m.
fn under_contest(change: impl FnOnce(&mut Contest)) -> Setup {
    let mut selected = contest(&["20m", "40m"]);
    change(&mut selected);
    let mut setup = base();
    // Every background of the strategy is another than the contest's.
    for entry in &mut setup.highlights {
        entry.background = OTHER.into();
    }
    setup.contest = Some(selected);
    setup.records.push(
        rec("DL1ABC", Some("20m"), T0_DATE, "111000")
            .grid("JO51")
            .in_contest(),
    );
    setup
}

fn base_message() -> DecodedMessage {
    cq("JA1XYZ", Some("PM95"))
}

/// The RankedMessages given by themselves for this message.
fn given(setup: Setup, message: DecodedMessage) -> Vec<RankedMessage> {
    let mut bench = Bench::start(setup);
    bench.give(message);
    bench.direct()
}

/// The highlight of the one RankedMessage given for this message.
fn highlight(setup: Setup, message: DecodedMessage) -> Option<String> {
    let direct = given(setup, message);
    assert_eq!(direct.len(), 1, "{direct:#?}");
    direct[0].highlight.clone()
}

fn strategys(class: H) -> Option<String> {
    background(&strategy_highlights(), class)
}

fn contests(class: H) -> Option<String> {
    background(&contest_highlights(), class)
}

/// The base run's bench after two periods, of K1ABC and of the two messages of the latest.
fn after_two_periods(setup: Setup) -> Bench {
    let mut bench = Bench::start(setup);
    bench.period(vec![cq("K1ABC", Some("FN42"))]);
    bench.period(vec![base_message(), cq("DL1ABC", Some("JO51"))]);
    assert_eq!(bench.direct().len(), 3);
    bench
}

/// After `change` both messages of the latest period are given again, each once, with these
/// highlights and otherwise as before, the older one is not, and no RankedList comes.
fn assert_given_again(mut bench: Bench, highlights: [&str; 2], change: impl FnOnce(&mut Bench)) {
    let (before, lists) = (bench.direct(), bench.lists().len());
    change(&mut bench);
    let direct = bench.direct();
    let again = &direct[before.len()..];
    assert_eq!(again.len(), 2, "each of the latest period once: {again:#?}");
    for (was, highlight) in before[1..].iter().zip(highlights) {
        let expected = RankedMessage {
            highlight: Some(highlight.into()),
            ..was.clone()
        };
        assert!(again.contains(&expected), "{expected:#?} in {again:#?}");
    }
    assert_eq!(bench.lists().len(), lists, "no RankedList");
}

// ---------------------------------------------------------------------------------------------
// whatApplies

// Proves: TC-055-011-P
#[test]
fn cq_of_a_new_dxcc_entity_has_its_background() {
    let mut bench = Bench::start(base());
    bench.give(base_message());
    let expected = strategys(H::NotWorkedBeforeDXCCEntity);
    assert_eq!(bench.direct()[0].highlight, expected);
    let list = bench.end_period();
    assert_eq!(ranked(&list, CQ_JA).highlight, expected);
}

// Factor: whatApplies=toOwnCallsign
// Proves: TC-055-011-P
#[test]
fn message_to_the_shacks_callsign_has_the_first_classs_background() {
    let message = std_msg(SHACK_CALL, "JA1XYZ", exch_grid("PM95"));
    assert_eq!(highlight(base(), message), strategys(H::ToOwnCallsign));
}

// Factor: whatApplies=dxpeditionToOwnCallsign
// Proves: TC-055-011-P
#[test]
fn dxpedition_message_to_the_shacks_callsign_has_it_for_both_ranked_messages() {
    // The run is the shack's callsign as the second; the first is the rule's other side.
    for message in [
        dxpedition("K1ABC", SHACK_CALL, "KH1/KH7Z", -12),
        dxpedition(SHACK_CALL, "K1ABC", "KH1/KH7Z", -12),
    ] {
        let direct = given(base(), message);
        assert_eq!(direct.len(), 2, "{direct:#?}");
        for r in &direct {
            assert_eq!(r.highlight, strategys(H::ToOwnCallsign), "{r:#?}");
        }
    }
}

// Factor: whatApplies=toOwnCallsignFromUnresolvedHash
// Proves: TC-055-011-N
#[test]
fn message_to_the_shacks_callsign_from_an_unresolved_hash_has_no_highlight() {
    let message = std_fields(call(SHACK_CALL), hash_unresolved(), exch_report(-10));
    let content = message.content.clone();
    let mut bench = Bench::start(base());
    let list = bench.period(vec![message]);
    assert_eq!(ranked(&list, &content).highlight, None);
    assert!(bench.direct().is_empty());
}

// Factor: whatApplies=namesOwnCallsign
// Proves: TC-055-011-P
#[test]
fn message_that_names_the_shacks_callsign_elsewhere_has_the_second_classs_background() {
    let message = std_msg("JA1XYZ", SHACK_CALL, exch_grid(SHACK_GRID));
    assert_eq!(highlight(base(), message), strategys(H::NamesOwnCallsign));
}

// Factor: whatApplies=newItuZone, highlightsList=shippedOffSwitchedOn
// Proves: TC-055-011-P
#[test]
fn class_that_ships_off_decides_once_it_is_on() {
    // JA8 stands in an ITU zone of its own, not worked; the DXCCEntity is, on the band. The
    // callsign and the grid are new too, whose classes ship off.
    let setup = |on: bool| {
        let mut setup = with_highlights(|h| entry_of(h, H::NotWorkedBeforeItuZone).on = on);
        let mut own_zone = entry("JA8", entity("Japan"));
        own_zone.itu_zone = Some(46);
        setup.country_file.entries.push(own_zone);
        setup
            .records
            .push(rec("JA2ABC", Some("20m"), "20250102", "120000"));
        setup
    };
    let message = || cq("JA8XYZ", Some("PM95"));
    assert_eq!(
        highlight(setup(true), message()),
        strategys(H::NotWorkedBeforeItuZone)
    );
    assert_eq!(highlight(setup(false), message()), strategys(H::Cq));
}

// Factor: whatApplies=cqWithoutFlag
// Proves: TC-055-011-P
#[test]
fn cq_without_a_flag_has_the_background_of_cq() {
    let mut setup = base();
    setup
        .records
        .push(rec("JA1XYZ", Some("20m"), "20250102", "120000").grid("PM95"));
    let direct = given(setup, base_message());
    assert!(direct[0].flags.is_empty(), "{direct:#?}");
    assert_eq!(direct[0].highlight, strategys(H::Cq));
}

// Factor: whatApplies=newMultiplier, selectionKind=contestSelected
// Proves: TC-055-011-P
#[test]
fn cq_that_brings_a_new_multiplier_has_its_background() {
    let direct = given(under_contest(|_| {}), base_message());
    assert_eq!(direct[0].highlight, contests(H::NewMultiplier));
    assert_eq!(direct[0].contest_result, None, "no contest facts");
}

// Factor: whatApplies=newMultiplier, a message that is no CQ
// Proves: TC-055-011-N
#[test]
fn new_multiplier_that_is_no_cq_has_not_its_background() {
    let message = std_msg("W1AW", "JA1XYZ", exch_grid("PM95"));
    assert_eq!(highlight(under_contest(|_| {}), message), None);
}

// Factor: whatApplies=duplicateQSO, selectionKind=contestSelected
// Proves: TC-055-011-N
#[test]
fn new_multiplier_does_not_apply_to_a_duplicate_qso() {
    let mut setup = under_contest(|_| {});
    setup.records.push(
        rec("JA1XYZ", Some("20m"), T0_DATE, "112000")
            .grid("PM95")
            .in_contest(),
    );
    assert_eq!(highlight(setup, base_message()), contests(H::Cq));
}

// Factor: whatApplies=greyCQ, selectionKind=contestSelected
// Proves: TC-055-011-N
#[test]
fn grey_cq_has_the_first_class_that_applies_and_not_new_multiplier() {
    let message = cq_word("ASIA", "JA1XYZ", Some("PM95"));
    let direct = given(under_contest(|_| {}), message);
    assert!(direct[0].grey, "{direct:#?}");
    assert_eq!(
        direct[0].highlight,
        contests(H::NotWorkedBeforeDXCCEntity),
        "its field is not counted, and it has no ContestRankingResult"
    );
}

// Factor: whatApplies=otherMessage
// Proves: TC-055-011-N
#[test]
fn other_message_has_no_highlight() {
    let message = std_msg("K1ABC", "JA1XYZ", exch_grid("PM95"));
    assert_eq!(highlight(base(), message), None);

    let direct = given(base(), dxpedition("K1ABC", "JA1XYZ", "KH1/KH7Z", -12));
    assert_eq!(direct.len(), 2, "{direct:#?}");
    assert!(direct.iter().all(|r| r.highlight.is_none()), "{direct:#?}");
}

// ---------------------------------------------------------------------------------------------
// highlightsList

// Factor: highlightsList=firstOff
// Proves: TC-055-011-P
#[test]
fn with_the_first_class_off_the_next_one_that_is_on_decides() {
    let setup = with_highlights(|h| entry_of(h, H::NotWorkedBeforeDXCCEntity).on = false);
    assert_eq!(
        highlight(setup, base_message()),
        strategys(H::NotWorkedBeforeDXCCEntityBand)
    );
}

// Factor: highlightsList=laterMovedBefore
// Proves: TC-055-011-P
#[test]
fn later_class_moved_before_the_first_decides() {
    let setup = with_highlights(|h| {
        let cq = h.iter().position(|e| e.highlight_class == H::Cq);
        let cq = h.remove(cq.expect("cq"));
        h.insert(0, cq);
    });
    assert_eq!(highlight(setup, base_message()), strategys(H::Cq));
}

// Factor: highlightsList=otherBackground
// Proves: TC-055-011-P
#[test]
fn background_given_to_the_class_is_the_highlight() {
    let setup = with_highlights(|h| {
        entry_of(h, H::NotWorkedBeforeDXCCEntity).background = OTHER.into();
    });
    assert_eq!(highlight(setup, base_message()).as_deref(), Some(OTHER));
}

// Factor: highlightsList=everyClassOff
// Proves: TC-055-011-N
#[test]
fn with_every_class_off_there_is_no_highlight() {
    let setup = with_highlights(|h| h.iter_mut().for_each(|e| e.on = false));
    assert_eq!(highlight(setup, base_message()), None);
}

// ---------------------------------------------------------------------------------------------
// selectionKind

// Factor: selectionKind=contestSelected
// Proves: TC-055-011-P
#[test]
fn under_a_contest_its_highlights_count_not_the_strategys() {
    // Without a Multiplier the classes of the base run alone apply.
    let setup = under_contest(|c| {
        c.multiplier_rule = MultiplierRule::NoMultiplier;
        entry_of(&mut c.highlights, H::NotWorkedBeforeDXCCEntity).background = ANOTHER.into();
    });
    assert_eq!(highlight(setup, base_message()).as_deref(), Some(ANOTHER));
}

// ---------------------------------------------------------------------------------------------
// occasion

// Factor: occasion=highlightsEdited
// Proves: TC-055-011-P
#[test]
fn edited_highlights_give_the_latest_period_again() {
    let bench = after_two_periods(base());
    let new_continent = background(&strategy_highlights(), H::NotWorkedBeforeContinent);
    assert_given_again(
        bench,
        [OTHER, &new_continent.expect("a background")],
        |bench| {
            bench.settings(SettingsAttribute::OperatingStrategies, |s| {
                let list = &mut s.operating_strategies[0].highlights;
                entry_of(list, H::NotWorkedBeforeDXCCEntity).background = OTHER.into();
            })
        },
    );
}

// Factor: occasion=highlightsEdited, selectionKind=contestSelected
// Proves: TC-055-011-E
#[test]
fn edited_highlights_of_the_contest_give_the_latest_period_again() {
    let setup = under_contest(|c| c.multiplier_rule = MultiplierRule::NoMultiplier);
    let new_continent = contests(H::NotWorkedBeforeContinent);
    // DL1ABC is worked: no flag of DXCCEntity, continent or zone, so its background is cq's.
    let cq = contests(H::Cq);
    assert_ne!(cq, new_continent);
    assert_given_again(
        after_two_periods(setup),
        [ANOTHER, &cq.expect("a background")],
        |bench| {
            bench.settings(SettingsAttribute::Contests, |s| {
                let list = &mut s.contests[0].highlights;
                entry_of(list, H::NotWorkedBeforeDXCCEntity).background = ANOTHER.into();
            })
        },
    );
}

// Factor: occasion=otherStrategySelected
// Proves: TC-055-011-P
#[test]
fn another_strategy_with_other_highlights_gives_the_latest_period_again() {
    let mut other = strategy("Other", strategy_keys(), base().sound);
    entry_of(&mut other.highlights, H::NotWorkedBeforeDXCCEntity).background = OTHER.into();
    entry_of(&mut other.highlights, H::NotWorkedBeforeContinent).background = ANOTHER.into();
    let setup = Setup {
        other_strategies: vec![other.clone()],
        ..base()
    };
    assert_given_again(after_two_periods(setup), [OTHER, ANOTHER], |bench| {
        bench.station(StationAttribute::SelectedStrategy, |s| {
            s.selected_strategy = other
        })
    });
}

// Factor: occasion=editedBeforePeriodDecoded
// Proves: TC-055-011-E
#[test]
fn message_no_period_covers_yet_is_given_again_after_an_edit() {
    let mut bench = Bench::start(base());
    bench.give(base_message());
    bench.settings(SettingsAttribute::OperatingStrategies, |s| {
        let list = &mut s.operating_strategies[0].highlights;
        entry_of(list, H::NotWorkedBeforeDXCCEntity).background = OTHER.into();
    });
    let direct = bench.direct();
    assert_eq!(direct.len(), 2, "{direct:#?}");
    let expected = RankedMessage {
        highlight: Some(OTHER.into()),
        ..direct[0].clone()
    };
    assert_eq!(direct[1], expected);
    assert!(bench.lists().is_empty(), "no RankedList");
}

// Factor: occasion=otherKeyEdited
// Proves: TC-055-011-N
#[test]
fn edit_that_leaves_the_selections_highlights_gives_nothing_again() {
    let mut bench = after_two_periods(base());
    let lists = bench.lists().len();
    bench.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0].ranking_keys.minimum_snr_db = Some(-5);
    });
    assert_eq!(bench.direct().len(), 3, "another key");

    // The highlights of a strategy that is not selected.
    bench.settings(SettingsAttribute::OperatingStrategies, |s| {
        let mut other = strategy("Other", strategy_keys(), None);
        entry_of(&mut other.highlights, H::Cq).background = OTHER.into();
        s.operating_strategies.push(other);
    });
    assert_eq!(bench.direct().len(), 3, "another strategy");
    assert_eq!(bench.lists().len(), lists);
}

// Factor: occasion=highlightsEdited, the strategy's while a contest is selected
// Proves: TC-055-011-N
#[test]
fn edited_highlights_of_the_strategy_give_nothing_again_under_a_contest() {
    let mut bench = after_two_periods(under_contest(|_| {}));
    bench.settings(SettingsAttribute::OperatingStrategies, |s| {
        entry_of(&mut s.operating_strategies[0].highlights, H::Cq).background = ANOTHER.into();
    });
    assert_eq!(bench.direct().len(), 3);
}

// Factor: occasion=highlightsEdited, after ranking dropped its messages
// Proves: TC-055-011-N
#[test]
fn edit_after_a_new_source_gives_nothing_again() {
    let mut bench = after_two_periods(base());
    bench.new_source();
    bench.settings(SettingsAttribute::OperatingStrategies, |s| {
        let list = &mut s.operating_strategies[0].highlights;
        list.iter_mut().for_each(|e| e.background = OTHER.into());
    });
    assert_eq!(bench.direct().len(), 3);
}
