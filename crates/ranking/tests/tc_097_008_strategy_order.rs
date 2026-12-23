//! TC-097-008 'The RankedMessages ordered by the operating strategy's criteria', verifying
//! CL-097-03.
//!
//! Base run: the strategy orders by mostWanted, callers ranked first; a wanted station, a caller,
//! a candidate on the MostWantedList, a stronger one not on it and a message of no station.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::QSOValueCriterion;
use wsjt_rust_ranking::{QSOValueOrder, RankedList, RankingResultKind, WhyText};

fn mark(rank: u32) -> String {
    format!("{}{rank}", WhyText::MOST_WANTED_MARK)
}

fn base() -> Setup {
    let mut setup = Setup::default();
    setup.keys.order = vec![QSOValueCriterion::MostWanted];
    // Brazil (108) Most Wanted rank 3, Japan (339) rank 5.
    setup.most_wanted = Some(most_wanted(&[(3, 108), (5, 339)]));
    setup.wanted = vec![wanted("W1AW", T0 - 3_600_000)];
    setup
}

fn base_messages() -> Vec<DecodedMessage> {
    vec![
        cq("DL1ABC", Some("JO51")).snr(-5),
        cq("PY1ABC", Some("GG66")).snr(-15),
        std_msg(SHACK_CALL, "JA1XYZ", exch_report(-10)).snr(-20),
        cq("W1AW", Some("FN31")).snr(-18),
        free_text("TNX 73 GL").snr(-1),
    ]
}

/// Ranks two candidates under this order; returns the contents in the list's order.
fn two(
    order: Vec<QSOValueCriterion>,
    prepare: impl FnOnce(&mut Setup),
    a: DecodedMessage,
    b: DecodedMessage,
) -> Vec<String> {
    let mut setup = Setup::default();
    setup.keys.order = order;
    prepare(&mut setup);
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![a, b]);
    contents(&list)
}

fn contents(list: &RankedList) -> Vec<String> {
    list.ranked_messages
        .iter()
        .map(|r| r.decoded_message.content.clone())
        .collect()
}

fn ranks(list: &RankedList) -> Vec<Option<u32>> {
    list.ranked_messages.iter().map(|r| r.rank).collect()
}

// Proves: TC-097-008-P
#[test]
fn wanted_then_callers_then_candidates_by_most_wanted_then_the_unranked() {
    let mut bench = Bench::start(base());
    let list = bench.period(base_messages());
    assert_eq!(
        contents(&list),
        vec![
            "CQ W1AW FN31",
            "HB9BLA JA1XYZ -10",
            "CQ PY1ABC GG66",
            "CQ DL1ABC JO51",
            "TNX 73 GL",
        ]
    );
    assert_eq!(ranks(&list), vec![Some(0), Some(1), Some(2), Some(3), None]);
    let kinds: Vec<_> = list.ranked_messages.iter().map(|r| r.result_kind).collect();
    assert_eq!(
        kinds[..4],
        [
            Some(RankingResultKind::Wanted),
            Some(RankingResultKind::CallsOwnCallsign),
            Some(RankingResultKind::Candidate),
            Some(RankingResultKind::Candidate),
        ]
    );
    let whys: Vec<String> = list
        .ranked_messages
        .iter()
        .map(|r| r.why.clone().unwrap_or_default())
        .collect();
    assert_eq!(
        whys[0],
        format!("{}W1AW{}", WhyText::WANTED_TEXT, WhyText::CLOSE)
    );
    assert!(whys[1].ends_with(&mark(5)), "{}", whys[1]);
    assert!(whys[2].ends_with(&mark(3)), "{}", whys[2]);
    assert!(!whys[3].contains(WhyText::MOST_WANTED_MARK), "{}", whys[3]);
}

// Factor: criterion=noCriterion
// Proves: TC-097-008-P
#[test]
fn without_a_criterion_the_order_of_decoding_decides_and_no_most_wanted_mark() {
    // PY1ABC, decoded first, is the weaker, on the higher frequency and after DL1ABC in the
    // order of callsigns: none of these orders a group.
    let mut setup = base();
    setup.keys.order.clear();
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![
        cq("PY1ABC", Some("GG66")).snr(-15).hz(2000.0),
        std_msg(SHACK_CALL, "JA1XYZ", exch_report(-10)).snr(-20),
        cq("W1AW", Some("FN31")).snr(-18),
        cq("DL1ABC", Some("JO51")).snr(-5).hz(500.0),
        free_text("TNX 73 GL").snr(-1),
    ]);
    assert_eq!(
        contents(&list),
        [
            "CQ W1AW FN31",
            "HB9BLA JA1XYZ -10",
            "CQ PY1ABC GG66",
            "CQ DL1ABC JO51",
            "TNX 73 GL",
        ]
    );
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

// Factor: criterion=snrBucket
// Proves: TC-097-008-P
#[test]
fn snr_bucket_orders_by_bucket_equal_within_one() {
    // The second criterion, distance, decides within a bucket: the farther first.
    let mut setup = Setup::default();
    setup.keys.order = vec![QSOValueCriterion::SnrBucket, QSOValueCriterion::Distance];
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![
        cq("DL1ABC", Some("JO51")).snr(QSOValueOrder::SNR_BUCKET_UPPER_DB + 5),
        cq("DK2XY", Some("JO52")).snr(QSOValueOrder::SNR_BUCKET_UPPER_DB - 2),
        cq("JA1XYZ", Some("PM95")).snr(QSOValueOrder::SNR_BUCKET_LOWER_DB + 2),
        cq("PY1ABC", Some("GG66")).snr(QSOValueOrder::SNR_BUCKET_LOWER_DB - 10),
    ]);
    assert_eq!(
        contents(&list),
        vec![
            "CQ DL1ABC JO51",
            "CQ JA1XYZ PM95",
            "CQ DK2XY JO52",
            "CQ PY1ABC GG66"
        ]
    );
}

// Factor: criterion=snrBucket, SNRs at the bucket edges
// Proves: TC-097-008-E
#[test]
fn snr_bucket_middle_holds_both_of_its_edges() {
    let mut setup = Setup::default();
    setup.keys.order = vec![QSOValueCriterion::SnrBucket, QSOValueCriterion::Distance];
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![
        cq("DL1ABC", Some("JO51")).snr(QSOValueOrder::SNR_BUCKET_UPPER_DB + 1),
        cq("DK2XY", Some("JO52")).snr(QSOValueOrder::SNR_BUCKET_UPPER_DB),
        cq("JA1XYZ", Some("PM95")).snr(QSOValueOrder::SNR_BUCKET_LOWER_DB),
        cq("PY1ABC", Some("GG66")).snr(QSOValueOrder::SNR_BUCKET_LOWER_DB - 1),
    ]);
    assert_eq!(
        contents(&list),
        vec![
            "CQ DL1ABC JO51",
            "CQ JA1XYZ PM95",
            "CQ DK2XY JO52",
            "CQ PY1ABC GG66"
        ]
    );
}

// Factor: criterion=snr
// Proves: TC-097-008-P
#[test]
fn snr_criterion_puts_the_stronger_first_before_a_later_criterion() {
    // Distance after it would put the farther, weaker JA1XYZ first.
    let order = two(
        vec![QSOValueCriterion::Snr, QSOValueCriterion::Distance],
        |_| {},
        cq("JA1XYZ", Some("PM95")).snr(-15),
        cq("DL1ABC", Some("JO51")).snr(-5),
    );
    assert_eq!(order, vec!["CQ DL1ABC JO51", "CQ JA1XYZ PM95"]);
}

// Factor: criterion=notWorkedBeforeThing
// Proves: TC-097-008-P
#[test]
fn not_worked_before_dxcc_entity_comes_before_a_worked_one() {
    let order = two(
        vec![QSOValueCriterion::NotWorkedBeforeDXCCEntity],
        |s| s.records = vec![rec("DL2XX", Some("40m"), "20250101", "120000").confirmed()],
        cq("DL1ABC", Some("JO51")).snr(-5),
        cq("JA1XYZ", Some("PM95")).snr(-15),
    );
    assert_eq!(order, vec!["CQ JA1XYZ PM95", "CQ DL1ABC JO51"]);
}

// Factor: criterion=distance
// Proves: TC-097-008-P
#[test]
fn distance_puts_the_farther_grid_first() {
    let order = two(
        vec![QSOValueCriterion::Distance],
        |_| {},
        cq("DL1ABC", Some("JO51")).snr(-5),
        cq("JA1XYZ", Some("PM95")).snr(-15),
    );
    assert_eq!(order, vec!["CQ JA1XYZ PM95", "CQ DL1ABC JO51"]);
}

// Factor: criterion=distanceFromDXCCEntity
// Proves: TC-097-008-P
#[test]
fn distance_without_a_grid_is_that_of_the_dxcc_entitys_position() {
    let order = two(
        vec![QSOValueCriterion::Distance],
        |_| {},
        cq("DL1ABC", None).snr(-5),
        cq("JA1XYZ", None).snr(-15),
    );
    assert_eq!(order, vec!["CQ JA1XYZ", "CQ DL1ABC"]);
}

// Factor: criterion=distanceUnknown
// Proves: TC-097-008-P
#[test]
fn unknown_distance_comes_last() {
    let order = two(
        vec![QSOValueCriterion::Distance],
        |_| {},
        cq("ZZ1ABC", None).snr(-5),
        cq("DL1ABC", Some("JO51")).snr(-15),
    );
    assert_eq!(order, vec!["CQ DL1ABC JO51", "CQ ZZ1ABC"]);
}

// Factor: criterion=distanceUnknown, a decoded message that names no other station
// Proves: TC-097-008-P
#[test]
fn message_that_names_no_station_comes_after_an_unranked_station_of_unknown_distance() {
    // ZZ1ABC is worked, so without a rank, and its distance is unknown (no grid locator, no
    // DXCCEntity); the free text is stronger and given first.
    let mut setup = Setup::default();
    setup.keys.order = vec![QSOValueCriterion::Distance];
    setup.records = vec![rec("ZZ1ABC", Some("20m"), T0_DATE, "110000")];
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![
        free_text("TNX 73 GL").snr(-1),
        cq("ZZ1ABC", None).snr(-20),
    ]);
    assert_eq!(
        order(&list),
        vec![
            ("CQ ZZ1ABC".to_string(), None),
            ("TNX 73 GL".to_string(), None)
        ]
    );
}

// Factor: criterion=distanceUnknown, two decoded messages that name no other station
// Proves: TC-097-008-E
#[test]
fn among_messages_of_no_station_the_message_number_alone_decides() {
    // BBB, decoded later, is the stronger and on the lower frequency; with an order of criteria
    // too, which does not order these messages.
    for order in [vec![], vec![QSOValueCriterion::Snr]] {
        let got = two(
            order.clone(),
            |_| {},
            free_text("AAA").snr(-10).hz(2000.0),
            free_text("BBB").snr(-5).hz(500.0),
        );
        assert_eq!(got, ["AAA", "BBB"], "order {order:?}");
    }
}

// Factor: criterion=defaultOrder
// Proves: TC-097-008-P
#[test]
fn default_order_puts_a_cq_first_then_the_farther_then_the_stronger_then_the_earlier_decoded() {
    // Default's order (Settings, BuiltinOperatingStrategies::default): cq, distance, snr; with
    // treat73AsCQ an RR73 and a 73 to another callsign are ranked candidates.
    let mut setup = Setup::default();
    setup.keys.order = vec![
        QSOValueCriterion::Cq,
        QSOValueCriterion::Distance,
        QSOValueCriterion::Snr,
    ];
    setup.keys.treat73_as_cq = Some(true);
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![
        // An RR73 of the farthest and strongest station, decoded first.
        std_msg("W1AW", "PY1ABC", exch_roger("RR73")).snr(-2),
        // Two CQs from one grid: one distance; the stronger decoded later.
        cq("DL1ABC", Some("JO51")).snr(-15),
        cq("DK2XY", Some("JO51")).snr(-5),
        // The farther CQ, weakest.
        cq("JA1XYZ", Some("PM95")).snr(-20),
        // Two CQs equal in every criterion: the earlier decoded first.
        cq("DL2XX", Some("JO51")).snr(-5).hz(2000.0),
        cq("DK1AA", Some("JO51")).snr(-5).hz(500.0),
        // A 73 of a nearer station than PY1ABC.
        std_msg("W1AW", "DL3ZZ", exch_roger("73")).snr(-1),
    ]);
    assert_eq!(
        contents(&list),
        vec![
            "CQ JA1XYZ PM95",
            "CQ DK2XY JO51",
            "CQ DL2XX JO51",
            "CQ DK1AA JO51",
            "CQ DL1ABC JO51",
            "W1AW PY1ABC RR73",
            "W1AW DL3ZZ 73",
        ]
    );
    assert!(
        list.ranked_messages.iter().all(|r| r.rank.is_some()),
        "{list:#?}"
    );
}

// Factor: criterion=cq
// Proves: TC-097-008-P
#[test]
fn cq_puts_a_cq_before_a_signoff_decoded_earlier_farther_and_stronger() {
    for word in ["RR73", "73"] {
        let got = two(
            vec![
                QSOValueCriterion::Cq,
                QSOValueCriterion::Distance,
                QSOValueCriterion::Snr,
            ],
            |s| s.keys.treat73_as_cq = Some(true),
            std_msg("W1AW", "JA1XYZ", exch_roger(word)).snr(-2),
            cq("DL1ABC", Some("JO51")).snr(-15),
        );
        assert_eq!(
            got,
            vec!["CQ DL1ABC JO51".to_string(), format!("W1AW JA1XYZ {word}")],
            "{word}"
        );
    }
}

// Factor: criterion=cq, two CQs and two signoffs
// Proves: TC-097-008-E
#[test]
fn cq_is_equal_among_the_cqs_and_among_the_others() {
    // The next criterion, snr, decides within each: the stronger, decoded later, first.
    let mut setup = Setup::default();
    setup.keys.order = vec![QSOValueCriterion::Cq, QSOValueCriterion::Snr];
    setup.keys.treat73_as_cq = Some(true);
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![
        std_msg("W1AW", "JA1XYZ", exch_roger("RR73")).snr(-15),
        cq("DL1ABC", Some("JO51")).snr(-15),
        std_msg("W1AW", "K1ABC", exch_roger("73")).snr(-5),
        cq("DK2XY", Some("JO52")).snr(-5),
    ]);
    assert_eq!(
        contents(&list),
        vec![
            "CQ DK2XY JO52",
            "CQ DL1ABC JO51",
            "W1AW K1ABC 73",
            "W1AW JA1XYZ RR73",
        ]
    );
}

// Factor: criterion=distanceUnknown, the shack without a grid locator
// Proves: TC-097-008-E
#[test]
fn every_distance_is_unknown_while_the_shack_has_no_grid_locator() {
    let order = two(
        vec![QSOValueCriterion::Distance],
        |s| s.grid_locator = String::new(),
        cq("DL1ABC", Some("JO51")).snr(-5),
        cq("JA1XYZ", Some("PM95")).snr(-15),
    );
    // Known distances would put JA1XYZ first.
    assert_eq!(
        order,
        vec!["CQ DL1ABC JO51", "CQ JA1XYZ PM95"],
        "equal: the order of decoding decides"
    );
}

// Factor: criterion=hearsUs
// Proves: TC-097-008-P
#[test]
fn a_station_that_hears_us_comes_first() {
    let order = two(
        vec![QSOValueCriterion::HearsUs],
        |s| {
            s.psk_spots_in_use = true;
            s.heard_by = vec!["JA1XYZ".into()];
        },
        cq("DL1ABC", Some("JO51")).snr(-5),
        cq("JA1XYZ", Some("PM95")).snr(-15),
    );
    assert_eq!(order, vec!["CQ JA1XYZ PM95", "CQ DL1ABC JO51"]);
}

// Factor: criterion=hearsUsNotInUse
// Proves: TC-097-008-P
#[test]
fn hears_us_is_equal_for_all_while_spots_are_not_in_use() {
    let order = two(
        vec![QSOValueCriterion::HearsUs],
        |s| {
            s.psk_spots_in_use = false;
            s.heard_by = vec!["JA1XYZ".into()];
        },
        cq("DL1ABC", Some("JO51")).snr(-5),
        cq("JA1XYZ", Some("PM95")).snr(-15),
    );
    assert_eq!(order, vec!["CQ DL1ABC JO51", "CQ JA1XYZ PM95"]);
}

// Factor: callersFirst=callersNotRanked
// Proves: TC-097-008-P
#[test]
fn callers_not_ranked_stand_among_the_unranked() {
    let mut setup = base();
    setup.keys.calling_stations_first = false;
    let mut bench = Bench::start(setup);
    let list = bench.period(base_messages());
    assert_eq!(
        order(&list)[..3],
        [
            ("CQ W1AW FN31".to_string(), Some(0)),
            ("CQ PY1ABC GG66".to_string(), Some(1)),
            ("CQ DL1ABC JO51".to_string(), Some(2)),
        ]
    );
    let caller = ranked(&list, "HB9BLA JA1XYZ -10");
    assert_eq!(caller.rank, None);
    assert_eq!(
        caller.why.as_deref(),
        Some(
            format!(
                "{}{}{}",
                WhyText::CALLS_OWN_CALLSIGN_TEXT,
                WhyText::JOINER,
                WhyText::NOT_ANSWERED
            )
            .as_str()
        )
    );
    let unranked: Vec<&str> = list.ranked_messages[3..]
        .iter()
        .map(|r| r.decoded_message.content.as_str())
        .collect();
    assert!(unranked.contains(&"HB9BLA JA1XYZ -10") && unranked.contains(&"TNX 73 GL"));
}

// Factor: criterion=tieAfterCriteria
// Proves: TC-097-008-E
#[test]
fn equal_in_every_criterion_the_earlier_decoded_comes_first_whatever_snr_frequency_and_callsign() {
    // Both from FN42: one distance. The later decoded is the stronger, on the lower frequency
    // and first in the order of callsigns ("/" before the digits, the digits before the
    // letters, the beginning of a longer callsign first).
    let rows: [(&str, &str); 4] = [
        ("W1XYZ", "K1ABC"),
        ("W1AW7", "W1AW/7"),
        ("W1AWB", "W1AW2"),
        ("K1ABC", "K1AB"),
    ];
    for (first, second) in rows {
        let got = two(
            vec![QSOValueCriterion::Distance],
            |_| {},
            cq(first, Some("FN42")).snr(-15).hz(2000.0),
            cq(second, Some("FN42")).snr(-5).hz(500.0),
        );
        assert_eq!(
            got,
            vec![format!("CQ {first} FN42"), format!("CQ {second} FN42")],
            "{first} decoded before {second}"
        );
    }
}

// Factor: two messages equal in every other key
// Proves: TC-097-008-E
#[test]
fn equal_in_every_other_key_the_lower_message_number_comes_first() {
    let mut bench = Bench::start(Setup::default());
    let a = bench.give(cq("K1ABC", Some("FN42")));
    let b = bench.give(cq("K1ABC", Some("FN42")));
    let list = bench.end_period();
    let numbers: Vec<u32> = list
        .ranked_messages
        .iter()
        .map(|r| r.decoded_message.message_number)
        .collect();
    assert_eq!(numbers, vec![a.message_number, b.message_number]);
}

// Factor: the results without a rank
// Proves: TC-097-008-E
#[test]
fn results_without_a_rank_follow_in_one_group_by_the_same_keys() {
    // Under the order snr: DL1ABC ranked; K1ABC and W1XYZ worked on 20m, without a rank, the
    // stronger W1XYZ first though decoded later; the texts last, by their messageNumber alone.
    let mut setup = Setup::default();
    setup.keys.order = vec![QSOValueCriterion::Snr];
    setup.records = vec![
        rec("K1ABC", Some("20m"), T0_DATE, "110000"),
        rec("W1XYZ", Some("20m"), T0_DATE, "110500"),
    ];
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![
        free_text("WEAK TEXT").snr(-20),
        cq("K1ABC", Some("FN42")).snr(-24),
        free_text("STRONG TEXT").snr(-2),
        cq("W1XYZ", Some("FN31")).snr(-5),
        cq("DL1ABC", Some("JO51")).snr(-22),
    ]);
    assert_eq!(
        order(&list),
        vec![
            ("CQ DL1ABC JO51".to_string(), Some(0)),
            ("CQ W1XYZ FN31".to_string(), None),
            ("CQ K1ABC FN42".to_string(), None),
            ("WEAK TEXT".to_string(), None),
            ("STRONG TEXT".to_string(), None),
        ]
    );
}
