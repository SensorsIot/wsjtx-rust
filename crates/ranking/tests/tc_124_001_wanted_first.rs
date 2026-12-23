//! TC-124-001 'A wanted station ranked first while it can be called', verifying CL-124-02.
//!
//! Base run: the wanted list holds the exact entry K1ABC, added an hour before the period; no
//! QSO with K1ABC is logged; under the test strategy a weak CQ of K1ABC and a strong CQ of
//! JA1XYZ.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{DXCCEntityEntry, DXCCEntityEntryKind, OperatingStrategyBands};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_ranking::{
    ContestRankingResult, IgnoreCommand, RankedList, RankedMessage, RankingResultKind, WhyText,
};

/// 11:00:00 on 2026-12-14, a whole second.
const ADDED: i64 = T0 - 60 * MINUTE_MS;

fn base() -> Setup {
    Setup {
        wanted: vec![wanted("K1ABC", ADDED)],
        ..Setup::default()
    }
}

fn period(setup: Setup, message: DecodedMessage) -> RankedList {
    let mut bench = Bench::start(setup);
    bench.period(vec![
        message.snr(WANTED_SNR_DB),
        cq("JA1XYZ", Some("PM95")).snr(-5),
    ])
}

fn wanted_why(entry: &str) -> String {
    format!("{}{entry}{}", WhyText::WANTED_TEXT, WhyText::CLOSE)
}

fn assert_wanted_first(list: &RankedList, content: &str, entry: &str) {
    let r = &list.ranked_messages[0];
    assert_eq!(r.decoded_message.content, content, "{list:#?}");
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::Wanted));
    assert_eq!(r.why.as_deref(), Some(wanted_why(entry).as_str()));
}

fn assert_not_wanted(r: &RankedMessage) {
    assert_ne!(r.result_kind, Some(RankingResultKind::Wanted), "{r:#?}");
}

fn k1abc_cq() -> DecodedMessage {
    cq("K1ABC", Some("FN42"))
}

// Proves: TC-124-001-P
#[test]
fn wanted_station_is_ranked_before_every_other() {
    let list = period(base(), k1abc_cq());
    assert_wanted_first(&list, "CQ K1ABC FN42", "K1ABC");
    let other = ranked(&list, "CQ JA1XYZ PM95");
    assert_eq!(other.rank, Some(1));
    assert_eq!(other.result_kind, Some(RankingResultKind::Candidate));
}

// Factor: wantedEntryForm=pattern
// Proves: TC-124-001-P
#[test]
fn pattern_entry_makes_its_stations_wanted() {
    let setup = Setup {
        wanted: vec![wanted("K1*", ADDED)],
        ..base()
    };
    assert_wanted_first(&period(setup, k1abc_cq()), "CQ K1ABC FN42", "K1*");
}

// Factor: wantedEntryForm=exactAndPattern
// Proves: TC-124-001-P
#[test]
fn of_several_entries_the_callsign_itself_is_named() {
    // In either order of the wanted list.
    for entries in [["K1*", "K1ABC"], ["K1ABC", "K1*"]] {
        let setup = Setup {
            wanted: entries.iter().map(|e| wanted(e, ADDED)).collect(),
            ..base()
        };
        assert_wanted_first(&period(setup, k1abc_cq()), "CQ K1ABC FN42", "K1ABC");
    }
}

// Factor: wantedEntryForm=twoPatterns
// Proves: TC-124-001-E
#[test]
fn of_several_patterns_the_first_in_the_order_of_callsigns_is_named() {
    // In either order of the wanted list.
    for entries in [["K1A*", "K1*"], ["K1*", "K1A*"]] {
        let setup = Setup {
            wanted: entries.iter().map(|e| wanted(e, ADDED)).collect(),
            ..base()
        };
        assert_wanted_first(&period(setup, k1abc_cq()), "CQ K1ABC FN42", "K1*");
    }
}

// Factor: wantedMessage=signoffToOther
// Proves: TC-124-001-P
#[test]
fn signoff_to_another_callsign_can_be_called() {
    for word in ["RR73", "RRR", "73"] {
        let m = std_msg("W1AW", "K1ABC", exch_roger(word));
        let content = m.content.clone();
        assert_wanted_first(&period(base(), m), &content, "K1ABC");
    }
}

// Factor: wantedMessage=callsOwnCallsign
// Proves: TC-124-001-P
#[test]
fn wanted_station_that_calls_the_station_is_wanted() {
    let m = std_msg(SHACK_CALL, "K1ABC", exch_report(-10));
    assert_wanted_first(&period(base(), m), "HB9BLA K1ABC -10", "K1ABC");
}

// Factor: wantedMessage=greyCQ
// Proves: TC-124-001-N
#[test]
fn wanted_station_calling_a_cq_left_to_others_is_grey_without_rank() {
    let list = period(base(), cq_word("ASIA", "K1ABC", Some("FN42")));
    let r = ranked(&list, "CQ ASIA K1ABC FN42");
    assert!(r.grey);
    assert_eq!(r.rank, None);
    assert_not_wanted(r);
}

// Factor: wantedMessage=ignored
// Proves: TC-124-001-N
#[test]
fn ignored_wanted_station_has_no_rank() {
    let mut bench = Bench::start(base());
    bench
        .ranking
        .ignore_command(IgnoreCommand {
            ignore_entry: "K1ABC".into(),
            ignore: true,
        })
        .unwrap();
    let list = bench.period(vec![k1abc_cq()]);
    let r = ranked(&list, "CQ K1ABC FN42");
    assert_eq!(r.rank, None);
    assert_eq!(
        r.why.as_deref(),
        Some(format!("K1ABC{}", WhyText::IGNORED_TEXT).as_str())
    );
}

// Factor: wantedMessage=offBand
// Proves: TC-124-001-N
#[test]
fn wanted_station_off_the_strategys_bands_has_no_rank() {
    let mut setup = base();
    setup.keys.bands = Some(OperatingStrategyBands {
        bands: vec!["40m".into()],
    });
    let list = period(setup, k1abc_cq());
    let r = ranked(&list, "CQ K1ABC FN42");
    assert_eq!(r.rank, None);
    assert_eq!(
        r.why.as_deref(),
        Some(WhyText::BAND_NOT_IN_OPERATING_STRATEGY)
    );
}

// Factor: wantedMessage=offRankingKeysBandsUnderContest, wantedUnderContest=true
// Proves: TC-124-001-N
#[test]
fn wanted_station_off_the_contests_ranking_keys_bands_has_no_rank_and_keeps_its_contest_result() {
    // The contest on 20m, its rankingKeys on 40m only; a QSO with K1ABC on 20m under the
    // contest since its selection (11:00) and before the entry was added (11:45): a duplicate
    // QSO by the count, and K1ABC stays wanted.
    let mut contest = contest(&["20m"]);
    contest.ranking_keys.bands = Some(OperatingStrategyBands {
        bands: vec!["40m".into()],
    });
    let setup = Setup {
        contest: Some(contest),
        wanted: vec![wanted("K1ABC", T0 - 15 * MINUTE_MS)],
        records: vec![rec("K1ABC", Some("20m"), T0_DATE, "113000")
            .grid("FN42")
            .in_contest()],
        ..base()
    };
    let list = period(setup, k1abc_cq());
    let r = ranked(&list, "CQ K1ABC FN42");
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(r.result_kind, None, "{r:#?}");
    assert_eq!(
        r.why.as_deref(),
        Some(WhyText::BAND_NOT_IN_OPERATING_STRATEGY),
        "{r:#?}"
    );
    assert_eq!(
        r.contest_result,
        Some(ContestRankingResult {
            duplicate_qso: true,
            new_multiplier: false,
            points: None,
        }),
        "{r:#?}"
    );
}

// Factor: wantedMessage=a message that cannot be called
// Proves: TC-124-001-N
#[test]
fn wanted_stations_message_that_cannot_be_called_is_ranked_as_any_other() {
    let list = period(base(), std_msg("W1AW", "K1ABC", exch_report(-10)));
    let r = ranked(&list, "W1AW K1ABC -10");
    assert_eq!(r.rank, None);
    assert_eq!(r.why.as_deref(), Some(WhyText::NOT_CQ));

    let setup = Setup {
        wanted: vec![wanted("K1ABC/R", ADDED)],
        ..base()
    };
    let list = period(setup, cq("K1ABC/R", None));
    let r = ranked(&list, "CQ K1ABC/R");
    assert_eq!(r.rank, None);
    assert_eq!(r.why.as_deref(), Some(WhyText::CALLSIGN_GUARD));
}

// Factor: wantedMessage=a line after the wanted line fails
// Proves: TC-124-001-E
#[test]
fn every_test_after_the_wanted_line_leaves_it_its_rank() {
    type Prepare = fn(&mut Setup);
    let rows: [(&str, Prepare, DecodedMessage); 2] = [
        (
            "DXCCEntity list",
            |s| {
                s.keys.dxcc_entities.excluded = vec![DXCCEntityEntry {
                    kind: DXCCEntityEntryKind::Prefix,
                    value: "K".into(),
                    bands: None,
                }]
            },
            k1abc_cq(),
        ),
        (
            "callers not first",
            |s| s.keys.calling_stations_first = false,
            std_msg(SHACK_CALL, "K1ABC", exch_report(-10)),
        ),
    ];
    for (name, prepare, message) in rows {
        let mut setup = base();
        prepare(&mut setup);
        let content = message.content.clone();
        let list = period(setup, message);
        let r = ranked(&list, &content);
        assert_eq!(
            r.result_kind,
            Some(RankingResultKind::Wanted),
            "{name}: {r:#?}"
        );
        assert_eq!(r.rank, Some(0), "{name}");
    }
}

/// The SNR `period` gives the wanted station's message.
const WANTED_SNR_DB: i32 = -20;

// Factor: wantedMessage=cqBelowMinimum
// Proves: TC-124-001-N
#[test]
fn wanted_stations_cq_below_the_minimum_is_ranked_as_any_other_without_rank() {
    let mut setup = base();
    setup.keys.minimum_snr_db = Some(WANTED_SNR_DB + 1);
    let list = period(setup, k1abc_cq());
    let r = ranked(&list, "CQ K1ABC FN42");
    assert_not_wanted(r);
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(r.why.as_deref(), Some(WhyText::BELOW_MIN_SNR), "{r:#?}");
}

// Factor: wantedMessage=a CQ with an SNR at the minimum
// Proves: TC-124-001-E
#[test]
fn wanted_stations_cq_at_the_minimum_is_wanted() {
    let mut setup = base();
    setup.keys.minimum_snr_db = Some(WANTED_SNR_DB);
    assert_wanted_first(&period(setup, k1abc_cq()), "CQ K1ABC FN42", "K1ABC");
}

// Factor: wantedMessage=callsOwnCallsignBelowMinimum
// Proves: TC-124-001-P
#[test]
fn wanted_station_that_calls_the_station_below_the_minimum_is_wanted() {
    let mut setup = base();
    setup.keys.minimum_snr_db = Some(WANTED_SNR_DB + 1);
    let m = std_msg(SHACK_CALL, "K1ABC", exch_report(-10));
    assert_wanted_first(&period(setup, m), "HB9BLA K1ABC -10", "K1ABC");
}

// Factor: wantedLog=loggedBeforeAdded
// Proves: TC-124-001-P
#[test]
fn qso_that_ended_a_second_before_the_entry_was_added_keeps_the_station_wanted() {
    let list = period(
        with_qso(k1abc_from("105800").ended(T0_DATE, "105959")),
        k1abc_cq(),
    );
    assert_wanted_first(&list, "CQ K1ABC FN42", "K1ABC");
}

/// A QSO with K1ABC that started on 2026-12-14 at this time; the record names no end.
fn k1abc_from(time_on: &str) -> ShackLogRecord {
    rec("K1ABC", Some("40m"), T0_DATE, time_on)
}

fn with_qso(record: ShackLogRecord) -> Setup {
    Setup {
        records: vec![record],
        ..base()
    }
}

// Factor: wantedLog=startedBeforeEndedAfter
// Proves: TC-124-001-P
#[test]
fn qso_that_started_before_and_ended_at_the_second_of_the_adding_ends_wanted() {
    let setup = with_qso(k1abc_from("105800").ended(T0_DATE, "110000"));
    assert_not_wanted(ranked(&period(setup, k1abc_cq()), "CQ K1ABC FN42"));
}

// Factor: wantedLog=withoutEndStartedAfter
// Proves: TC-124-001-P
#[test]
fn record_without_an_end_that_started_after_the_adding_ends_wanted() {
    let setup = with_qso(k1abc_from("113000"));
    assert_not_wanted(ranked(&period(setup, k1abc_cq()), "CQ K1ABC FN42"));
}

// Factor: wantedLog=withoutEndStartedBefore
// Proves: TC-124-001-P
#[test]
fn record_without_an_end_that_started_before_the_adding_keeps_the_station_wanted() {
    let setup = with_qso(k1abc_from("105959"));
    assert_wanted_first(&period(setup, k1abc_cq()), "CQ K1ABC FN42", "K1ABC");
}

// Factor: wantedLog=loggedAfterAdded
// Proves: TC-124-001-P
#[test]
fn qso_logged_after_the_entry_was_added_ends_wanted() {
    let setup = Setup {
        records: vec![k1abc_from("113000").ended(T0_DATE, "113130").ft4()],
        ..base()
    };
    let list = period(setup, k1abc_cq());
    let r = ranked(&list, "CQ K1ABC FN42");
    assert_not_wanted(r);
    assert_eq!(
        r.result_kind,
        Some(RankingResultKind::Candidate),
        "ranked as any other"
    );
}

// Factor: wantedLog=a record without an end that starts at the second of addedUTCMs
// Proves: TC-124-001-E
#[test]
fn record_without_an_end_that_started_at_the_second_of_the_adding_ends_wanted() {
    let setup = with_qso(k1abc_from("110000"));
    assert_not_wanted(ranked(&period(setup, k1abc_cq()), "CQ K1ABC FN42"));
}

// Factor: wantedUnderContest=true
// Proves: TC-124-001-P
#[test]
fn wanted_station_is_ranked_first_under_a_contest_too() {
    let setup = Setup {
        contest: Some(contest(&["20m"])),
        ..base()
    };
    let list = period(setup, k1abc_cq());
    assert_wanted_first(&list, "CQ K1ABC FN42", "K1ABC");
    assert_eq!(ranked(&list, "CQ JA1XYZ PM95").rank, Some(1));
}
