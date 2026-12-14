//! TC-055-002 'The facts given for each decoded message', verifying CL-055-02.
//!
//! Base run: a CQ of JA1XYZ from PM95 given on the band 20m in FT8; the shack's grid locator is
//! JN47, distanceInMiles off; the shack log holds one QSO with HL1ABC (Republic of Korea: AS,
//! CQ zone 25 as Japan, ITU zone 44 where Japan has 45) on 20m in FT8; so the continent and the
//! CQ zone are worked, the DXCCEntity is not: the row's colour is dxcc.

mod common;

use std::collections::HashSet;

use common::*;
use wstx_ranking::band_picture::DecodedMessage;
use wstx_ranking::settings::Continent;
use wstx_ranking::{
    DXpeditionAddressee, Highlight, NotWorkedBeforeFlag as F, RankedMessage, SettingsAttribute,
    StationAttribute, WhyText, WorkedBeforeAttribute, WorkedBeforeResult,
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

fn shack() -> (f64, f64) {
    grid_centre(SHACK_GRID)
}

// Proves: TC-055-002-P
#[test]
fn cq_gets_its_dxcc_entity_distances_flags_standing_and_colour() {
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
    assert_eq!(r.highlight, Some(Highlight::Dxcc));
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
    assert_eq!(r.highlight, Some(Highlight::Dxcc));
}

// Factor: otherStationForm=dxpedition, rowColour=namesShack, gridInMessage=false
// Proves: TC-055-002-P
#[test]
fn dxpedition_message_gets_two_ranked_messages_both_my_call() {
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
        assert_eq!(r.highlight, Some(Highlight::MyCall), "{r:#?}");
        assert_eq!(
            r.dxcc_entity.as_ref().map(|d| d.shown_name.as_str()),
            Some("Baker & Howland Islands")
        );
        assert_eq!(r.grid_distance, None);
        assert_eq!(r.callsign_standing, Some(WorkedBeforeResult::NotWorked));
    }
}

// Factor: otherStationForm=dxpedition, rowColour=otherMessage, gridInMessage=false
// Proves: TC-055-002-P
#[test]
fn dxpedition_message_to_two_other_stations_has_no_colour() {
    let mut bench = Bench::start(base());
    bench.give(dxpedition("K1ABC", "JA1XYZ", "KH1/KH7Z", -12));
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
        assert_eq!(r.highlight, None, "{r:#?}");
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

// Factor: otherStationForm=filledHash, rowColour=otherMessage
// Proves: TC-055-002-P
#[test]
fn filled_hashed_callsign_gets_its_facts() {
    let m = std_fields(call("K1ABC"), hash_filled("JA1XYZ"), exch_grid("PM95"));
    let r = facts(base(), m);
    assert_eq!(r.dxcc_entity.map(|d| d.shown_name), Some("Japan".into()));
    assert!(r.grid_distance.is_some());
    assert_eq!(r.callsign_standing, Some(WorkedBeforeResult::NotWorked));
    assert_eq!(r.highlight, None);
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
    assert_eq!(r.highlight, Some(Highlight::Dxcc));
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

// Factor: dxccEntityKnown=false, rowColour=cqNoFlag
// Proves: TC-055-002-P
#[test]
fn station_without_dxcc_entity_has_no_dxcc_facts_and_no_new_colour() {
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
    assert_eq!(r.highlight, Some(Highlight::Cq));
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
    bench.log(WorkedBeforeAttribute::Records, |l| {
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
    assert_eq!(again.highlight, Some(Highlight::Cq));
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
    assert_eq!(again.highlight, Some(Highlight::ContinentBand));
    assert!(flags(again).contains(&F::NotWorkedBeforeCQZoneBand));
    assert!(!flags(again).contains(&F::NotWorkedBeforeContinent));
    assert_eq!(again.callsign_standing, Some(WorkedBeforeResult::NotWorked));
}

// Factor: workedSetMade=false, rowColour=cqNoFlag
// Proves: TC-055-002-P
#[test]
fn without_a_worked_set_no_flag_and_no_callsign_standing() {
    let r = facts(
        Setup {
            log_ready: false,
            ..base()
        },
        base_message(),
    );
    assert!(r.flags.is_empty());
    assert_eq!(r.callsign_standing, None);
    assert_eq!(r.highlight, Some(Highlight::Cq));
    assert!(r.dxcc_entity.is_some() && r.grid_distance.is_some());
}

// Factor: callsignStanding=workedOtherBandOrOperatingMode, rowColour=cqNoFlag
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
    assert_eq!(r.highlight, Some(Highlight::Cq));
}

// Factor: callsignStanding=workedThisBandAndOperatingMode, rowColour=cqNoFlag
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
    assert_eq!(r.highlight, Some(Highlight::Cq));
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
    assert_eq!(r.highlight, Some(Highlight::Dxcc));
}

// Factor: rowColour=toShack
// Proves: TC-055-002-P
#[test]
fn message_whose_first_callsign_is_the_shacks_is_my_call() {
    let r = facts(base(), std_msg(SHACK_CALL, "JA1XYZ", exch_grid("PM95")));
    assert_eq!(r.highlight, Some(Highlight::MyCall));

    let mut bench = Bench::start(base());
    bench.give(dxpedition(SHACK_CALL, "K1ABC", "KH1/KH7Z", -12));
    let direct = bench.direct();
    assert_eq!(direct.len(), 2);
    assert!(
        direct
            .iter()
            .all(|r| r.highlight == Some(Highlight::MyCall)),
        "{direct:#?}"
    );
}

// Factor: rowColour=namesShack
// Proves: TC-055-002-P
#[test]
fn message_naming_the_shacks_callsign_elsewhere_is_tx() {
    let r = facts(base(), std_msg("JA1XYZ", SHACK_CALL, exch_grid(SHACK_GRID)));
    assert_eq!(r.highlight, Some(Highlight::Tx));
}

// Factor: rowColour=cqNewContinent
// Proves: TC-055-002-P
#[test]
fn cq_of_a_continent_never_worked_is_continent() {
    let r = facts(
        Setup {
            records: vec![],
            ..base()
        },
        base_message(),
    );
    assert_eq!(r.highlight, Some(Highlight::Continent));
}

// Factor: rowColour=cqNoFlag
// Proves: TC-055-002-P
#[test]
fn cq_without_any_of_the_six_flags_is_cq() {
    let setup = Setup {
        records: vec![rec("JA2ABC", Some("20m"), "20250101", "120000")],
        ..base()
    };
    let r = facts(setup, base_message());
    assert_eq!(r.highlight, Some(Highlight::Cq));
}

// Factor: rowColour=otherMessage
// Proves: TC-055-002-P
#[test]
fn other_message_has_no_colour_but_its_facts() {
    let r = facts(base(), std_msg("K1ABC", "JA1XYZ", exch_grid("PM95")));
    assert_eq!(r.highlight, None);
    assert!(r.dxcc_entity.is_some() && r.grid_distance.is_some());
    assert_eq!(r.callsign_standing, Some(WorkedBeforeResult::NotWorked));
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
    bench.log(WorkedBeforeAttribute::Records, |l| {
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
