//! TC-039-030 'A decoded message ranked only on the operating strategy's bands and through
//! every filter line', verifying CL-097-02.
//!
//! Base run: a CQ of K1ABC (United States) on 20m in FT8 under a strategy that treats an RR73 or
//! 73 as a CQ, asks for the callsign and the DXCCEntity not WorkedBefore on this band by the
//! basis notConfirmed (its list names the callsign first, against the order of
//! WorkedBeforeThingNames), takes every region and only the US state CT; the state comes from
//! the worked set (a record of 2020 that names CT, outside the strategy's window of 2026);
//! neither the callsign nor the DXCCEntity is worked in the window; no Most Wanted list. The
//! strategy's minimumSnrDb equals the SNR of every decoded message of the fixtures; its
//! skipWorked is on.

mod common;

use common::*;
use wsjt_rust_ranking::settings::{
    Continent, DXCCEntityEntry, DXCCEntityEntryKind, OperatingMode, OperatingStrategyBands,
    RegionKind, WindowKind, WorkedBeforeScope, WorkedBeforeThing, WorkedSince,
};
use wsjt_rust_ranking::{RankedMessage, RankingResultKind, WhyText};

const CQ_K1ABC: &str = "CQ K1ABC FN42";

/// The base strategy's workedBeforeThing, in its list's order.
const BASE_THINGS: [WorkedBeforeThing; 2] =
    [WorkedBeforeThing::CallsignKey, WorkedBeforeThing::Dxcc];

/// The SNR of every decoded message of the fixtures (common::decoded), and the base strategy's
/// minimumSnrDb: the base run is at the minimum.
fn fixture_snr_db() -> i32 {
    cq("K1ABC", Some("FN42")).snr_db
}

fn base() -> Setup {
    let mut setup = Setup::default();
    setup.keys.minimum_snr_db = Some(fixture_snr_db());
    setup.keys.worked_before_thing = BASE_THINGS.to_vec();
    setup.keys.worked_since = Some(WorkedSince {
        kind: WindowKind::FromTo,
        first_date: Some("2026-01-01".into()),
        last_date: Some("2026-12-31".into()),
    });
    setup.keys.treat73_as_cq = Some(true);
    setup.keys.states.included = vec!["CT".into()];
    setup.records = vec![rec("K1ABC", Some("40m"), "20200101", "120000").state("CT")];
    setup
}

/// A record of 2026, inside the strategy's window.
fn in_window(callsign: &str, band: &str) -> wsjt_rust_ranking::shack_log::ShackLogRecord {
    rec(callsign, Some(band), T0_DATE, "100000")
}

/// Ranks the message alone in one period and returns its RankedMessage.
fn rank_alone(
    setup: Setup,
    message: wsjt_rust_ranking::band_picture::DecodedMessage,
) -> RankedMessage {
    let mut bench = Bench::start(setup);
    let content = message.content.clone();
    let list = bench.period(vec![message]);
    ranked(&list, &content).clone()
}

fn why(r: &RankedMessage) -> &str {
    r.why.as_deref().unwrap_or("<no why>")
}

fn joined(a: &str, b: &str) -> String {
    format!("{a}{}{b}", WhyText::JOINER)
}

fn assert_candidate(r: &RankedMessage) {
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate), "{r:#?}");
    assert!(r.why.as_deref().is_some_and(|w| !w.is_empty()), "{r:#?}");
}

fn assert_halted(r: &RankedMessage, expected_why: &str) {
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(why(r), expected_why, "{r:#?}");
}

fn dxcc_entry(kind: DXCCEntityEntryKind, value: &str, bands: Option<&[&str]>) -> DXCCEntityEntry {
    DXCCEntityEntry {
        kind,
        value: value.into(),
        bands: bands.map(|b| OperatingStrategyBands {
            bands: b.iter().map(|s| s.to_string()).collect(),
        }),
    }
}

// Proves: TC-039-030-P
#[test]
fn cq_passing_every_line_is_a_ranked_candidate_naming_its_new_things_in_their_order() {
    let message = cq("K1ABC", Some("FN42"));
    assert_eq!(
        Some(message.snr_db),
        base().keys.minimum_snr_db,
        "at the minimum"
    );
    let r = rank_alone(base(), message);
    assert_candidate(&r);
    assert!(!r.grey);
    // "new DXCC, call on 20m": the names in the order of WorkedBeforeThingNames, not in the
    // order of the strategy's list.
    let expected = format!("{}{ON_TEXT}20m", new_things(&BASE_THINGS));
    assert_eq!(why(&r), expected, "{r:#?}");
}

// Factor: workedStanding=the DXCCEntity worked and confirmed on 20m, the callsign not
// Proves: TC-039-030-P
#[test]
fn candidates_why_names_only_the_things_not_worked_before() {
    let mut setup = base();
    setup.records.push(in_window("W1AW", "20m").confirmed());
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_candidate(&r);
    assert_eq!(
        why(&r),
        format!(
            "{}{ON_TEXT}20m",
            new_things(&[WorkedBeforeThing::CallsignKey])
        ),
        "{r:#?}"
    );
}

// Factor: rankedMessage=callsOwnCallsign
// Proves: TC-039-030-P
#[test]
fn station_that_calls_the_station_is_ranked_while_callers_come_first() {
    let r = rank_alone(base(), std_msg(SHACK_CALL, "K1ABC", exch_report(-10)));
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    assert_eq!(why(&r), WhyText::CALLS_OWN_CALLSIGN_TEXT, "{r:#?}");
}

/// The base run with an unlogged QSO with this station kept (keptCallsigns).
fn kept(callsign: &str) -> Setup {
    Setup {
        kept_callsigns: vec![callsign.into()],
        ..base()
    }
}

/// The kept station's sign-off to the shack's callsign is ranked as a station that calls it.
fn assert_kept_calls(word: &str) {
    let r = rank_alone(
        kept("K1ABC"),
        std_msg(SHACK_CALL, "K1ABC", exch_roger(word)),
    );
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    assert_eq!(why(&r), WhyText::CALLS_OWN_CALLSIGN_TEXT, "{r:#?}");
}

// Factor: rankedMessage=rr73OfKept
// Proves: TC-039-030-P
#[test]
fn rr73_of_a_station_whose_unlogged_qso_is_kept_calls_the_station() {
    assert_kept_calls("RR73");
}

// Factor: rankedMessage=signoffOfKept
// Proves: TC-039-030-P
#[test]
fn a_73_of_a_station_whose_unlogged_qso_is_kept_calls_the_station() {
    assert_kept_calls("73");
}

// Factor: rankedMessage=rr73OfNotKept
// Proves: TC-039-030-N
#[test]
fn rr73_of_a_station_not_kept_does_not_call_the_station_while_another_is_kept() {
    let r = rank_alone(
        kept("W1AW"),
        std_msg(SHACK_CALL, "K1ABC", exch_roger("RR73")),
    );
    assert_halted(&r, WhyText::NOT_CQ);
}

// Factor: rankedMessage=dxpeditionRr73OfKept
// Proves: TC-039-030-N
#[test]
fn rr73_in_a_dxpedition_message_of_a_kept_station_does_not_call_the_station() {
    let message = dxpedition(SHACK_CALL, "W1AW", "K1ABC", fixture_snr_db());
    let mut bench = Bench::start(kept("K1ABC"));
    let list = bench.period(vec![message]);
    assert!(!list.ranked_messages.is_empty());
    for r in &list.ranked_messages {
        assert_halted(r, WhyText::NOT_CQ);
    }
}

// Factor: rankedMessage=an RR73 or 73 to another callsign
// Proves: TC-039-030-E
#[test]
fn with_treat73_as_cq_a_signoff_to_another_callsign_passes_the_cq_line() {
    for word in ["RR73", "73"] {
        let r = rank_alone(base(), std_msg("W1AW", "K1ABC", exch_roger(word)));
        assert_candidate(&r);
    }
    // An RRR is no RR73 or 73; an RR73 to the shack's callsign is no call and no CQ.
    for m in [
        std_msg("W1AW", "K1ABC", exch_roger("RRR")),
        std_msg(SHACK_CALL, "K1ABC", exch_roger("RR73")),
    ] {
        let r = rank_alone(base(), m);
        assert_halted(&r, WhyText::NOT_CQ);
    }
}

// Factor: signoffAsCQ=notAsCQ, rankedMessage=an RR73 to another callsign
// Proves: TC-039-030-P
#[test]
fn without_treat73_as_cq_a_signoff_to_another_callsign_is_not_a_cq() {
    let mut setup = base();
    setup.keys.treat73_as_cq = Some(false);
    let r = rank_alone(setup, std_msg("W1AW", "K1ABC", exch_roger("RR73")));
    assert_halted(&r, WhyText::NOT_CQ);
}

// Factor: signoffAsCQ=notAsCQ
// Proves: TC-039-030-P
#[test]
fn without_treat73_as_cq_a_cq_stays_a_candidate() {
    let mut setup = base();
    setup.keys.treat73_as_cq = Some(false);
    assert_candidate(&rank_alone(setup, cq("K1ABC", Some("FN42"))));
}

// Factor: per=ever
// Proves: TC-039-030-P
#[test]
fn candidates_why_in_scope_ever_names_no_band() {
    let mut setup = base();
    setup.keys.worked_before_scope = Some(WorkedBeforeScope::Ever);
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_candidate(&r);
    assert_eq!(why(&r), new_things(&BASE_THINGS), "{r:#?}");
}

// Factor: per=bandOperatingMode
// Proves: TC-039-030-P
#[test]
fn candidates_why_in_scope_band_operating_mode_also_names_the_operating_mode() {
    for mode in [OperatingMode::Ft8, OperatingMode::Ft4] {
        let mut setup = base();
        setup.keys.worked_before_scope = Some(WorkedBeforeScope::BandOperatingMode);
        setup.mode = mode;
        let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
        assert_candidate(&r);
        let expected = format!(
            "{}{ON_TEXT}20m {}",
            new_things(&BASE_THINGS),
            operating_mode_name(mode)
        );
        assert_eq!(why(&r), expected, "{mode:?}: {r:#?}");
    }
}

// Factor: workedBeforeThingEmpty=true
// Proves: TC-039-030-P
#[test]
fn with_no_worked_before_thing_the_candidates_why_is_empty() {
    let mut setup = base();
    setup.keys.worked_before_thing.clear();
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate));
    assert_eq!(r.why.as_deref(), Some(""), "{r:#?}");
}

// Factor: regionKind=dx
// Proves: TC-039-030-P
#[test]
fn region_dx_passes_a_station_of_another_continent() {
    let mut setup = base();
    setup.keys.region = Some(RegionKind::Dx);
    assert_candidate(&rank_alone(setup, cq("K1ABC", Some("FN42"))));
}

// Factor: regionKind=selected
// Proves: TC-039-030-P
#[test]
fn region_selected_passes_a_station_of_a_listed_continent() {
    let mut setup = base();
    setup.keys.region = Some(RegionKind::Selected);
    setup.keys.region_continents = vec![Continent::Na];
    assert_candidate(&rank_alone(setup, cq("K1ABC", Some("FN42"))));
}

// Factor: regionKind=dx or selected, failing
// Proves: TC-039-030-N
#[test]
fn region_fails_by_its_kind() {
    let rows: [(RegionKind, Vec<Continent>, &str); 4] = [
        (RegionKind::Dx, vec![], "DL1ABC"), // both EU
        (RegionKind::Dx, vec![], "ZZ1ABC"), // no DXCCEntity: continent unknown
        (RegionKind::Selected, vec![Continent::As], "K1ABC"),
        (RegionKind::Selected, vec![Continent::Na], "ZZ1ABC"),
    ];
    for (kind, continents, callsign) in rows {
        let mut setup = base();
        setup.keys.region = Some(kind);
        setup.keys.region_continents = continents;
        let r = rank_alone(setup, cq(callsign, None));
        assert_halted(&r, WhyText::REGION_TEXT);
    }
}

// Factor: regionKind=dx, station's continent unknown
// Proves: TC-039-030-E
#[test]
fn region_dx_fails_while_the_stations_continent_is_unknown() {
    let mut setup = base();
    setup.keys.region = Some(RegionKind::Dx);
    setup.callsign = "ZZ9ZZ".into();
    setup.grid_locator = String::new();
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_halted(&r, WhyText::REGION_TEXT);
}

// Factor: stateFrom=fromQSOExchange
// Proves: TC-039-030-P
#[test]
fn state_in_an_rtty_roundup_exchange_of_this_evaluation_comes_before_the_worked_set() {
    let mut bench = Bench::start(base());
    let list = bench.period(vec![
        rtty_roundup("W1AW", "K1ABC", "NY"),
        cq("K1ABC", Some("FN42")),
    ]);
    assert_halted(ranked(&list, CQ_K1ABC), WhyText::STATE_LIST);
}

// Factor: stateFrom=fromQSOExchange, two RTTY Roundup messages
// Proves: TC-039-030-E
#[test]
fn state_of_the_last_rtty_roundup_message_by_message_number_counts() {
    let mut bench = Bench::start(base());
    let list = bench.period(vec![
        rtty_roundup("W1AW", "K1ABC", "NY"),
        rtty_roundup("W2XYZ", "K1ABC", "CT"),
        cq("K1ABC", Some("FN42")),
    ]);
    assert_candidate(ranked(&list, CQ_K1ABC));
}

// Factor: stateFrom=fromQSOExchange of an earlier period
// Proves: TC-039-030-E
#[test]
fn state_sent_in_an_earlier_period_counts_only_through_the_worked_set() {
    let mut bench = Bench::start(base());
    bench.period(vec![rtty_roundup("W1AW", "K1ABC", "NY")]);
    let list = bench.period(vec![cq("K1ABC", Some("FN42"))]);
    assert_candidate(ranked(&list, CQ_K1ABC));
}

// Factor: workedStanding=workedOtherBandOrOperatingMode
// Proves: TC-039-030-P
#[test]
fn callsign_worked_only_on_another_band_stays_a_candidate() {
    let mut setup = base();
    setup.records.push(in_window("K1ABC", "40m"));
    assert_candidate(&rank_alone(setup, cq("K1ABC", Some("FN42"))));
}

// Factor: workedStanding=workedThisBandAndOperatingMode
// Proves: TC-039-030-P
#[test]
fn callsign_worked_on_this_band_in_this_operating_mode_is_worked() {
    let mut setup = base();
    assert_eq!(setup.keys.skip_worked, Some(true), "workedSkip=skipped");
    setup.records.push(in_window("K1ABC", "20m"));
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_halted(&r, WhyText::WORKED);
}

// Factor: workedSkip=notSkipped, workedStanding=workedThisBandAndOperatingMode
// Proves: TC-039-030-P
#[test]
fn with_skip_worked_off_a_station_worked_on_this_band_in_this_operating_mode_has_a_rank() {
    // The record is not confirmed: by the basis notConfirmed the callsign and the DXCCEntity
    // stay new, so only the worked line could halt it.
    let mut setup = base();
    setup.keys.skip_worked = Some(false);
    setup.records.push(in_window("K1ABC", "20m"));
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_candidate(&r);
    let expected = format!("{}{ON_TEXT}20m", new_things(&BASE_THINGS));
    assert_eq!(why(&r), expected, "{r:#?}");
}

// Factor: workedSkip=notSkipped, workedStanding=workedThisBandAndOperatingMode, rankedMessage=a callsign the guard refuses
// Proves: TC-039-030-N
#[test]
fn with_skip_worked_off_a_worked_station_is_still_halted_by_the_next_line() {
    // The worked line comes before the callsign guard; with skipWorked off it halts nobody and
    // the guard decides.
    let mut setup = base();
    setup.keys.skip_worked = Some(false);
    setup.records.push(in_window("K1ABC/R", "20m"));
    let r = rank_alone(setup, cq("K1ABC/R", None));
    assert_halted(&r, WhyText::CALLSIGN_GUARD);
}

// Factor: workedSkip=notSkipped, workedStanding=worked and confirmed on this band in this OperatingMode
// Proves: TC-039-030-N
#[test]
fn with_skip_worked_off_a_station_worked_before_for_every_thing_is_not_new() {
    // skipWorked leaves out the worked line only, not the WorkedBefore line.
    let mut setup = base();
    setup.keys.skip_worked = Some(false);
    setup.records.push(in_window("K1ABC", "20m").confirmed());
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_halted(&r, WhyText::NOT_NEW);
}

// Factor: rankedMessage=the shack's own callsign
// Proves: TC-039-030-N
#[test]
fn own_message_has_no_rank() {
    let r = rank_alone(base(), cq(SHACK_CALL, Some(SHACK_GRID)));
    assert_halted(&r, WhyText::OWN_MESSAGE);
    assert!(!r.grey);
}

// Factor: rankedMessage=a callsign the guard refuses
// Proves: TC-039-030-N
#[test]
fn callsign_guard_refuses_short_digitless_letterless_and_rover_callsigns() {
    for callsign in ["K1", "KABCD", "12345", "K1ABC/R"] {
        let r = rank_alone(base(), cq(callsign, None));
        assert_halted(&r, WhyText::CALLSIGN_GUARD);
    }
}

// Factor: rankedMessage=a three-character callsign with a digit and a letter
// Proves: TC-039-030-E
#[test]
fn callsign_guard_passes_three_characters_with_digit_and_letter() {
    // K1A passes the guard; with no state known it then fails the state list.
    let r = rank_alone(base(), cq("K1A", None));
    assert_halted(&r, WhyText::STATE_LIST);
}

// Factor: rankedMessage=a report to another callsign
// Proves: TC-039-030-N
#[test]
fn message_that_is_no_cq_is_not_ranked() {
    let r = rank_alone(base(), std_msg("JA1XYZ", "K1ABC", exch_report(-10)));
    assert_halted(&r, WhyText::NOT_CQ);
}

// Factor: minimumSnr=belowMinimum
// Proves: TC-039-030-N
#[test]
fn snr_one_below_the_minimum_is_not_ranked() {
    let r = rank_alone(base(), cq("K1ABC", Some("FN42")).snr(fixture_snr_db() - 1));
    assert_halted(&r, WhyText::BELOW_MIN_SNR);
    assert_eq!(r.result_kind, None, "{r:#?}");
}

// Factor: minimumSnr=callerBelowMinimum, rankedMessage=callsOwnCallsign
// Proves: TC-039-030-E
#[test]
fn caller_below_the_minimum_is_not_asked_the_minimum_and_has_a_rank() {
    let r = rank_alone(
        base(),
        std_msg(SHACK_CALL, "K1ABC", exch_report(-10)).snr(fixture_snr_db() - 1),
    );
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    assert_eq!(why(&r), WhyText::CALLS_OWN_CALLSIGN_TEXT, "{r:#?}");
}

// Factor: workedCaller=callerWorkedHere, rankedMessage=callsOwnCallsign, workedStanding=workedThisBandAndOperatingMode
// Proves: TC-039-030-P
#[test]
fn caller_worked_on_this_band_in_this_operating_mode_is_answered() {
    let mut setup = base();
    setup.records.push(in_window("K1ABC", "20m"));
    let r = rank_alone(setup, std_msg(SHACK_CALL, "K1ABC", exch_report(-10)));
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    assert_eq!(why(&r), WhyText::CALLS_OWN_CALLSIGN_TEXT, "{r:#?}");
}

// Factor: workedCaller=callerNotNew, rankedMessage=callsOwnCallsign
// Proves: TC-039-030-P
#[test]
fn caller_worked_before_for_every_thing_is_answered() {
    let mut setup = base();
    setup
        .records
        .push(in_window("K1ABC", "20m").ft4().confirmed());
    let r = rank_alone(setup, std_msg(SHACK_CALL, "K1ABC", exch_report(-10)));
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    assert_eq!(why(&r), WhyText::CALLS_OWN_CALLSIGN_TEXT, "{r:#?}");
}

// Factor: workedStanding=worked and confirmed on this band in another OperatingMode
// Proves: TC-039-030-N
#[test]
fn worked_before_for_every_thing_is_not_new() {
    let mut setup = base();
    setup
        .records
        .push(in_window("K1ABC", "20m").ft4().confirmed());
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_halted(&r, WhyText::NOT_NEW);
}

// Factor: dxccEntities=a list that fails
// Proves: TC-039-030-N
#[test]
fn dxcc_entity_list_fails_for_an_excluded_match_or_no_included_match() {
    use DXCCEntityEntryKind::{DxccEntity, Prefix};
    let rows: Vec<(Vec<DXCCEntityEntry>, Vec<DXCCEntityEntry>, &str)> = vec![
        (vec![], vec![dxcc_entry(Prefix, "K", None)], "K1ABC"),
        (
            vec![],
            vec![dxcc_entry(DxccEntity, "united states", None)],
            "K1ABC",
        ),
        (vec![dxcc_entry(Prefix, "JA", None)], vec![], "K1ABC"),
        (vec![dxcc_entry(DxccEntity, "Japan", None)], vec![], "K1ABC"),
        // An entry with bands matches only on them.
        (
            vec![dxcc_entry(Prefix, "K", Some(&["40m"]))],
            vec![],
            "K1ABC",
        ),
        // A DXCCEntity entry matches no station without a DXCCEntity.
        (
            vec![dxcc_entry(DxccEntity, "United States", None)],
            vec![],
            "ZZ1ABC",
        ),
    ];
    for (included, excluded, callsign) in rows {
        let mut setup = base();
        setup.keys.dxcc_entities.included = included;
        setup.keys.dxcc_entities.excluded = excluded;
        let r = rank_alone(setup, cq(callsign, None));
        assert_halted(&r, WhyText::DXCC_ENTITY_LIST);
    }
}

// Factor: dxccEntities=a list that passes
// Proves: TC-039-030-P
#[test]
fn dxcc_entity_list_passes_an_included_match_and_an_excluded_entry_off_its_bands() {
    use DXCCEntityEntryKind::{DxccEntity, Prefix};
    let rows: Vec<(Vec<DXCCEntityEntry>, Vec<DXCCEntityEntry>)> = vec![
        (vec![dxcc_entry(DxccEntity, "UNITED STATES", None)], vec![]),
        (vec![dxcc_entry(Prefix, "K1", None)], vec![]),
        (vec![dxcc_entry(Prefix, "K", Some(&["20m"]))], vec![]),
        (vec![], vec![dxcc_entry(Prefix, "K", Some(&["40m"]))]),
    ];
    for (included, excluded) in rows {
        let mut setup = base();
        setup.keys.dxcc_entities.included = included;
        setup.keys.dxcc_entities.excluded = excluded;
        assert_candidate(&rank_alone(setup, cq("K1ABC", Some("FN42"))));
    }
}

// Factor: states=a list that fails
// Proves: TC-039-030-N
#[test]
fn state_list_fails_for_an_excluded_state_or_one_not_included_or_unknown() {
    let rows: [(&[&str], &[&str], &str); 3] = [
        (&["CT"], &["CT"], "K1ABC"),
        (&["NY"], &[], "K1ABC"),
        // A station outside the United States, Alaska and Hawaii has no state.
        (&["CT"], &[], "JA1XYZ"),
    ];
    for (included, excluded, callsign) in rows {
        let mut setup = base();
        setup.keys.states.included = included.iter().map(|s| s.to_string()).collect();
        setup.keys.states.excluded = excluded.iter().map(|s| s.to_string()).collect();
        let r = rank_alone(setup, cq(callsign, None));
        assert_halted(&r, WhyText::STATE_LIST);
    }
}

// Factor: states=only an excluded list, state unknown
// Proves: TC-039-030-E
#[test]
fn state_list_with_only_exclusions_passes_an_unknown_state() {
    let mut setup = base();
    setup.keys.states.included.clear();
    setup.keys.states.excluded = vec!["NY".into()];
    assert_candidate(&rank_alone(setup, cq("JA1XYZ", Some("PM95"))));
}

// Factor: cqDirectives=a list that fails
// Proves: TC-039-030-N
#[test]
fn cq_directive_list_fails_an_excluded_directive_and_without_an_included_one() {
    let mut setup = base();
    setup.keys.cq_directives.excluded = vec!["DX".into()];
    let r = rank_alone(setup, cq_word("DX", "K1ABC", Some("FN42")));
    assert_halted(&r, WhyText::CQ_DIRECTIVE);

    let mut setup = base();
    setup.keys.cq_directives.included = vec!["POTA".into()];
    let r = rank_alone(setup, cq("K1ABC", Some("FN42")));
    assert_halted(&r, WhyText::CQ_DIRECTIVE);
}

// Factor: cqDirectives=included, a CQ with that directive
// Proves: TC-039-030-P
#[test]
fn cq_directive_list_passes_a_cq_with_an_included_directive() {
    let mut setup = base();
    setup.keys.cq_directives.included = vec!["POTA".into()];
    assert_candidate(&rank_alone(setup, cq_word("POTA", "K1ABC", Some("FN42"))));
}

// Factor: rankedMessage=callsOwnCallsign, callingStationsFirst=false
// Proves: TC-039-030-N
#[test]
fn caller_not_answered_while_callers_do_not_come_first() {
    let mut setup = base();
    setup.keys.calling_stations_first = false;
    let r = rank_alone(setup, std_msg(SHACK_CALL, "K1ABC", exch_report(-10)));
    assert_halted(
        &r,
        &joined(WhyText::CALLS_OWN_CALLSIGN_TEXT, WhyText::NOT_ANSWERED),
    );
    assert_eq!(r.result_kind, None, "no kind without a rank: {r:#?}");
}

// Factor: rankedMessage=callsOwnCallsign, halted by a line
// Proves: TC-039-030-E
#[test]
fn caller_halted_by_a_filter_line_has_its_why_with_the_prefix() {
    // The region is asked of a caller; K1ABC is of North America.
    let mut setup = base();
    setup.keys.region = Some(RegionKind::Selected);
    setup.keys.region_continents = vec![Continent::As];
    let r = rank_alone(setup, std_msg(SHACK_CALL, "K1ABC", exch_report(-10)));
    assert_halted(
        &r,
        &joined(WhyText::CALLS_OWN_CALLSIGN_TEXT, WhyText::REGION_TEXT),
    );
}

// Factor: rankedMessage=callsOwnCallsign from a rover, with an excluded CQ directive
// Proves: TC-039-030-E
#[test]
fn guard_and_cq_lines_are_not_asked_of_a_caller() {
    let mut setup = base();
    setup.keys.cq_directives.included = vec!["POTA".into()];
    setup
        .records
        .push(rec("K1ABC/R", Some("40m"), "20200101", "120000").state("CT"));
    let r = rank_alone(setup, std_msg(SHACK_CALL, "K1ABC/R", exch_report(-10)));
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
}

// Factor: two neighbouring tests both apply
// Proves: TC-039-030-E
#[test]
fn of_two_neighbouring_strategy_tests_that_both_apply_the_first_decides() {
    type Row = (
        &'static str,
        fn(&mut Setup),
        wsjt_rust_ranking::band_picture::DecodedMessage,
        String,
    );
    let rows: Vec<Row> = vec![
        (
            "grey CQ before own message",
            |_| {},
            cq_word("SOTA", SHACK_CALL, Some(SHACK_GRID)),
            format!("{}SOTA{}EU", WhyText::CQ_PREFIX, WhyText::NOT_FOR),
        ),
        (
            "own message before the band",
            |s| {
                s.keys.bands = Some(OperatingStrategyBands {
                    bands: vec!["40m".into()],
                })
            },
            cq(SHACK_CALL, Some(SHACK_GRID)),
            WhyText::OWN_MESSAGE.into(),
        ),
        (
            "band before wanted",
            |s| {
                s.keys.bands = Some(OperatingStrategyBands {
                    bands: vec!["40m".into()],
                });
                s.wanted = vec![wanted("K1ABC", T0 - 3_600_000)];
            },
            cq("K1ABC", Some("FN42")),
            WhyText::BAND_NOT_IN_OPERATING_STRATEGY.into(),
        ),
        (
            "wanted before worked: the QSO started before the entry was added",
            |s| {
                s.wanted = vec![wanted("K1ABC", T0 - 3_600_000)];
                s.records.push(in_window("K1ABC", "20m"));
            },
            cq("K1ABC", Some("FN42")),
            format!("{}K1ABC{}", WhyText::WANTED_TEXT, WhyText::CLOSE),
        ),
        (
            "worked before callsign guard",
            |s| s.records.push(in_window("K1ABC/R", "20m")),
            cq("K1ABC/R", None),
            WhyText::WORKED.into(),
        ),
        (
            "callsign guard before notCQ",
            |_| {},
            std_msg("JA1XYZ", "K1ABC/R", exch_report(-10)),
            WhyText::CALLSIGN_GUARD.into(),
        ),
        (
            "notCQ before region",
            |s| s.keys.region = Some(RegionKind::Dx),
            std_msg("W1AW", "DL1ABC", exch_report(-10)),
            WhyText::NOT_CQ.into(),
        ),
        (
            "region before minimum SNR",
            |s| {
                s.keys.region = Some(RegionKind::Dx);
                s.keys.minimum_snr_db = Some(-15);
            },
            cq("DL1ABC", Some("JO51")).snr(-20),
            WhyText::REGION_TEXT.into(),
        ),
        (
            "minimum SNR before notNew",
            |s| {
                s.keys.minimum_snr_db = Some(-15);
                s.records.push(in_window("K1ABC", "20m").ft4().confirmed());
            },
            cq("K1ABC", Some("FN42")).snr(-20),
            WhyText::BELOW_MIN_SNR.into(),
        ),
        (
            "notNew before the DXCCEntity list",
            |s| {
                s.records.push(in_window("K1ABC", "20m").ft4().confirmed());
                s.keys.dxcc_entities.excluded =
                    vec![dxcc_entry(DXCCEntityEntryKind::Prefix, "K", None)];
            },
            cq("K1ABC", Some("FN42")),
            WhyText::NOT_NEW.into(),
        ),
        (
            "DXCCEntity list before the state list",
            |s| {
                s.keys.dxcc_entities.excluded =
                    vec![dxcc_entry(DXCCEntityEntryKind::Prefix, "K", None)];
                s.keys.states.excluded = vec!["CT".into()];
            },
            cq("K1ABC", Some("FN42")),
            WhyText::DXCC_ENTITY_LIST.into(),
        ),
        (
            "state list before the CQ directive list",
            |s| {
                s.keys.states.excluded = vec!["CT".into()];
                s.keys.cq_directives.excluded = vec!["DX".into()];
            },
            cq_word("DX", "K1ABC", Some("FN42")),
            WhyText::STATE_LIST.into(),
        ),
    ];
    for (name, prepare, message, expected) in rows {
        let mut setup = base();
        prepare(&mut setup);
        let r = rank_alone(setup, message);
        assert_eq!(why(&r), expected, "{name}: {r:#?}");
        if expected.starts_with(WhyText::WANTED_TEXT) {
            assert_eq!(r.result_kind, Some(RankingResultKind::Wanted), "{name}");
        } else {
            assert_eq!(r.rank, None, "{name}");
        }
    }
}
