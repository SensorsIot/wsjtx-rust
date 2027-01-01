//! TC-042-001 'Each key found new, worked or confirmed', verifying CL-042-01.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{
    CountryFile, QSOValueCriterion, WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing,
};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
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

/// The CQs of these messages in the order this criterion gives them, after the QSOs of the records.
fn by_criterion(
    criterion: QSOValueCriterion,
    country_file: CountryFile,
    records: &[ShackLogRecord],
    messages: Vec<DecodedMessage>,
) -> Vec<String> {
    let mut setup = Setup::default();
    setup.keys.skip_worked = Some(false);
    setup.keys.worked_before_thing.clear();
    setup.keys.order = vec![criterion];
    setup.country_file = country_file;
    setup.records = records.to_vec();
    let list = Bench::start(setup).period(messages);
    cqs(&list).into_iter().map(String::from).collect()
}

/// A record of a QSO on this band and in this mode.
fn worked_here(callsign: &str) -> ShackLogRecord {
    rec(callsign, Some("20m"), "20250103", "120000")
}

// A station of which the state, the grid locator or the country is not known must not go before the
// others as new: it is preferred for nothing, and its row looks like a right one.
// Proves: TC-042-001
#[test]
fn a_station_whose_state_grid_or_country_is_unknown_is_new_by_no_criterion() {
    use QSOValueCriterion::*;
    let mut in_ma = worked_here("K1AAA").grid("FN42");
    in_ma.state = Some("MA".into());
    for criterion in [NotWorkedBeforeUSState, NotWorkedBeforeUSStateBand] {
        let worked_state = vec![
            cq("K1BBB", Some("FN42")),
            state_sent("K1BBB", "MA"),
            cq("K1CCC", Some("FN42")),
        ];
        let rows = by_criterion(
            criterion,
            country_file(),
            std::slice::from_ref(&in_ma),
            worked_state,
        );
        assert_eq!(rows, ["CQ K1BBB FN42", "CQ K1CCC FN42"], "{criterion:?}");
    }

    let in_jn47 = [worked_here("DL1AAA").grid("JN47")];
    for criterion in [
        NotWorkedBeforeGrid,
        NotWorkedBeforeGridBand,
        NotWorkedBeforeGridField,
        NotWorkedBeforeGridFieldBand,
    ] {
        let no_grid = vec![cq("DL1BBB", Some("JN47")), cq("DL1CCC", None)];
        let rows = by_criterion(criterion, country_file(), &in_jn47, no_grid);
        assert_eq!(rows, ["CQ DL1BBB JN47", "CQ DL1CCC"], "{criterion:?}");
    }

    for criterion in [
        NotWorkedBeforeDXCCEntity,
        NotWorkedBeforeDXCCEntityBand,
        NotWorkedBeforeContinent,
        NotWorkedBeforeContinentBand,
        NotWorkedBeforeCQZone,
        NotWorkedBeforeCQZoneBand,
        NotWorkedBeforeItuZone,
        NotWorkedBeforeItuZoneBand,
    ] {
        let messages = || vec![cq("DL1BBB", None), cq("JA1BBB", None)];
        let rows = by_criterion(criterion, country_file(), &in_jn47, messages());
        assert_eq!(rows, ["CQ JA1BBB", "CQ DL1BBB"], "{criterion:?}: known");
        let no_japan = country_file_without("Japan");
        let rows = by_criterion(criterion, no_japan, &in_jn47, messages());
        assert_eq!(rows, ["CQ DL1BBB", "CQ JA1BBB"], "{criterion:?}: unknown");
    }
}

// The QSO without a grid locator can have been with the square and the field he sends now: to call him
// for a new one can be for nothing.
// Proves: TC-042-001
#[test]
fn a_callsign_logged_without_a_grid_locator_brings_no_new_square_and_no_new_field() {
    use QSOValueCriterion::*;
    for criterion in [
        NotWorkedBeforeGrid,
        NotWorkedBeforeGridBand,
        NotWorkedBeforeGridField,
        NotWorkedBeforeGridFieldBand,
    ] {
        let with = |logged: ShackLogRecord| {
            let records = [worked_here("DL1AAA").grid("JN47"), logged];
            let messages = vec![cq("DL1BBB", Some("JN47")), cq("DL1CCC", Some("JO62"))];
            by_criterion(criterion, country_file(), &records, messages)
        };
        let rows = with(worked_here("DL1CCC"));
        let why = format!("{criterion:?}: his QSO has no grid locator");
        assert_eq!(rows, ["CQ DL1BBB JN47", "CQ DL1CCC JO62"], "{why}");
        let rows = with(worked_here("DL1CCC").grid("JN48"));
        let why = format!("{criterion:?}: his QSO was from elsewhere");
        assert_eq!(rows, ["CQ DL1CCC JO62", "CQ DL1BBB JN47"], "{why}");
    }
}

// An FT8 QSO is logged without a state: unless it counts for the state known of the callsign, a
// station worked today goes first again as a new state. And Western Australia, "WA" in the log too,
// must not hide Washington from the operator.
// Proves: TC-042-001
#[test]
fn a_qso_without_a_state_counts_for_the_one_known_of_the_callsign_and_wa_of_australia_for_none() {
    use QSOValueCriterion::*;
    let of_state = |mut record: ShackLogRecord, state: &str| {
        record.state = Some(state.into());
        record
    };
    let records = [
        of_state(worked_here("K5AAA"), "TX"),
        // His state is known from a QSO on another band; on this one he was worked without it.
        of_state(rec("K1AAA", Some("40m"), "20240103", "120000"), "MA"),
        worked_here("K1AAA"),
        of_state(worked_here("VK6AAA"), "WA"),
    ];
    for criterion in [NotWorkedBeforeUSState, NotWorkedBeforeUSStateBand] {
        let messages = vec![
            cq("K5BBB", None),
            state_sent("K5BBB", "TX"),
            cq("K1AAA", None),
            cq("K1CCC", None),
            state_sent("K1CCC", "MA"),
            cq("K7CCC", None),
            state_sent("K7CCC", "WA"),
        ];
        let rows = by_criterion(criterion, country_file(), &records, messages);
        assert_eq!(
            rows,
            ["CQ K7CCC", "CQ K5BBB", "CQ K1AAA", "CQ K1CCC"],
            "{criterion:?}: Washington alone is new"
        );
    }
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
