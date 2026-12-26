//! TC-055-002 'The facts given for each decoded message', verifying CL-055-02.
//!
//! Base run: a CQ of JA1XYZ from PM95 given on the band 20m in FT8; the shack's grid locator is
//! JN47, distanceInMiles off; the shack log holds one QSO with HL1ABC (Republic of Korea: AS,
//! CQ zone 25 as Japan, ITU zone 44 where Japan has 45) on 20m in FT8; so the continent and the
//! CQ zone are worked, the DXCCEntity is not. Which highlight a message has is TC-055-011's.

mod common;

use std::collections::HashSet;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{Continent, HighlightClass};
use wsjt_rust_ranking::{
    DXpeditionAddressee, NotWorkedBeforeFlag as F, RankedList, RankedMessage, SettingsAttribute,
    StationAttribute, WhyText, WorkedBeforeResult,
};

const CQ_JA: &str = "CQ JA1XYZ PM95";

fn base() -> Setup {
    Setup {
        records: vec![rec("HL1ABC", Some("20m"), "20250101", "120000")],
        ..Setup::default()
    }
}

fn base_message() -> DecodedMessage {
    cq("JA1XYZ", Some("PM95"))
}

/// Gives the message and returns the one RankedMessage Band Activity and Rx Frequency got.
fn facts(setup: Setup, message: DecodedMessage) -> RankedMessage {
    let mut bench = Bench::start(setup);
    bench.give(message);
    let direct = bench.direct();
    assert_eq!(direct.len(), 1, "{direct:#?}");
    direct[0].clone()
}

fn flags(r: &RankedMessage) -> HashSet<F> {
    r.flags.iter().copied().collect()
}

fn set(f: &[F]) -> HashSet<F> {
    f.iter().copied().collect()
}

/// The highlight of a CQ of a new DXCCEntity by the shipped highlights.
fn new_dxcc_entity() -> Option<String> {
    background(
        &strategy_highlights(),
        HighlightClass::NotWorkedBeforeDXCCEntity,
    )
}

fn shack() -> (f64, f64) {
    grid_centre(SHACK_GRID)
}

// Proves: TC-055-002-P
#[test]
fn cq_gets_its_dxcc_entity_distances_flags_standing_and_highlight() {
    let mut bench = Bench::start(base());
    let given = bench.give(base_message());
    let direct = bench.direct();
    assert_eq!(
        direct.len(),
        1,
        "one RankedMessage when the message is given"
    );
    let r = &direct[0];
    assert_eq!(r.decoded_message, given);

    let dxcc = r.dxcc_entity.clone().expect("the DXCCEntity");
    assert_eq!(dxcc.shown_name, "Japan");
    assert_eq!(dxcc.continent, Continent::As);
    assert_eq!((dxcc.cq_zone, dxcc.itu_zone), (25, 45));
    assert_eq!(
        dxcc.km,
        Some(round_half_up(km_raw(shack(), position("Japan"))))
    );
    assert_eq!(dxcc.miles, None);

    let grid = r.grid_distance.expect("the distance to the grid locator");
    let to = grid_centre("PM95");
    assert_eq!(grid.km, round_half_up(km_raw(shack(), to)));
    assert_eq!(grid.azimuth_deg, azimuth_deg(shack(), to));
    assert_eq!(grid.miles, None);

    assert_eq!(
        flags(r),
        set(&[
            F::NotWorkedBeforeCallsign,
            F::NotWorkedBeforeCallsignBand,
            F::NotWorkedBeforeGrid,
            F::NotWorkedBeforeGridBand,
            F::NotWorkedBeforeDXCCEntity,
            F::NotWorkedBeforeDXCCEntityBand,
            F::NotWorkedBeforeItuZone,
            F::NotWorkedBeforeItuZoneBand,
        ])
    );
    assert_eq!(r.callsign_standing, Some(WorkedBeforeResult::NotWorked));
    assert_eq!(r.highlight, new_dxcc_entity());
    assert_eq!(
        (r.rank, r.result_kind, r.contest_result),
        (None, None, None)
    );
    assert!(!r.grey);
    assert_eq!(r.why, None);
    assert_eq!(r.dxpedition_addressee, None);

    // The RankedList of the period carries the same facts.
    let list = bench.end_period();
    let l = ranked(&list, CQ_JA);
    assert_eq!(l.dxcc_entity, r.dxcc_entity);
    assert_eq!(l.grid_distance, r.grid_distance);
    assert_eq!(flags(l), flags(r));
    assert_eq!(l.callsign_standing, r.callsign_standing);
    assert_eq!(l.highlight, r.highlight);
}

// Factor: otherStationForm=nonstandardCallsign, gridInMessage=false
// Proves: TC-055-002-P
#[test]
fn nonstandard_callsign_gets_its_facts() {
    let r = facts(base(), nonstandard_cq("JA1XYZ/P"));
    assert_eq!(r.dxcc_entity.map(|d| d.shown_name), Some("Japan".into()));
    assert_eq!(r.grid_distance, None);
    assert_eq!(r.callsign_standing, Some(WorkedBeforeResult::NotWorked));
}

// Factor: otherStationForm=dxpedition, gridInMessage=false
// Proves: TC-055-002-P
#[test]
fn dxpedition_message_gets_two_ranked_messages_with_the_dxpeditions_facts() {
    let mut bench = Bench::start(base());
    bench.give(dxpedition("K1ABC", SHACK_CALL, "KH1/KH7Z", -12));
    let direct = bench.direct();
    assert_eq!(direct.len(), 2, "{direct:#?}");
    let addressees: HashSet<_> = direct.iter().map(|r| r.dxpedition_addressee).collect();
    assert_eq!(
        addressees,
        HashSet::from([
            Some(DXpeditionAddressee::FirstCallsign),
            Some(DXpeditionAddressee::SecondCallsign)
        ])
    );
    for r in &direct {
        assert_eq!(
            r.dxcc_entity.as_ref().map(|d| d.shown_name.as_str()),
            Some("Baker & Howland Islands")
        );
        assert_eq!(r.grid_distance, None);
        assert_eq!(r.callsign_standing, Some(WorkedBeforeResult::NotWorked));
    }
}

// Factor: shackGrid=true, a grid locator of six characters
// Proves: TC-055-002-E
#[test]
fn six_character_shack_grid_measures_from_the_centre_of_its_subsquare() {
    const SHACK_SIX: &str = "JN47PK";
    let from = locator_centre(SHACK_SIX);
    let to = grid_centre("PM95");
    let km = round_half_up(km_raw(from, to));
    assert_ne!(
        km,
        round_half_up(km_raw(shack(), to)),
        "the subsquare's centre gives another distance than the square's"
    );
    let r = facts(
        Setup {
            grid_locator: SHACK_SIX.into(),
            ..base()
        },
        base_message(),
    );
    let grid = r.grid_distance.expect("the distance to the grid locator");
    assert_eq!(grid.km, km);
    assert_eq!(grid.azimuth_deg, azimuth_deg(from, to));
    let dxcc = r.dxcc_entity.expect("the DXCCEntity");
    assert_eq!(
        dxcc.km,
        Some(round_half_up(km_raw(from, position("Japan"))))
    );
}

// Factor: otherStationForm=filledHash
// Proves: TC-055-002-P
#[test]
fn filled_hashed_callsign_gets_its_facts() {
    let m = std_fields(call("K1ABC"), hash_filled("JA1XYZ"), exch_grid("PM95"));
    let r = facts(base(), m);
    assert_eq!(r.dxcc_entity.map(|d| d.shown_name), Some("Japan".into()));
    assert!(r.grid_distance.is_some());
    assert_eq!(r.callsign_standing, Some(WorkedBeforeResult::NotWorked));
}

// Factor: otherStationForm=noOtherStation
// Proves: TC-055-002-N
#[test]
fn message_that_names_no_other_station_gets_none() {
    for m in [free_text("TNX BOB 73 GL"), wspr("K1ABC FN42 37")] {
        let mut bench = Bench::start(base());
        bench.give(m);
        assert!(bench.direct().is_empty());
    }
}

// Factor: bandKnown=false
// Proves: TC-055-002-P
#[test]
fn unknown_band_gives_no_band_flags_and_no_callsign_standing() {
    let r = facts(
        Setup {
            band: None,
            ..base()
        },
        base_message(),
    );
    assert_eq!(
        flags(&r),
        set(&[
            F::NotWorkedBeforeCallsign,
            F::NotWorkedBeforeGrid,
            F::NotWorkedBeforeDXCCEntity,
            F::NotWorkedBeforeItuZone,
        ])
    );
    assert_eq!(r.callsign_standing, None);
}

// Factor: gridInMessage=false
// Proves: TC-055-002-P
#[test]
fn message_without_grid_has_no_grid_distance_and_no_grid_flags() {
    let r = facts(base(), cq("JA1XYZ", None));
    assert_eq!(r.grid_distance, None);
    assert!(r.dxcc_entity.as_ref().is_some_and(|d| d.km.is_some()));
    assert_eq!(
        flags(&r),
        set(&[
            F::NotWorkedBeforeCallsign,
            F::NotWorkedBeforeCallsignBand,
            F::NotWorkedBeforeDXCCEntity,
            F::NotWorkedBeforeDXCCEntityBand,
            F::NotWorkedBeforeItuZone,
            F::NotWorkedBeforeItuZoneBand,
        ])
    );
}

// Factor: dxccEntityKnown=false
// Proves: TC-055-002-P
#[test]
fn station_without_dxcc_entity_has_no_dxcc_facts() {
    let setup = Setup {
        country_file: country_file_without("Japan"),
        ..base()
    };
    let r = facts(setup, base_message());
    assert_eq!(r.dxcc_entity, None);
    assert!(r.grid_distance.is_some());
    assert_eq!(
        flags(&r),
        set(&[
            F::NotWorkedBeforeCallsign,
            F::NotWorkedBeforeCallsignBand,
            F::NotWorkedBeforeGrid,
            F::NotWorkedBeforeGridBand,
        ])
    );
}

// Factor: shackGrid=false
// Proves: TC-055-002-P
#[test]
fn without_the_shacks_grid_no_distance_is_given() {
    let r = facts(
        Setup {
            grid_locator: String::new(),
            ..base()
        },
        base_message(),
    );
    let dxcc = r.dxcc_entity.expect("the DXCCEntity");
    assert_eq!((dxcc.km, dxcc.miles), (None, None));
    assert_eq!(r.grid_distance, None);
}

// Factor: milesOn=true
// Proves: TC-055-002-P
#[test]
fn with_distance_in_miles_both_distances_carry_miles() {
    let r = facts(
        Setup {
            miles: true,
            ..base()
        },
        base_message(),
    );
    let dxcc = r.dxcc_entity.expect("the DXCCEntity");
    let to_entity = km_raw(shack(), position("Japan"));
    assert_eq!(dxcc.km, Some(round_half_up(to_entity)));
    assert_eq!(dxcc.miles, Some(miles(to_entity)));
    let grid = r.grid_distance.expect("the grid distance");
    assert_eq!(
        grid.miles,
        Some(miles(km_raw(shack(), grid_centre("PM95"))))
    );
}

// Factor: trigger=setsChanged
// Proves: TC-055-002-P
#[test]
fn worked_set_change_gives_the_latest_periods_facts_again() {
    let mut bench = Bench::start(base());
    bench.give(base_message());
    bench.end_period();
    bench.log(|l| {
        l.records
            .push(rec("JA2ABC", Some("20m"), "20250102", "120000"));
    });
    let direct = bench.direct();
    assert_eq!(direct.len(), 2, "given again: {direct:#?}");
    let again = &direct[1];
    assert_eq!(again.decoded_message.content, CQ_JA);
    assert_eq!(
        flags(again),
        set(&[
            F::NotWorkedBeforeCallsign,
            F::NotWorkedBeforeCallsignBand,
            F::NotWorkedBeforeGrid,
            F::NotWorkedBeforeGridBand,
        ])
    );
    assert_eq!(
        again.highlight,
        background(&strategy_highlights(), HighlightClass::Cq)
    );
}

// Factor: trigger=setsChanged, messageKept=givenSince
// Proves: TC-055-002-P
#[test]
fn worked_set_change_gives_the_messages_given_since_the_latest_period_again() {
    let mut bench = Bench::start(base());
    bench.give(cq("K1ABC", Some("FN42")));
    bench.end_period();
    bench.give(base_message());
    bench.log(|l| {
        l.records
            .push(rec("JA2ABC", Some("20m"), "20250102", "120000"));
    });
    let direct = bench.direct();
    let mut contents: Vec<&str> = direct[2..]
        .iter()
        .map(|r| r.decoded_message.content.as_str())
        .collect();
    contents.sort();
    assert_eq!(contents, [CQ_JA, "CQ K1ABC FN42"], "both kept ones once");
    let again = direct.iter().rfind(|r| r.decoded_message.content == CQ_JA);
    let again = flags(again.expect("the CQ of JA1XYZ"));
    assert!(!again.contains(&F::NotWorkedBeforeDXCCEntity), "{again:?}");
    assert!(again.contains(&F::NotWorkedBeforeCallsign), "{again:?}");
}

// Factor: trigger=bandChanged, messageKept=givenSince
// Proves: TC-055-002-P
#[test]
fn band_change_gives_a_message_no_period_covers_yet_again() {
    let mut bench = Bench::start(base());
    bench.give(base_message());
    bench.station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    let direct = bench.direct();
    assert_eq!(direct.len(), 2, "given again: {direct:#?}");
    assert!(!flags(&direct[0]).contains(&F::NotWorkedBeforeContinentBand));
    assert!(flags(&direct[1]).contains(&F::NotWorkedBeforeContinentBand));
}

/// Selects, after a period with "CQ ASIA JA1XYZ PM95" and then "CQ DL1ABC JO51", a strategy with
/// other highlights whose CQ words are `next`, the first having `first`. The RankedMessages are given
/// again by themselves and in the RankedList, that to Band Activity alone, with their highlights alone
/// anew; the next evaluation judges by `next`, which also changes the order.
fn assert_other_cq_words_count_from_the_next_evaluation(first: &[&str], next: &[&str]) {
    const OTHER: &str = "#12345a";
    const CQ_ASIA: &str = "CQ ASIA JA1XYZ PM95";
    const CQ_DL: &str = "CQ DL1ABC JO51";
    let words = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let mut setup = base();
    setup.keys.cq_directives.included = words(first);
    let mut other = setup.strategy();
    other.name = "Other".into();
    other.ranking_keys.cq_directives.included = words(next);
    for entry in &mut other.highlights {
        entry.background = OTHER.into();
    }
    setup.other_strategies = vec![other.clone()];

    let messages = || {
        vec![
            cq_word("ASIA", "JA1XYZ", Some("PM95")),
            cq("DL1ABC", Some("JO51")),
        ]
    };
    let contents = |list: &RankedList| -> Vec<String> {
        order(list)
            .into_iter()
            .map(|(content, _)| content)
            .collect()
    };
    // A grey message has no rank and stands after the ranked one; else the first decoded is first.
    let expected_order = |grey: bool| match grey {
        true => [CQ_DL, CQ_ASIA],
        false => [CQ_ASIA, CQ_DL],
    };
    let mut bench = Bench::start(setup);
    let list = bench.period(messages());
    let before = bench.direct();
    let grey = first.is_empty();
    assert_eq!((before[0].grey, before[0].why.is_some()), (grey, grey));
    assert_eq!(ranked(&list, CQ_ASIA).grey, grey);
    assert_eq!(contents(&list), expected_order(grey));

    bench.station(StationAttribute::SelectedStrategy, |s| {
        s.selected_strategy = other
    });
    let anew = |messages: &[RankedMessage]| -> Vec<RankedMessage> {
        let mut messages = messages.to_vec();
        for message in &mut messages {
            message.highlight = Some(OTHER.into());
        }
        messages
    };
    let direct = bench.direct();
    let again = &direct[before.len()..];
    assert_eq!(again.len(), 2, "each once: {again:#?}");
    for expected in anew(&before) {
        assert!(again.contains(&expected), "{expected:#?} in {again:#?}");
    }
    let expected = RankedList {
        ranked_messages: anew(&list.ranked_messages),
        ..list
    };
    assert_eq!(bench.given_to_band_activity_alone(), [expected]);

    let list = bench.period(messages());
    assert_eq!(bench.direct()[4].grey, !grey, "the next message");
    assert_eq!(ranked(&list, CQ_ASIA).grey, !grey);
    assert_eq!(contents(&list), expected_order(!grey));
}

// Factor: trigger=otherStrategyWithOtherCQWords
// Proves: TC-055-002-P
#[test]
fn another_strategy_with_other_highlights_and_cq_words_leaves_the_message_not_grey() {
    assert_other_cq_words_count_from_the_next_evaluation(&["ASIA"], &[]);
}

// Factor: trigger=otherStrategyWithOtherCQWords, the CQ word of the second strategy alone
// Proves: TC-055-002-E
#[test]
fn another_strategy_with_other_highlights_and_cq_words_leaves_the_message_grey_with_its_why() {
    assert_other_cq_words_count_from_the_next_evaluation(&[], &["ASIA"]);
}

// Factor: trigger=bandChanged
// Proves: TC-055-002-P
#[test]
fn band_change_gives_the_latest_periods_facts_again_for_the_new_band() {
    let mut bench = Bench::start(base());
    bench.give(base_message());
    bench.end_period();
    bench.station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    let direct = bench.direct();
    assert_eq!(direct.len(), 2, "given again: {direct:#?}");
    let again = &direct[1];
    assert_eq!(
        again.highlight,
        background(
            &strategy_highlights(),
            HighlightClass::NotWorkedBeforeContinentBand
        )
    );
    assert!(flags(again).contains(&F::NotWorkedBeforeCQZoneBand));
    assert!(!flags(again).contains(&F::NotWorkedBeforeContinent));
    assert_eq!(again.callsign_standing, Some(WorkedBeforeResult::NotWorked));
}

// Factor: callsignStanding=workedOtherBandOrOperatingMode
// Proves: TC-055-002-P
#[test]
fn callsign_worked_on_the_band_in_another_mode() {
    let mut setup = base();
    setup.records.push(
        rec("JA1XYZ", Some("20m"), "20250102", "120000")
            .grid("PM95")
            .ft4(),
    );
    let r = facts(setup, base_message());
    assert_eq!(
        r.callsign_standing,
        Some(WorkedBeforeResult::WorkedOtherBandOrOperatingMode)
    );
    assert_eq!(flags(&r), set(&[]));
}

// Factor: callsignStanding=workedThisBandAndOperatingMode
// Proves: TC-055-002-P
#[test]
fn callsign_worked_on_the_band_in_the_mode() {
    let mut setup = base();
    setup
        .records
        .push(rec("JA1XYZ", Some("20m"), "20250102", "120000").grid("PM95"));
    let r = facts(setup, base_message());
    assert_eq!(
        r.callsign_standing,
        Some(WorkedBeforeResult::WorkedThisBandAndOperatingMode)
    );
    assert_eq!(flags(&r), set(&[]));
}

// Factor: trigger=decodedMessageWhileReceiveNotReady
// Proves: TC-055-002-P
#[test]
fn message_given_while_receive_is_not_ready_gets_its_ranked_message() {
    let setup = Setup {
        receive_ready: false,
        ..base()
    };
    let mut bench = Bench::start(setup);
    let given = bench.give(base_message());
    // direct() asserts that Rx Frequency got the same RankedMessages as Band Activity.
    let direct = bench.direct();
    assert_eq!(direct.len(), 1, "{direct:#?}");
    let r = &direct[0];
    assert_eq!(r.decoded_message, given);
    assert_eq!(
        r.dxcc_entity.as_ref().map(|d| d.shown_name.as_str()),
        Some("Japan")
    );
    assert_eq!(r.callsign_standing, Some(WorkedBeforeResult::NotWorked));
    assert_eq!(r.highlight, new_dxcc_entity());
}

// Factor: a CQ that CL-039-03 leaves to others
// Proves: TC-055-002-E
#[test]
fn cq_left_to_others_is_grey_with_its_why_when_given() {
    let r = facts(base(), cq_word("ASIA", "JA1XYZ", Some("PM95")));
    assert!(r.grey);
    assert_eq!(
        r.why.as_deref(),
        Some(format!("{}ASIA{}EU", WhyText::CQ_PREFIX, WhyText::NOT_FOR).as_str())
    );
    assert_eq!(r.rank, None);
}

// Factor: trigger=setsChanged, two periods
// Proves: TC-055-002-E
#[test]
fn facts_of_an_older_period_stay_as_they_were_given() {
    let mut bench = Bench::start(base());
    bench.give(cq("K1ABC", Some("FN42")));
    bench.end_period();
    bench.give(base_message());
    bench.end_period();
    bench.log(|l| {
        l.records
            .push(rec("JA2ABC", Some("20m"), "20250102", "120000"));
    });
    let contents: Vec<String> = bench
        .direct()
        .iter()
        .map(|r| r.decoded_message.content.clone())
        .collect();
    assert_eq!(contents, vec!["CQ K1ABC FN42", CQ_JA, CQ_JA]);
}

// Factor: shackGrid, milesOn or the shack's callsign changed
// Proves: TC-055-002-N
#[test]
fn change_of_grid_miles_or_callsign_gives_nothing_again_the_next_message_uses_it() {
    let mut bench = Bench::start(base());
    bench.give(base_message());
    bench.end_period();
    bench.settings(SettingsAttribute::GridLocator, |s| {
        s.grid_locator = String::new()
    });
    bench.settings(SettingsAttribute::DisplaySettings, |s| {
        s.display_settings = display_settings(true)
    });
    bench.settings(SettingsAttribute::Callsign, |s| {
        s.callsign = "HB9XYZ".into()
    });
    assert_eq!(bench.direct().len(), 1, "no RankedMessage again");

    bench.give(base_message());
    let direct = bench.direct();
    assert_eq!(direct.len(), 2);
    assert_eq!(
        direct[1].grid_distance, None,
        "the next message uses the new grid locator"
    );
}
