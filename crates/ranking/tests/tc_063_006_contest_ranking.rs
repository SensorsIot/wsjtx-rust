//! TC-063-006 'The RankedMessages and their order under a contest', verifying CL-063-04.
//!
//! Base run: the test contest (bands 20m and 40m, per band, onePlusPer3000Km, a Multiplier per
//! field and band) is selected; its count holds DL1ABC from JO51 on 20m. In the period a weak
//! CQ of JA1XYZ from PM95, a new Multiplier, and a strong CQ of DK2XY from JO52, no new one.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{
    Contest, DXCCEntityEntry, DXCCEntityEntryKind, DuplicateQSORule, MultiplierRule,
    OperatingStrategyBands, PointsRule,
};
use wsjt_rust_ranking::{
    ContestRankingResult, RankedList, RankedMessage, RankingResultKind, WhyText,
};

const JA: &str = "CQ JA1XYZ PM95";
const DK: &str = "CQ DK2XY JO52";

fn base_contest() -> Contest {
    contest(&["20m", "40m"])
}

fn base() -> Setup {
    Setup {
        contest: Some(base_contest()),
        records: vec![rec("DL1ABC", Some("20m"), T0_DATE, "111000")
            .grid("JO51")
            .in_contest()],
        ..Setup::default()
    }
}

fn with_contest(f: impl FnOnce(&mut Contest)) -> Setup {
    let mut setup = base();
    f(setup.contest.as_mut().unwrap());
    setup
}

fn ja_cq() -> DecodedMessage {
    cq("JA1XYZ", Some("PM95")).snr(-20)
}

fn dk_cq() -> DecodedMessage {
    cq("DK2XY", Some("JO52")).snr(-5)
}

fn period(setup: Setup, messages: Vec<DecodedMessage>) -> RankedList {
    Bench::start(setup).period(messages)
}

fn p3000(grid: &str) -> u32 {
    1 + (km_raw(grid_centre(SHACK_GRID), grid_centre(grid)) / 3000.0).floor() as u32
}

fn j(parts: &[&str]) -> String {
    parts.join(WhyText::JOINER)
}

fn pts(p: u32) -> String {
    format!("{p}{}", WhyText::POINTS_TEXT)
}

fn result(new_multiplier: bool, points: Option<u32>) -> Option<ContestRankingResult> {
    Some(ContestRankingResult {
        duplicate_qso: false,
        new_multiplier,
        points,
    })
}

fn contents(list: &RankedList) -> Vec<String> {
    list.ranked_messages
        .iter()
        .map(|r| r.decoded_message.content.clone())
        .collect()
}

fn assert_halted(r: &RankedMessage, why: &str, contest_result: Option<ContestRankingResult>) {
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(r.why.as_deref(), Some(why), "{r:#?}");
    assert_eq!(r.contest_result, contest_result, "{r:#?}");
}

// Proves: TC-063-006-P
#[test]
fn new_multiplier_comes_before_none_with_its_points() {
    let list = period(base(), vec![dk_cq(), ja_cq()]);
    assert_eq!(contents(&list), vec![JA, DK]);
    let ja = ranked(&list, JA);
    assert_eq!(ja.rank, Some(0));
    assert_eq!(ja.result_kind, Some(RankingResultKind::Candidate));
    assert_eq!(ja.contest_result, result(true, Some(p3000("PM95"))));
    assert_eq!(
        ja.why.as_deref(),
        Some(j(&[WhyText::NEW_MULTIPLIER_TEXT, &pts(p3000("PM95"))]).as_str())
    );
    let dk = ranked(&list, DK);
    assert_eq!(dk.rank, Some(1));
    assert_eq!(dk.contest_result, result(false, Some(p3000("JO52"))));
    assert_eq!(dk.why.as_deref(), Some(pts(p3000("JO52")).as_str()));
}

// Factor: a decoded message that names no other station among the results without a rank
// Proves: TC-063-006-E
#[test]
fn message_that_names_no_station_comes_after_an_unranked_station_of_0_points() {
    // Both without a rank, no new Multiplier and 0 points: the stronger free text, given first,
    // still comes after the station's message (CL-097-03).
    let list = period(
        base(),
        vec![
            free_text("TNX 73 GL").snr(-1),
            std_msg("W1AW", "JA1XYZ", exch_report(-10)).snr(-20),
        ],
    );
    assert_eq!(contents(&list), vec!["W1AW JA1XYZ -10", "TNX 73 GL"]);
    for r in &list.ranked_messages {
        assert_eq!(r.rank, None, "{r:#?}");
    }
}

// Factor: contestMessage=callsOwnCallsign
// Proves: TC-063-006-P
#[test]
fn station_that_calls_the_station_is_ranked_before_the_candidates() {
    let m = std_msg(SHACK_CALL, "JA1XYZ", exch_grid("PM95")).snr(-20);
    let list = period(base(), vec![dk_cq(), m]);
    assert_eq!(contents(&list), vec!["HB9BLA JA1XYZ PM95", DK]);
    let r = &list.ranked_messages[0];
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    assert_eq!(r.contest_result, result(true, Some(p3000("PM95"))));
    assert_eq!(
        r.why.as_deref(),
        Some(
            j(&[
                WhyText::CALLS_OWN_CALLSIGN_TEXT,
                WhyText::NEW_MULTIPLIER_TEXT,
                &pts(p3000("PM95"))
            ])
            .as_str()
        )
    );
}

// Factor: contestMessage=signoffToOther, qsoValue=keyUnknown
// Proves: TC-063-006-P
#[test]
fn signoff_to_another_callsign_is_a_candidate_with_unknown_key_and_points() {
    let m = std_msg("W1AW", "JA1XYZ", exch_roger("RR73")).snr(-20);
    let list = period(base(), vec![dk_cq(), m]);
    assert_eq!(contents(&list), vec![DK, "W1AW JA1XYZ RR73"]);
    let r = ranked(&list, "W1AW JA1XYZ RR73");
    assert_eq!(r.rank, Some(1));
    assert_eq!(r.contest_result, result(false, None));
    assert_eq!(r.why.as_deref(), Some(""));
}

// Factor: contestMessage=fieldDayQSOExchangeToMe, qsoValue=keyUnknown
// Proves: TC-063-006-P
#[test]
fn field_day_exchange_to_the_station_is_a_caller_without_key_and_points() {
    let m = field_day(SHACK_CALL, "K1ABC", "A", "CT");
    let content = m.content.clone();
    let list = period(base(), vec![dk_cq(), m]);
    let r = ranked(&list, &content);
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    assert_eq!(r.contest_result, result(false, None));
    assert_eq!(r.why.as_deref(), Some(WhyText::CALLS_OWN_CALLSIGN_TEXT));
}

// Factor: contestMessage=rr73OfKept, qsoValue=keyUnknown
// Proves: TC-063-006-P
#[test]
fn rr73_of_a_station_whose_unlogged_qso_is_kept_is_a_caller() {
    let setup = Setup {
        kept_callsigns: vec!["JA1XYZ".into()],
        ..base()
    };
    let m = std_msg(SHACK_CALL, "JA1XYZ", exch_roger("RR73")).snr(-20);
    let content = m.content.clone();
    let list = period(setup, vec![dk_cq(), m]);
    assert_eq!(contents(&list), [content.as_str(), DK]);
    let r = ranked(&list, &content);
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    assert_eq!(r.contest_result, result(false, None));
    assert_eq!(r.why.as_deref(), Some(WhyText::CALLS_OWN_CALLSIGN_TEXT));
}

// Factor: contestMessage=roverUnderBandGrid
// Proves: TC-063-006-P
#[test]
fn rover_passes_the_callsign_guard_under_per_band_grid() {
    let setup = with_contest(|c| c.duplicate_qso_rule = DuplicateQSORule::PerBandGrid);
    let list = period(setup, vec![cq("K1ABC/R", Some("FN42"))]);
    let r = ranked(&list, "CQ K1ABC/R FN42");
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate));
}

// Factor: contestMessage=roverUnderBandGrid, duplicateQSORule=perBand
// Proves: TC-063-006-N
#[test]
fn rover_fails_the_callsign_guard_under_another_rule() {
    let list = period(base(), vec![cq("K1ABC/R", Some("FN42"))]);
    assert_halted(
        ranked(&list, "CQ K1ABC/R FN42"),
        WhyText::CALLSIGN_GUARD,
        None,
    );
}

// Factor: contestMessage=callsOwnCallsign, callersFirst=callersNotRanked
// Proves: TC-063-006-P
#[test]
fn caller_not_answered_keeps_its_contest_result() {
    let setup = with_contest(|c| c.ranking_keys.calling_stations_first = false);
    let m = std_msg(SHACK_CALL, "JA1XYZ", exch_grid("PM95"));
    let list = period(setup, vec![m]);
    assert_halted(
        ranked(&list, "HB9BLA JA1XYZ PM95"),
        &j(&[WhyText::CALLS_OWN_CALLSIGN_TEXT, WhyText::NOT_ANSWERED]),
        result(true, Some(p3000("PM95"))),
    );
}

// Factor: qsoValue=noNewMultiplier
// Proves: TC-063-006-P
#[test]
fn without_new_multiplier_the_more_points_come_first() {
    let mut setup = base();
    setup.records.push(
        rec("JA2ABC", Some("20m"), T0_DATE, "112000")
            .grid("PM96")
            .in_contest(),
    );
    let list = period(setup, vec![dk_cq(), ja_cq()]);
    assert_eq!(contents(&list), vec![JA, DK]);
    let ja = ranked(&list, JA);
    assert_eq!(ja.contest_result, result(false, Some(p3000("PM95"))));
    assert_eq!(ja.why.as_deref(), Some(pts(p3000("PM95")).as_str()));
}

// Factor: qsoValue=pointsUnknown
// Proves: TC-063-006-P
#[test]
fn points_unknown_without_the_shacks_grid() {
    let setup = Setup {
        grid_locator: String::new(),
        ..base()
    };
    let list = period(setup, vec![dk_cq(), ja_cq()]);
    assert_eq!(contents(&list), vec![JA, DK]);
    let ja = ranked(&list, JA);
    assert_eq!(ja.contest_result, result(true, None));
    assert_eq!(ja.why.as_deref(), Some(WhyText::NEW_MULTIPLIER_TEXT));
    assert_eq!(ranked(&list, DK).why.as_deref(), Some(""), "the empty why");
}

// Factor: qsoValue=keyUnknown
// Proves: TC-063-006-P
#[test]
fn message_without_grid_has_no_new_multiplier_and_no_points() {
    let list = period(base(), vec![dk_cq(), cq("JA1XYZ", None).snr(-20)]);
    assert_eq!(contents(&list), vec![DK, "CQ JA1XYZ"]);
    let ja = ranked(&list, "CQ JA1XYZ");
    assert_eq!(ja.rank, Some(1));
    assert_eq!(ja.contest_result, result(false, None));
    assert_eq!(ja.why.as_deref(), Some(""));
}

// Factor: qsoValue=newMultiplierFewerPoints
// Proves: TC-063-006-P
#[test]
fn new_multiplier_comes_first_whatever_the_points() {
    let mut setup = base();
    setup.records.push(
        rec("JA2ABC", Some("20m"), T0_DATE, "112000")
            .grid("PM96")
            .in_contest(),
    );
    let near = cq("F1ABC", Some("JN18")).snr(-20);
    let list = period(setup, vec![cq("JA1XYZ", Some("PM95")).snr(-5), near]);
    assert!(p3000("JN18") < p3000("PM95"));
    assert_eq!(contents(&list), vec!["CQ F1ABC JN18", JA]);
}

// Factor: qsoValue=noMultiplierRule
// Proves: TC-063-006-P
#[test]
fn without_multiplier_rule_no_new_multiplier_and_the_points_decide() {
    let setup = with_contest(|c| c.multiplier_rule = MultiplierRule::NoMultiplier);
    let list = period(setup, vec![dk_cq(), ja_cq()]);
    assert_eq!(contents(&list), vec![JA, DK]);
    let ja = ranked(&list, JA);
    assert_eq!(ja.contest_result, result(false, Some(p3000("PM95"))));
    assert_eq!(ja.why.as_deref(), Some(pts(p3000("PM95")).as_str()));
}

// Factor: a duplicate QSO by the count
// Proves: TC-063-006-N
#[test]
fn duplicate_qso_has_no_rank_also_for_a_caller() {
    let mut setup = base();
    setup.records.push(
        rec("JA1XYZ", Some("20m"), T0_DATE, "112000")
            .grid("PM95")
            .in_contest(),
    );
    let dupe = Some(ContestRankingResult {
        duplicate_qso: true,
        new_multiplier: false,
        points: None,
    });
    let list = period(
        setup,
        vec![ja_cq(), std_msg(SHACK_CALL, "JA1XYZ", exch_report(-10))],
    );
    assert_halted(ranked(&list, JA), WhyText::DUPLICATE_QSO_TEXT, dupe);
    assert_halted(
        ranked(&list, "HB9BLA JA1XYZ -10"),
        WhyText::DUPLICATE_QSO_TEXT,
        dupe,
    );
}

// Factor: band=unknown
// Proves: TC-063-006-N
#[test]
fn unknown_band_has_no_rank() {
    let setup = Setup {
        band: None,
        ..base()
    };
    let list = period(setup, vec![ja_cq()]);
    assert_halted(ranked(&list, JA), WhyText::UNKNOWN_BAND, None);
}

// Factor: a message that is no CQ and no sign-off to another callsign
// Proves: TC-063-006-N
#[test]
fn report_to_another_callsign_is_not_a_cq() {
    let list = period(base(), vec![std_msg("W1AW", "JA1XYZ", exch_report(-10))]);
    assert_halted(ranked(&list, "W1AW JA1XYZ -10"), WhyText::NOT_CQ, None);
}

fn excluded_ja() -> Vec<DXCCEntityEntry> {
    vec![DXCCEntityEntry {
        kind: DXCCEntityEntryKind::Prefix,
        value: "JA".into(),
        bands: None,
    }]
}

// Factor: the contest's rankingKeys take the rank
// Proves: TC-063-006-N
#[test]
fn contests_ranking_keys_take_the_rank_and_leave_the_contest_result() {
    let off_bands = with_contest(|c| {
        c.ranking_keys.bands = Some(OperatingStrategyBands {
            bands: vec!["40m".into()],
        })
    });
    let list = period(off_bands, vec![ja_cq()]);
    assert_halted(
        ranked(&list, JA),
        WhyText::BAND_NOT_IN_OPERATING_STRATEGY,
        result(true, Some(p3000("PM95"))),
    );

    let excluded = with_contest(|c| c.ranking_keys.dxcc_entities.excluded = excluded_ja());
    let list = period(
        excluded,
        vec![ja_cq(), std_msg(SHACK_CALL, "JA1XYZ", exch_grid("PM95"))],
    );
    assert_halted(
        ranked(&list, JA),
        WhyText::DXCC_ENTITY_LIST,
        result(true, Some(p3000("PM95"))),
    );
    assert_halted(
        ranked(&list, "HB9BLA JA1XYZ PM95"),
        &j(&[WhyText::CALLS_OWN_CALLSIGN_TEXT, WhyText::DXCC_ENTITY_LIST]),
        result(true, Some(p3000("PM95"))),
    );

    let states = with_contest(|c| c.ranking_keys.states.included = vec!["CT".into()]);
    let list = period(states, vec![ja_cq()]);
    assert_halted(
        ranked(&list, JA),
        WhyText::STATE_LIST,
        result(true, Some(p3000("PM95"))),
    );

    let directives = with_contest(|c| c.ranking_keys.cq_directives.excluded = vec!["DX".into()]);
    let list = period(directives, vec![cq_word("DX", "JA1XYZ", Some("PM95"))]);
    assert_halted(
        ranked(&list, "CQ DX JA1XYZ PM95"),
        WhyText::CQ_DIRECTIVE,
        result(true, Some(p3000("PM95"))),
    );
}

// Factor: two neighbouring tests both apply
// Proves: TC-063-006-E
#[test]
fn of_two_neighbouring_contest_tests_that_both_apply_the_first_decides() {
    type Row = (&'static str, fn(&mut Setup), DecodedMessage, &'static str);
    let rows: Vec<Row> = vec![
        (
            "own message before unknown band",
            |s| s.band = None,
            cq(SHACK_CALL, Some(SHACK_GRID)),
            WhyText::OWN_MESSAGE,
        ),
        (
            "band not in the contest before wanted",
            |s| {
                s.contest.as_mut().unwrap().bands = vec!["40m".into()];
                s.wanted = vec![wanted("JA1XYZ", T0 - 60 * MINUTE_MS)];
            },
            ja_cq(),
            WhyText::BAND_NOT_IN_CONTEST,
        ),
        (
            "duplicate before the callsign guard",
            |s| {
                s.records.push(
                    rec("K1ABC/R", Some("20m"), T0_DATE, "112000")
                        .grid("FN42")
                        .in_contest(),
                )
            },
            cq("K1ABC/R", Some("FN42")),
            WhyText::DUPLICATE_QSO_TEXT,
        ),
        (
            "callsign guard before notCQ",
            |_| {},
            std_msg("W1AW", "K1ABC/R", exch_report(-10)),
            WhyText::CALLSIGN_GUARD,
        ),
        (
            "off the keys' bands before the DXCCEntity list",
            |s| {
                let keys = &mut s.contest.as_mut().unwrap().ranking_keys;
                keys.bands = Some(OperatingStrategyBands {
                    bands: vec!["40m".into()],
                });
                keys.dxcc_entities.excluded = excluded_ja();
            },
            ja_cq(),
            WhyText::BAND_NOT_IN_OPERATING_STRATEGY,
        ),
        (
            "DXCCEntity list before the state list",
            |s| {
                let keys = &mut s.contest.as_mut().unwrap().ranking_keys;
                keys.dxcc_entities.excluded = excluded_ja();
                keys.states.included = vec!["CT".into()];
            },
            ja_cq(),
            WhyText::DXCC_ENTITY_LIST,
        ),
        (
            "state list before the CQ directive list",
            |s| {
                let keys = &mut s.contest.as_mut().unwrap().ranking_keys;
                keys.states.included = vec!["CT".into()];
                keys.cq_directives.excluded = vec!["DX".into()];
            },
            cq_word("DX", "JA1XYZ", Some("PM95")),
            WhyText::STATE_LIST,
        ),
    ];
    for (name, prepare, message, why) in rows {
        let mut setup = base();
        prepare(&mut setup);
        let content = message.content.clone();
        let list = period(setup, vec![message]);
        let r = ranked(&list, &content);
        assert_eq!(r.rank, None, "{name}: {r:#?}");
        assert_eq!(r.why.as_deref(), Some(why), "{name}: {r:#?}");
    }
}

// Factor: wanted before duplicateQSOText
// Proves: TC-063-006-E
#[test]
fn wanted_station_is_ranked_first_with_the_contest_result_of_the_count() {
    let setup = Setup {
        wanted: vec![wanted("JA1XYZ", T0 - 60 * MINUTE_MS)],
        ..base()
    };
    let list = period(
        setup,
        vec![
            dk_cq(),
            std_msg(SHACK_CALL, "K1ABC", exch_grid("FN42")),
            ja_cq(),
        ],
    );
    assert_eq!(
        contents(&list),
        vec![JA, "HB9BLA K1ABC FN42", DK],
        "wanted, callers, candidates"
    );
    assert_eq!(
        ranked(&list, JA).result_kind,
        Some(RankingResultKind::Wanted)
    );
    assert_eq!(
        ranked(&list, JA).contest_result,
        result(true, Some(p3000("PM95")))
    );

    // A QSO under the contest (11:20) before the entry was added (11:45): a duplicate QSO, and
    // the station stays wanted.
    let setup = Setup {
        wanted: vec![wanted("JA1XYZ", T0 - 15 * MINUTE_MS)],
        records: vec![rec("JA1XYZ", Some("20m"), T0_DATE, "112000")
            .grid("PM95")
            .in_contest()],
        ..base()
    };
    let list = period(setup, vec![ja_cq()]);
    let r = ranked(&list, JA);
    assert_eq!(r.result_kind, Some(RankingResultKind::Wanted));
    assert!(r.contest_result.expect("the count's").duplicate_qso);
}

// Factor: the results without a rank
// Proves: TC-063-006-E
#[test]
fn results_without_a_rank_follow_by_the_same_keys_without_groups() {
    let setup = with_contest(|c| {
        c.ranking_keys.bands = Some(OperatingStrategyBands {
            bands: vec!["40m".into()],
        })
    });
    let list = period(setup, vec![dk_cq(), ja_cq()]);
    assert!(list.ranked_messages.iter().all(|r| r.rank.is_none()));
    assert_eq!(
        contents(&list),
        vec![JA, DK],
        "a new Multiplier before none"
    );
}

// Factor: qsoValue=equalUpToSnr
// Proves: TC-063-006-E
#[test]
fn equal_value_then_snr_then_the_order_of_decoding_decide() {
    // Equal new Multiplier and points: the stronger K1ABC first. W1AW and K2ABC are equal up to
    // the SNR; K2ABC, decoded later, is on the lower frequency and first in the order of
    // callsigns, and still W1AW, decoded earlier, comes first.
    let setup = with_contest(|c| {
        c.multiplier_rule = MultiplierRule::NoMultiplier;
        c.points_rule = PointsRule::OnePerCallsign;
    });
    let list = period(
        setup,
        vec![
            cq("W1AW", Some("FN31")).snr(-15).hz(2000.0),
            cq("K1ABC", Some("FN42")).snr(-5).hz(1500.0),
            cq("K2ABC", Some("FN42")).snr(-15).hz(500.0),
        ],
    );
    assert_eq!(
        contents(&list),
        vec!["CQ K1ABC FN42", "CQ W1AW FN31", "CQ K2ABC FN42"]
    );
}
