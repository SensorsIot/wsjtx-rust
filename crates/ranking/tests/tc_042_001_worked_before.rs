//! TC-042-001 'Each key WorkedBefore or not, by scope and basis', verifying CL-042-01.

mod common;

use common::*;
use wsjt_rust_ranking::settings::{WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing};
use wsjt_rust_ranking::{RankedMessage, RankingResultKind, WhyText};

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

fn rank(setup: Setup, message: wsjt_rust_ranking::band_picture::DecodedMessage) -> RankedMessage {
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

// A country still awaiting confirmation must remain a choice for an operator seeking
// confirmation.
// Proves: TC-042-001
#[test]
fn dxcc_entity_worked_on_the_band_but_not_confirmed_is_not_worked_before() {
    assert_not_worked_before(&rank(base(), cq("JA3DEF", Some("PM96"))));
}

// An operator seeking an unworked country must not be offered one already worked without
// confirmation.
// Proves: TC-042-001
#[test]
fn by_the_basis_not_worked_a_worked_dxcc_entity_is_worked_before() {
    let mut setup = base();
    setup.keys.worked_before_basis = Some(WorkedBeforeBasis::NotWorked);
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// A confirmation on another band must count toward an award that accepts any band.
// Proves: TC-042-001
#[test]
fn in_scope_ever_a_confirmed_qso_on_another_band_counts() {
    let mut setup = base();
    setup.keys.worked_before_scope = Some(WorkedBeforeScope::Ever);
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// An FT4 confirmation must leave a country available to an operator seeking it in FT8.
// Proves: TC-042-001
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

// A confirmation for another station in the same country must leave the requested callsign
// available.
// Proves: TC-042-001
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

// A confirmed subsquare must prevent the operator from chasing its four-character square again.
// Proves: TC-042-001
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

// A different callsign with the same confirmed prefix brings no new prefix to the operator.
// Proves: TC-042-001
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

// An unknown country must not be offered as a new country.
// Proves: TC-042-001
#[test]
fn no_dxcc_entity_claims_not_worked_before_of_no_dxcc_key() {
    let mut setup = base();
    setup.country_file = country_file_without("Japan");
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// An unknown band gives the operator no evidence that a country is new on this band.
// Proves: TC-042-001
#[test]
fn unknown_band_claims_nothing_in_scope_this_band() {
    let mut setup = base();
    setup.band = None;
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// A station sending no grid locator must not be offered as a new square.
// Proves: TC-042-001
#[test]
fn message_without_grid_claims_no_grid_key() {
    let setup = with_thing(WorkedBeforeThing::GridKey);
    assert_worked_before(&rank(setup, cq("JA3DEF", None)));
}

// A missing locator in the log makes a claim of a new square for that callsign unsafe.
// Proves: TC-042-001
#[test]
fn record_with_the_station_without_grid_claims_no_grid_key() {
    let mut setup = with_thing(WorkedBeforeThing::GridKey);
    setup
        .records
        .push(rec("JA3DEF", Some("40m"), "20250103", "120000"));
    assert_worked_before(&rank(setup, cq("JA3DEF", Some("PM96"))));
}

// The operator must still be offered a new ITU zone when the continent and CQ zone are already
// confirmed.
// Proves: TC-042-001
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
