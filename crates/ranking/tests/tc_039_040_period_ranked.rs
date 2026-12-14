//! TC-039-040 'Each period's decoded messages ranked', verifying CL-039-02.
//!
//! Base run: an operating strategy selected whose bands hold the station's band 20m; a standard
//! CQ given in the period; every message of the span kept; nothing changes meanwhile.

mod common;

use common::*;
use wstx_ranking::settings::{
    DXCCEntityEntry, DXCCEntityEntryKind, OperatingStrategyBands, RankingKeys,
};
use wstx_ranking::{
    BandPictureAttribute, DXpeditionAddressee, RankedList, RankingResultKind, SettingsAttribute,
    StationAttribute, WhyText, WorkedBeforeAttribute,
};

fn bands(b: &[&str]) -> Option<OperatingStrategyBands> {
    Some(OperatingStrategyBands {
        bands: b.iter().map(|s| s.to_string()).collect(),
    })
}

/// The base: the strategy's bands hold the station's band.
fn base() -> Setup {
    Setup {
        keys: RankingKeys {
            bands: bands(&["20m", "40m"]),
            ..strategy_keys()
        },
        ..Setup::default()
    }
}

fn base_contest(contest_bands: &[&str]) -> Setup {
    Setup {
        contest: Some(contest(contest_bands)),
        ..base()
    }
}

// Proves: TC-039-040-P
#[test]
fn period_decoded_gives_one_ranked_list_of_its_messages() {
    let mut bench = Bench::start(base());
    let cq = bench.give(cq("K1ABC", Some("FN42")));
    let period = bench.period_decoded();
    let list = bench.end_period();

    let lists = bench.lists();
    assert_eq!(lists.len(), 1, "one RankedList for the PeriodDecoded");
    assert_eq!(list.period_decoded, period);
    assert!(!list.off_band);
    assert_eq!(list.tally, None, "no tally under a strategy");
    assert_eq!(list.ranked_messages.len(), 1);
    let r = &list.ranked_messages[0];
    assert_eq!(r.decoded_message, cq);
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate));
    assert_eq!(r.dxpedition_addressee, None);
}

// Factor: span=firstNumber up to nextNumber
// Proves: TC-039-040-E
#[test]
fn list_holds_the_span_from_first_number_up_to_not_including_next_number() {
    let mut bench = Bench::start(base());
    bench.give(cq("DL1ABC", Some("JO51")));
    bench.end_period();
    let first = bench.give(cq("K1ABC", Some("FN42")));
    let last = bench.give(cq("JA1XYZ", Some("PM95")));
    let period = bench.period_decoded();
    assert_eq!(period.first_number, first.message_number);
    // A message given before the PeriodDecoded whose number is its nextNumber.
    let beyond = bench.give(cq("PY1ABC", Some("GG66")));
    assert_eq!(beyond.message_number, period.next_number);
    bench.ranking.period_decoded(period);
    let list = bench.last_list();
    assert_eq!(list.period_decoded, period);
    let contents: Vec<String> = list
        .ranked_messages
        .iter()
        .map(|r| r.decoded_message.content.clone())
        .collect();
    assert_eq!(contents.len(), 2, "{contents:?}");
    assert!(contents.contains(&first.content));
    assert!(contents.contains(&last.content));
}

// Factor: trigger=setsChanged
// Proves: TC-039-040-P
#[test]
fn worked_set_change_ranks_the_latest_period_again() {
    let mut bench = Bench::start(base());
    bench.give(cq("K1ABC", Some("FN42")));
    let list = bench.end_period();
    assert_eq!(list.ranked_messages[0].rank, Some(0));

    bench.log(WorkedBeforeAttribute::Records, |l| {
        l.records.push(rec("K1ABC", Some("20m"), T0_DATE, "110000"));
    });

    let lists = bench.lists();
    assert_eq!(lists.len(), 2, "the RankedList is given again");
    let again = &lists[1];
    assert_eq!(again.period_decoded, list.period_decoded);
    assert_eq!(again.ranked_messages.len(), 1);
    assert_eq!(again.ranked_messages[0].rank, None);
    assert_eq!(
        again.ranked_messages[0].why.as_deref(),
        Some(WhyText::WORKED)
    );
}

// Factor: selectionKind=contestSelected
// Proves: TC-039-040-P
#[test]
fn under_a_contest_the_list_ranks_by_the_contest_and_carries_its_tally() {
    let mut bench = Bench::start(base_contest(&["20m", "40m"]));
    let list = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    assert!(!list.off_band);
    assert!(list.tally.is_some(), "a tally while the shack log is ready");
    let r = &list.ranked_messages[0];
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate));
    assert!(r.contest_result.is_some());
}

// Factor: stationBand=offStrategyBands
// Proves: TC-039-040-P
#[test]
fn off_the_strategys_bands_the_list_is_off_band_and_ranks_none() {
    let mut setup = base();
    setup.keys.bands = bands(&["40m"]);
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![cq("K1ABC", Some("FN42")), cq("JA1XYZ", Some("PM95"))]);
    assert!(list.off_band);
    for r in &list.ranked_messages {
        assert_eq!(r.rank, None);
        assert_eq!(
            r.why.as_deref(),
            Some(WhyText::BAND_NOT_IN_OPERATING_STRATEGY)
        );
    }
}

// Factor: selectionKind=contestSelected, stationBand=offContestBands
// Proves: TC-039-040-P
#[test]
fn off_the_contests_bands_the_list_is_off_band_and_ranks_none() {
    let mut bench = Bench::start(base_contest(&["40m"]));
    let list = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    assert!(list.off_band);
    let r = &list.ranked_messages[0];
    assert_eq!(r.rank, None);
    assert_eq!(r.why.as_deref(), Some(WhyText::BAND_NOT_IN_CONTEST));
}

// Factor: stationBand=band unknown
// Proves: TC-039-040-E
#[test]
fn unknown_band_under_a_strategy_with_bands_is_off_band() {
    let mut setup = base();
    setup.band = None;
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![cq("K1ABC", Some("FN42"))]);
    assert!(list.off_band);
    assert_eq!(list.ranked_messages[0].rank, None);
    assert_eq!(
        list.ranked_messages[0].why.as_deref(),
        Some(WhyText::UNKNOWN_BAND)
    );
}

// Factor: stationBand=band unknown, rankingKeys.bands=absent
// Proves: TC-039-040-E
#[test]
fn strategy_without_bands_is_never_off_band_also_with_unknown_band() {
    let mut setup = base();
    setup.keys.bands = None;
    setup.band = None;
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![cq("K1ABC", Some("FN42"))]);
    assert!(!list.off_band);
}

// Factor: messageForm=nonstandardCallsign
// Proves: TC-039-040-P
#[test]
fn nonstandard_callsign_cq_is_ranked() {
    let mut bench = Bench::start(base());
    let list = bench.period(vec![nonstandard_cq("PJ4/K1ABC")]);
    assert_eq!(list.ranked_messages.len(), 1);
    assert_eq!(list.ranked_messages[0].rank, Some(0));
    assert_eq!(
        list.ranked_messages[0].result_kind,
        Some(RankingResultKind::Candidate)
    );
}

// Factor: messageForm=dxpedition, neither callsign the shack's
// Proves: TC-039-040-P
#[test]
fn dxpedition_message_has_two_ranked_messages_the_first_callsigns_first() {
    let mut bench = Bench::start(base());
    let m = dxpedition("K1ABC", "JA1XYZ", "KH1/KH7Z", -12);
    let list = bench.period(vec![m.clone()]);
    assert_eq!(
        list.ranked_messages.len(),
        2,
        "two RankedMessages for a DXpedition message"
    );
    assert_eq!(
        list.ranked_messages[0].dxpedition_addressee,
        Some(DXpeditionAddressee::FirstCallsign)
    );
    assert_eq!(
        list.ranked_messages[1].dxpedition_addressee,
        Some(DXpeditionAddressee::SecondCallsign)
    );
    for r in &list.ranked_messages {
        assert_eq!(r.decoded_message.content, m.content);
        assert_eq!(r.rank, None, "no CQ without treat73AsCQ");
        assert_eq!(r.why.as_deref(), Some(WhyText::NOT_CQ));
    }
}

// Factor: messageForm=dxpedition, the shack's callsign as the second callsign,
// stationBand=offStrategyBands
// Proves: TC-039-040-P
#[test]
fn dxpedition_message_to_the_shack_as_second_callsign_puts_that_ranked_message_first() {
    let mut setup = base();
    setup.keys.bands = bands(&["40m"]);
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![dxpedition("K1ABC", SHACK_CALL, "KH1/KH7Z", -12)]);
    assert_eq!(list.ranked_messages.len(), 2, "{list:#?}");
    for r in &list.ranked_messages {
        assert_eq!(r.rank, None, "{r:#?}");
        assert_eq!(
            r.why.as_deref(),
            Some(WhyText::BAND_NOT_IN_OPERATING_STRATEGY)
        );
    }
    let addressees: Vec<_> = list
        .ranked_messages
        .iter()
        .map(|r| r.dxpedition_addressee)
        .collect();
    assert_eq!(
        addressees,
        vec![
            Some(DXpeditionAddressee::SecondCallsign),
            Some(DXpeditionAddressee::FirstCallsign)
        ]
    );
}

// Factor: messageForm=filledHash
// Proves: TC-039-040-P
#[test]
fn filled_hashed_callsign_names_the_other_station() {
    let mut bench = Bench::start(base());
    let m = std_fields(call(SHACK_CALL), hash_filled("JA1XYZ"), exch_report(-10));
    let list = bench.period(vec![m]);
    let r = &list.ranked_messages[0];
    assert_eq!(
        r.rank,
        Some(0),
        "a station that calls the station, callers ranked"
    );
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
}

// Factor: messageForm=unresolvedHash
// Proves: TC-039-040-P
#[test]
fn unresolved_hashed_callsign_names_no_station_and_has_no_rank() {
    let mut bench = Bench::start(base());
    let m = std_fields(call(SHACK_CALL), hash_unresolved(), exch_report(-10));
    let list = bench.period(vec![m]);
    assert_eq!(list.ranked_messages.len(), 1, "it has its RankedMessage");
    let r = &list.ranked_messages[0];
    assert_eq!(r.rank, None);
    assert_eq!(r.result_kind, None);
    assert!(!r.grey);
    assert_eq!(r.why.as_deref(), Some(NO_OTHER_STATION), "{r:#?}");
}

// Factor: messageForm=freeText
// Proves: TC-039-040-P
#[test]
fn message_of_no_station_has_a_ranked_message_without_rank_whatever_its_family() {
    for m in [
        free_text("TNX BOB 73 GL"),
        telemetry("0123456789ABCDEF01"),
        wspr("K1ABC FN42 37"),
    ] {
        let mut bench = Bench::start(base());
        let list = bench.period(vec![m.clone()]);
        assert_eq!(list.ranked_messages.len(), 1, "{m:?}");
        let r = &list.ranked_messages[0];
        assert_eq!(r.rank, None, "{m:?}");
        assert!(!r.grey);
        assert_eq!(r.why.as_deref(), Some(NO_OTHER_STATION), "{m:?}");
    }
}

/// Ranks one CQ in a period, drops it by `drop`, changes the worked set and returns the period's
/// first RankedList and the one given again.
fn ranked_then_dropped(drop: fn(&mut Bench)) -> (RankedList, RankedList) {
    let mut bench = Bench::start(base());
    bench.give(cq("K1ABC", Some("FN42")));
    let list = bench.end_period();
    assert_eq!(list.ranked_messages.len(), 1);
    drop(&mut bench);
    bench.log(WorkedBeforeAttribute::Records, |l| {
        l.records.push(rec("W1AW", Some("20m"), T0_DATE, "110000"));
    });
    assert_eq!(bench.lists().len(), 2, "the RankedList is given again");
    (list, bench.last_list())
}

// Factor: spanKept=newSourceAfterPeriodDecoded, trigger=setsChanged
// Proves: TC-039-040-E
#[test]
fn after_a_new_source_the_list_given_again_names_the_period_and_holds_nothing() {
    let (list, again) = ranked_then_dropped(|b| b.new_source());
    assert_eq!(again.period_decoded, list.period_decoded);
    assert!(again.ranked_messages.is_empty(), "{again:#?}");
}

// Factor: spanKept=receiveNotReadyAfterPeriodDecoded, trigger=setsChanged
// Proves: TC-039-040-E
#[test]
fn after_receive_becomes_not_ready_the_list_given_again_names_the_period_and_holds_nothing() {
    let (list, again) = ranked_then_dropped(|b| {
        b.band_picture(BandPictureAttribute::ReceiveReady, |p| {
            p.receive_ready = false
        })
    });
    assert_eq!(again.period_decoded, list.period_decoded);
    assert!(again.ranked_messages.is_empty(), "{again:#?}");
}

// Factor: spanKept=newSourceAfterPeriodDecoded, trigger=setsChanged, a message of the new
// source numbered inside the dropped span ('CL-007-01': each source numbers from 0)
// Proves: TC-039-040-E
#[test]
fn after_a_new_source_a_message_numbered_inside_the_old_span_is_not_in_the_list_given_again() {
    let mut bench = Bench::start(base());
    bench.give(cq("K1ABC", Some("FN42")));
    bench.give(cq("DL1ABC", Some("JO51")));
    let list = bench.end_period();
    assert_eq!(list.ranked_messages.len(), 2);
    bench.new_source();
    let of_new_source = bench.give(cq("JA1XYZ", Some("PM95")));
    assert!(
        (list.period_decoded.first_number..list.period_decoded.next_number)
            .contains(&of_new_source.message_number),
        "the new source's message is numbered inside the old span"
    );
    bench.log(WorkedBeforeAttribute::Records, |l| {
        l.records.push(rec("W1AW", Some("20m"), T0_DATE, "110000"));
    });
    let again = bench.last_list();
    assert_eq!(bench.lists().len(), 2);
    assert_eq!(again.period_decoded, list.period_decoded);
    assert!(again.ranked_messages.is_empty(), "{again:#?}");
}

// Factor: spanKept=givenBeforeNewSource
// Proves: TC-039-040-N
#[test]
fn message_given_before_the_latest_new_source_has_no_ranked_message() {
    let mut bench = Bench::start(base());
    let before = bench.give(cq("K1ABC", Some("FN42")));
    bench.new_source();
    let of_new_source = bench.give(cq("JA1XYZ", Some("PM95")));
    let period = bench.period_decoded();
    let span = period.first_number..period.next_number;
    assert!(
        span.contains(&before.message_number) && span.contains(&of_new_source.message_number),
        "both numbers lie in the span"
    );
    let list = bench.end_period();
    assert_eq!(list.ranked_messages.len(), 1, "{list:#?}");
    assert_eq!(list.ranked_messages[0].decoded_message, of_new_source);
}

// Factor: spanKept=receiveNotReady
// Proves: TC-039-040-N
#[test]
fn message_given_while_receive_was_not_ready_has_no_ranked_message() {
    let mut setup = base();
    setup.receive_ready = false;
    let mut bench = Bench::start(setup);
    bench.give(cq("K1ABC", Some("FN42")));
    bench.band_picture(BandPictureAttribute::ReceiveReady, |p| {
        p.receive_ready = true
    });
    let kept = bench.give(cq("JA1XYZ", Some("PM95")));
    let list = bench.end_period();
    assert_eq!(list.ranked_messages.len(), 1, "{list:#?}");
    assert_eq!(list.ranked_messages[0].decoded_message, kept);
}

// Factor: meanwhile=keysChanged
// Proves: TC-039-040-P
#[test]
fn changed_keys_count_from_the_next_evaluation_as_the_settings_hold_them() {
    let mut bench = Bench::start(base());
    let first = bench.period(vec![cq("K1ABC", Some("FN42")).snr(-12)]);
    assert_eq!(first.ranked_messages[0].rank, Some(0));

    // The settings change the selected strategy's keys; the station's copy of the selection
    // stays as it was: the keys are those the settings hold.
    bench.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0].ranking_keys.minimum_snr_db = Some(-5);
    });
    let next = bench.period(vec![cq("K1ABC", Some("FN42")).snr(-12)]);
    assert_eq!(next.ranked_messages[0].rank, None);
    assert_eq!(
        next.ranked_messages[0].why.as_deref(),
        Some(WhyText::BELOW_MIN_SNR)
    );
}

// Factor: meanwhile=keysChanged, selectionKind=contestSelected
// Proves: TC-039-040-P
#[test]
fn changed_keys_of_the_selected_contest_count_from_the_next_evaluation() {
    let mut bench = Bench::start(base_contest(&["20m", "40m"]));
    // A second contest stands before the selected one in the settings, its keys unchanged.
    let mut other = contest(&["20m", "40m"]);
    other.id = "OTHERC".into();
    other.name = "Other contest".into();
    bench.settings(SettingsAttribute::Contests, |s| s.contests.insert(0, other));
    let first = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    assert_eq!(first.ranked_messages[0].rank, Some(0));

    // The settings change the selected contest's keys; the station's copy of the selection
    // stays as it was: the keys are those the settings hold for the selected contest.
    bench.settings(SettingsAttribute::Contests, |s| {
        let selected = s
            .contests
            .iter_mut()
            .find(|c| c.name == CONTEST_NAME)
            .expect("the selected contest in the settings");
        selected.ranking_keys.dxcc_entities.excluded = vec![DXCCEntityEntry {
            kind: DXCCEntityEntryKind::Prefix,
            value: "JA".into(),
            bands: None,
        }];
    });
    let next = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    let r = &next.ranked_messages[0];
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(r.why.as_deref(), Some(WhyText::DXCC_ENTITY_LIST));
}

// Factor: stationBand=band changed to one off the strategy's bands
// Proves: TC-039-040-E
#[test]
fn band_read_at_the_evaluation_decides_off_band() {
    let mut bench = Bench::start(base());
    bench.period(vec![cq("K1ABC", Some("FN42"))]);
    bench.station(StationAttribute::Band, |s| s.band = Some("15m".into()));
    let list = bench.period(vec![cq("K1ABC", Some("FN42"))]);
    assert!(list.off_band);
}
