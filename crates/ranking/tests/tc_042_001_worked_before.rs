//! TC-042-001 'Each key WorkedBefore or not, by scope and basis', verifying CL-042-01.
//!
//! What ranking judges is seen in the filter line notNew of CL-097-02: a CQ whose WorkedBefore
//! thing is not WorkedBefore passes as a candidate; one that is WorkedBefore is notNew.
//!
//! Base run: the strategy asks for the DXCCEntity not WorkedBefore on this band by the basis
//! notConfirmed. The shack log holds a confirmed QSO with another Japanese station on 40m
//! (JA2ABC, PM95) and a QSO not confirmed with a third on 20m in FT8 (JA4GHI, PM97); the CQ is
//! of JA3DEF from PM96 on 20m.

mod common;

use common::*;
use wstx_ranking::settings::{WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing};
use wstx_ranking::{RankedMessage, RankingResultKind, WhyText};

fn base() -> Setup {
    let mut setup = Setup::default();
    setup.keys.worked_before_thing = vec![WorkedBeforeThing::Dxcc];
    setup.keys.worked_before_scope = Some(WorkedBeforeScope::ThisBand);
    setup.keys.worked_before_basis = Some(WorkedBeforeBasis::NotConfirmed);
    setup.records = vec![
        rec("JA2ABC", Some("40m"), "20250101", "120000")
            .grid("PM95")
            .confirmed(),
        rec("JA4GHI", Some("20m"), "20250102", "120000").grid("PM97"),
    ];
    setup
}

fn rank(setup: Setup, message: wstx_ranking::band_picture::DecodedMessage) -> RankedMessage {
    let mut bench = Bench::start(setup);
    let content = message.content.clone();
    let list = bench.period(vec![message]);
    ranked(&list, &content).clone()
}

fn assert_not_worked_before(r: &RankedMessage) {
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate));
}

fn assert_worked_before(r: &RankedMessage) {
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(r.why.as_deref(), Some(WhyText::NOT_NEW), "{r:#?}");
}

fn with_thing(thing: WorkedBeforeThing) -> Setup {
    let mut setup = base();
    setup.keys.worked_before_thing = vec![thing];
    setup
}

// Proves: TC-042-001-P
#[test]
fn dxcc_entity_worked_on_the_band_but_not_confirmed_is_not_worked_before() {
    assert_not_worked_before(&rank(base(), cq("JA3DEF", Some("PM96"))));
}

// Factor: means=notWorked
// Proves: TC-042-001-P
#[test]
fn by_the_basis_not_worked_a_worked_dxcc_entity_is_worked_before() {
    let mut setup = base();
    setup.keys.worked_before_basis = Some(WorkedBeforeBasis::NotWorked);
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: per=ever
// Proves: TC-042-001-P
#[test]
fn in_scope_ever_a_confirmed_qso_on_another_band_counts() {
    let mut setup = base();
    setup.keys.worked_before_scope = Some(WorkedBeforeScope::Ever);
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: per=bandOperatingMode
// Proves: TC-042-001-P
#[test]
fn in_scope_band_operating_mode_only_that_band_in_that_mode_counts() {
    let mut setup = base();
    setup.keys.worked_before_scope = Some(WorkedBeforeScope::BandOperatingMode);
    assert_not_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));

    // A confirmed QSO on this band in FT4 does not count in FT8.
    let mut setup = base();
    setup.keys.worked_before_scope = Some(WorkedBeforeScope::BandOperatingMode);
    setup.records.push(
        rec("JA5XYZ", Some("20m"), "20250103", "120000")
            .ft4()
            .confirmed(),
    );
    assert_not_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: thingChecked=callsignChecked
// Proves: TC-042-001-P
#[test]
fn callsign_key_is_the_stations_own_callsign() {
    let setup = with_thing(WorkedBeforeThing::CallsignKey);
    assert_not_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));

    let mut setup = with_thing(WorkedBeforeThing::CallsignKey);
    setup.records.push(
        rec("JA3DEF", Some("20m"), "20250103", "120000")
            .ft4()
            .confirmed(),
    );
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: thingChecked=gridChecked
// Proves: TC-042-001-P
#[test]
fn grid_key_is_the_first_four_characters_of_the_messages_grid_locator() {
    let setup = with_thing(WorkedBeforeThing::GridKey);
    assert_not_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));

    let mut setup = with_thing(WorkedBeforeThing::GridKey);
    setup.records.push(
        rec("W1AW", Some("20m"), "20250103", "120000")
            .grid("PM96aa")
            .confirmed(),
    );
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: thingChecked=prefixChecked
// Proves: TC-042-001-P
#[test]
fn prefix_key_is_the_prefix_of_the_stations_callsign() {
    let setup = with_thing(WorkedBeforeThing::Prefix);
    assert_not_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));

    let mut setup = with_thing(WorkedBeforeThing::Prefix);
    setup
        .records
        .push(rec("JA3XYZ", Some("20m"), "20250103", "120000").confirmed());
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: missing=noDXCCEntity
// Proves: TC-042-001-N
#[test]
fn no_dxcc_entity_claims_not_worked_before_of_no_dxcc_key() {
    let mut setup = base();
    setup.country_file = country_file_without("Japan");
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: missing=noBand
// Proves: TC-042-001-N
#[test]
fn unknown_band_claims_nothing_in_scope_this_band() {
    let mut setup = base();
    setup.band = None;
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: missing=noWorkedSet
// Proves: TC-042-001-N
#[test]
fn without_a_worked_set_nothing_is_claimed() {
    let mut setup = base();
    setup.log_ready = false;
    let r = rank(setup, cq("JA3DEF", Some("PM96")));
    assert_eq!(r.rank, None);
    assert_eq!(r.why.as_deref(), Some(WhyText::LOG_UNREADABLE));
}

// Factor: thingChecked=gridChecked, missing=noGrid
// Proves: TC-042-001-N
#[test]
fn message_without_grid_claims_no_grid_key() {
    let setup = with_thing(WorkedBeforeThing::GridKey);
    assert_worked_before(&rank(setup, cq("JA3DEF", None)));
}

// Factor: thingChecked=gridChecked, missing=gridlessOtherStation
// Proves: TC-042-001-N
#[test]
fn record_with_the_station_without_grid_claims_no_grid_key() {
    let mut setup = with_thing(WorkedBeforeThing::GridKey);
    setup
        .records
        .push(rec("JA3DEF", Some("40m"), "20250103", "120000"));
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// Factor: thingChecked=cqZone, ituZone, continent
// Proves: TC-042-001-P
#[test]
fn zone_and_continent_keys_come_from_the_dxcc_entity() {
    // Korea: continent AS and CQ zone 25 as Japan, ITU zone 44 where Japan has 45.
    let rows = [
        (WorkedBeforeThing::Continent, true),
        (WorkedBeforeThing::CqZone, true),
        (WorkedBeforeThing::ItuZone, false),
    ];
    for (thing, worked) in rows {
        let mut setup = with_thing(thing);
        setup.records = vec![rec("HL1ABC", Some("20m"), "20250103", "120000").confirmed()];
        let r = rank(setup, cq("JA3DEF", Some("PM96")));
        if worked {
            assert_worked_before(&r);
        } else {
            assert_not_worked_before(&r);
        }
    }
}
