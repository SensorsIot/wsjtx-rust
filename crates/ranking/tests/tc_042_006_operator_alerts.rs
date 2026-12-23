//! TC-042-006 'OperatorAlerts recorded, kept and cleared', verifying CL-042-04.
//!
//! Base run: the test strategy with the sound bell is selected; a CQ of JA1XYZ, a candidate, is
//! given once on 20m in FT8; the history is not cleared, not full, and the selection stays.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{Continent, OperatingMode, OperatorAlertSound, RegionKind};
use wsjt_rust_ranking::{
    ClearOperatorAlerts, IgnoreCommand, OperatorAlertEntry, RankingLimits, RankingRefusalReason,
    RankingRefused, RankingRequest, SettingsAttribute, StationAttribute,
};

fn ja_cq() -> DecodedMessage {
    cq("JA1XYZ", Some("PM95")).snr(-12)
}

fn ja_calls() -> DecodedMessage {
    std_msg(SHACK_CALL, "JA1XYZ", exch_report(-10)).snr(-12)
}

fn history(bench: &Bench) -> Vec<OperatorAlertEntry> {
    bench.ranking.operator_alert_history().to_vec()
}

/// Gives the message alone, as the band picture gives it, and returns the history.
fn alerts(setup: Setup, message: DecodedMessage) -> Vec<OperatorAlertEntry> {
    let mut bench = Bench::start(setup);
    bench.give(message);
    history(&bench)
}

fn ignoring(entry: &str) -> Bench {
    let mut bench = Bench::new();
    bench
        .ranking
        .ignore_command(IgnoreCommand {
            ignore_entry: entry.into(),
            ignore: true,
        })
        .unwrap();
    bench
}

// Proves: TC-042-006-P
#[test]
fn candidate_records_one_operator_alert_with_what_the_message_says() {
    let mut bench = Bench::new();
    bench.give(ja_cq());
    let expected = OperatorAlertEntry {
        id: 1,
        period_start_ms: T0,
        callsign: "JA1XYZ".into(),
        message_text: "CQ JA1XYZ PM95".into(),
        selection_name: STRATEGY_NAME.into(),
        band: Some("20m".into()),
        operating_mode: OperatingMode::Ft8,
        calls_own_station: false,
        snr_db: -12,
        dxcc_entity_name: Some("Japan".into()),
        sound: Some(OperatorAlertSound::Bell),
    };
    assert_eq!(history(&bench), vec![expected]);
}

// Factor: alertSelection=soundOff
// Proves: TC-042-006-P
#[test]
fn without_a_sound_the_alert_is_recorded_without_one() {
    let h = alerts(
        Setup {
            sound: None,
            ..Setup::default()
        },
        ja_cq(),
    );
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].sound, None);
}

// Factor: alertSelection=contestNewMultiplier
// Proves: TC-042-006-P
#[test]
fn under_a_contest_a_candidate_with_a_new_multiplier_alerts() {
    let setup = Setup {
        contest: Some(contest(&["20m"])),
        ..Setup::default()
    };
    let h = alerts(setup, ja_cq());
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].selection_name, CONTEST_NAME);
    assert_eq!(h[0].sound, Some(OperatorAlertSound::Chime));
}

// Factor: alertSelection=contestNoNewMultiplier
// Proves: TC-042-006-N
#[test]
fn under_a_contest_a_candidate_without_a_new_multiplier_does_not_alert() {
    let setup = Setup {
        contest: Some(contest(&["20m"])),
        records: vec![rec("JA2ABC", Some("20m"), T0_DATE, "113000")
            .grid("PM96")
            .in_contest()],
        ..Setup::default()
    };
    assert!(alerts(setup, ja_cq()).is_empty());
}

// Factor: alertResult=notCandidate
// Proves: TC-042-006-N
#[test]
fn message_without_a_rank_a_grey_cq_or_an_ignored_station_does_not_alert() {
    let worked = Setup {
        records: vec![rec("JA1XYZ", Some("20m"), "20250101", "120000")],
        ..Setup::default()
    };
    assert!(alerts(worked, ja_cq()).is_empty());
    assert!(alerts(Setup::default(), cq_word("ASIA", "JA1XYZ", Some("PM95"))).is_empty());
    assert!(alerts(Setup::default(), free_text("TNX 73 GL")).is_empty());
    let mut bench = ignoring("JA1XYZ");
    bench.give(ja_cq());
    assert!(history(&bench).is_empty());
}

// Factor: alertResult=wanted
// Proves: TC-042-006-P
#[test]
fn wanted_station_alerts() {
    let mut setup = Setup {
        wanted: vec![wanted("JA1XYZ", T0 - 60 * MINUTE_MS)],
        ..Setup::default()
    };
    // Also while a filter line would halt it: JA1XYZ is of no continent selected. Not the
    // minimum SNR, below which a wanted CQ has no rank (CL-124-02).
    setup.keys.region = Some(RegionKind::Selected);
    setup.keys.region_continents = vec![Continent::Na];
    let h = alerts(setup, ja_cq());
    assert_eq!(h.len(), 1);
    assert!(!h[0].calls_own_station);
}

// Factor: alertResult=callsOwnStation
// Proves: TC-042-006-P
#[test]
fn station_that_calls_the_station_rings() {
    let h = alerts(Setup::default(), ja_calls());
    assert_eq!(h.len(), 1);
    assert!(h[0].calls_own_station);
    assert_eq!(h[0].sound, Some(OperatorAlertSound::OldPhone));
    assert_eq!(h[0].callsign, "JA1XYZ");
}

/// The alerts of JA1XYZ's RR73 to the station while the unlogged QSO with this station is kept.
fn rr73_while_kept(callsign: &str) -> Vec<OperatorAlertEntry> {
    let setup = Setup {
        kept_callsigns: vec![callsign.into()],
        ..Setup::default()
    };
    alerts(setup, std_msg(SHACK_CALL, "JA1XYZ", exch_roger("RR73")))
}

// Factor: alertResult=rr73OfKept
// Proves: TC-042-006-P
#[test]
fn rr73_of_a_station_whose_unlogged_qso_is_kept_rings() {
    let h = rr73_while_kept("JA1XYZ");
    assert_eq!(h.len(), 1, "{h:#?}");
    assert!(h[0].calls_own_station);
    assert_eq!(h[0].sound, Some(OperatorAlertSound::OldPhone));
}

// Factor: alertResult=rr73OfNotKept
// Proves: TC-042-006-N
#[test]
fn rr73_of_a_station_not_kept_causes_no_alert() {
    let h = rr73_while_kept("K1ABC");
    assert!(h.is_empty(), "{h:#?}");
}

// Factor: alertResult=callsOwnStation, whatever is selected and whatever its RankedMessage
// Proves: TC-042-006-E
#[test]
fn ring_keeps_its_sound_and_rings_without_a_rank() {
    let h = alerts(
        Setup {
            sound: None,
            ..Setup::default()
        },
        ja_calls(),
    );
    assert_eq!(h[0].sound, Some(OperatorAlertSound::OldPhone));

    let mut setup = Setup::default();
    setup.keys.calling_stations_first = false;
    let h = alerts(setup, ja_calls());
    assert_eq!(h.len(), 1);
    assert!(h[0].calls_own_station);

    let worked = Setup {
        records: vec![rec("JA1XYZ", Some("20m"), "20250101", "120000")],
        ..Setup::default()
    };
    assert_eq!(alerts(worked, ja_calls()).len(), 1);
}

// Factor: alertResult=callsFromQSOOtherStation
// Proves: TC-042-006-N
#[test]
fn the_other_station_of_the_qso_does_not_ring() {
    let setup = Setup {
        other_callsign: Some("JA1XYZ".into()),
        ..Setup::default()
    };
    assert!(alerts(setup, ja_calls()).is_empty());
}

// Factor: alertResult=ignoredCallsOwnStation
// Proves: TC-042-006-N
#[test]
fn ignored_station_does_not_ring() {
    let mut bench = ignoring("JA*");
    bench.give(ja_calls());
    assert!(history(&bench).is_empty());
}

// Factor: alertResult=dxpeditionRR73ToShack
// Proves: TC-042-006-N
#[test]
fn dxpedition_rr73_to_the_shack_does_not_ring() {
    let h = alerts(
        Setup::default(),
        dxpedition(SHACK_CALL, "K1ABC", "KH1/KH7Z", -12),
    );
    assert!(h.is_empty(), "{h:#?}");
}

// Factor: alertResult=dxpeditionReportToShack
// Proves: TC-042-006-P
#[test]
fn dxpedition_report_to_the_shack_rings_and_its_rr73_to_another_causes_no_alert() {
    // As a CQ the RR73 to K1ABC, the second of the two RankedMessages, would be a candidate.
    let mut setup = Setup::default();
    setup.keys.treat73_as_cq = Some(true);
    let h = alerts(setup, dxpedition("K1ABC", SHACK_CALL, "KH1/KH7Z", -12));
    assert_eq!(h.len(), 1, "{h:#?}");
    assert!(h[0].calls_own_station);
    assert_eq!(h[0].callsign, "KH1/KH7Z");
}

// Factor: alertResult=dxpeditionToOthersAsCQ
// Proves: TC-042-006-P
#[test]
fn dxpedition_to_others_is_judged_by_its_rr73_to_the_first_callsign() {
    // The other of the two, the report to JA1XYZ, is never a candidate.
    let mut setup = Setup::default();
    setup.keys.treat73_as_cq = Some(true);
    let mut bench = Bench::start(setup);
    bench.give(dxpedition("K1ABC", "JA1XYZ", "KH1/KH7Z", -12));
    let h = history(&bench);
    assert_eq!(h.len(), 1, "{h:#?}");
    assert!(!h[0].calls_own_station);
}

/// Gives the message at T0 and again in the period that starts `later_ms` after, on `band`.
fn twice(setup: Setup, message: DecodedMessage, later_ms: i64, band: Option<&str>) -> usize {
    let mut bench = Bench::start(setup);
    bench.give(message.clone());
    bench.end_period();
    bench.skip_to(T0 + later_ms);
    let band = band.map(|b| b.to_string());
    bench.station(StationAttribute::Band, |s| s.band = band);
    bench.give(message);
    history(&bench).len()
}

// Factor: alertRepeat=sameCallsignBandWithin
// Proves: TC-042-006-P
#[test]
fn candidate_alerts_once_for_a_callsign_and_band_within_the_dedupe_time() {
    let within = RankingLimits::OPERATOR_ALERT_DEDUPE_MINUTES * MINUTE_MS - PERIOD_MS;
    assert_eq!(twice(Setup::default(), ja_cq(), within, Some("20m")), 1);
}

// Factor: alertRepeat=sameCallsignBandWithin, at the dedupe time and on another band
// Proves: TC-042-006-E
#[test]
fn candidate_alerts_again_at_the_dedupe_time_or_on_another_band() {
    let dedupe = RankingLimits::OPERATOR_ALERT_DEDUPE_MINUTES * MINUTE_MS;
    assert_eq!(twice(Setup::default(), ja_cq(), dedupe, Some("20m")), 2);
    assert_eq!(twice(Setup::default(), ja_cq(), PERIOD_MS, Some("40m")), 2);
}

// Factor: alertRepeat=sameCallsignBandWithin on an unknown band
// Proves: TC-042-006-E
#[test]
fn unknown_band_counts_as_a_band_of_its_own() {
    let mut setup = Setup {
        band: None,
        ..Setup::default()
    };
    setup.keys.worked_before_thing.clear();
    // Unknown band twice: once; then on 20m: again.
    let mut bench = Bench::start(setup);
    bench.give(ja_cq());
    bench.end_period();
    bench.give(ja_cq());
    bench.end_period();
    assert_eq!(history(&bench).len(), 1);
    assert_eq!(history(&bench)[0].band, None, "absent while unknown");
    bench.station(StationAttribute::Band, |s| s.band = Some("20m".into()));
    bench.give(ja_cq());
    assert_eq!(history(&bench).len(), 2);
}

// Factor: alertResult=wanted, alertRepeat=wantedWithin
// Proves: TC-042-006-P
#[test]
fn wanted_station_alerts_whenever_it_is_ranked() {
    let setup = Setup {
        wanted: vec![wanted("JA1XYZ", T0 - 60 * MINUTE_MS)],
        ..Setup::default()
    };
    assert_eq!(twice(setup, ja_cq(), PERIOD_MS, Some("20m")), 2);
}

// Factor: alertResult=callsOwnStation, alertRepeat=ringAgain
// Proves: TC-042-006-P
#[test]
fn each_call_of_the_station_rings() {
    assert_eq!(
        twice(Setup::default(), ja_calls(), PERIOD_MS, Some("20m")),
        2
    );
}

// Factor: alertRepeat=sameCallsignBandWithin, the second period before the first
// Proves: TC-042-006-E
#[test]
fn candidate_of_an_earlier_period_than_its_alert_does_not_alert_again() {
    // The difference is minus the dedupe time: negative, so less than the dedupe time.
    let dedupe = RankingLimits::OPERATOR_ALERT_DEDUPE_MINUTES * MINUTE_MS;
    assert_eq!(twice(Setup::default(), ja_cq(), -dedupe, Some("20m")), 1);
}

// Factor: alertRepeat=candidateAfterRing
// Proves: TC-042-006-N
#[test]
fn candidate_after_its_ring_on_the_band_does_not_alert() {
    let mut bench = Bench::new();
    bench.give(ja_calls());
    bench.end_period();
    assert_eq!(history(&bench).len(), 1, "the ring");
    bench.give(ja_cq());
    let h = history(&bench);
    assert_eq!(h.len(), 1, "{h:#?}");
    assert!(h[0].calls_own_station);
}

// Factor: alertRepeat=candidateAfterWanted
// Proves: TC-042-006-N
#[test]
fn candidate_after_its_wanted_alert_on_the_band_does_not_alert() {
    let mut bench = Bench::start(Setup {
        wanted: vec![wanted("JA1XYZ", T0 - 60 * MINUTE_MS)],
        ..Setup::default()
    });
    bench.give(ja_cq());
    bench.end_period();
    assert_eq!(history(&bench).len(), 1, "the wanted alert");
    bench.settings(SettingsAttribute::WantedList, |s| s.wanted_list.clear());
    bench.give(ja_cq());
    assert_eq!(history(&bench).len(), 1, "{:#?}", history(&bench));
}

// Factor: receiveReadyAtMessage=false
// Proves: TC-042-006-P
#[test]
fn message_given_while_receive_is_not_ready_is_judged() {
    let mut bench = Bench::start(Setup {
        receive_ready: false,
        ..Setup::default()
    });
    bench.give(ja_cq());
    let h = history(&bench);
    assert_eq!(h.len(), 1, "{h:#?}");
    assert_eq!(h[0].callsign, "JA1XYZ");
}

// Factor: historyCleared=true
// Proves: TC-042-006-P
#[test]
fn cleared_history_is_empty_and_ids_and_dedupe_go_on() {
    let mut bench = Bench::new();
    bench.give(ja_cq());
    bench.end_period();
    assert_eq!(
        bench.ranking.clear_operator_alerts(ClearOperatorAlerts),
        Ok(())
    );
    assert!(history(&bench).is_empty());

    bench.give(ja_cq());
    assert!(
        history(&bench).is_empty(),
        "the cleared alert still counts for the dedupe time"
    );
    bench.give(cq("DL1ABC", Some("JO51")));
    let h = history(&bench);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].id, 2, "the ids go on");
}

// Factor: historyCleared=true while Auto is on
// Proves: TC-042-006-N
#[test]
fn clearing_while_auto_is_on_is_refused() {
    let mut bench = Bench::new();
    bench.give(ja_cq());
    bench.station(StationAttribute::AutoOn, |s| s.auto_on = true);
    assert_eq!(
        bench.ranking.clear_operator_alerts(ClearOperatorAlerts),
        Err(RankingRefused {
            request: RankingRequest::ClearOperatorAlerts(ClearOperatorAlerts),
            refusal_reason: RankingRefusalReason::AutoIsOn,
        })
    );
    assert_eq!(history(&bench).len(), 1);
}

// Factor: historyFull=true
// Proves: TC-042-006-E
#[test]
fn full_history_drops_its_oldest() {
    let max = RankingLimits::OPERATOR_ALERT_HISTORY_MAX;
    let mut bench = Bench::new();
    for i in 0..=max {
        let callsign = format!(
            "JA1{}{}",
            (b'A' + (i / 26) as u8) as char,
            (b'A' + (i % 26) as u8) as char
        );
        bench.give(cq(&callsign, Some("PM95")));
    }
    let h = history(&bench);
    assert_eq!(h.len(), max);
    assert_eq!(h.first().map(|e| e.id), Some(2));
    assert_eq!(h.last().map(|e| e.id), Some(max as u64 + 1));
}

// Factor: historyFull=at its maximum
// Proves: TC-042-006-E
#[test]
fn history_keeps_its_maximum() {
    let max = RankingLimits::OPERATOR_ALERT_HISTORY_MAX;
    let mut bench = Bench::new();
    for i in 0..max {
        let callsign = format!(
            "JA1{}{}",
            (b'A' + (i / 26) as u8) as char,
            (b'A' + (i % 26) as u8) as char
        );
        bench.give(cq(&callsign, Some("PM95")));
    }
    let h = history(&bench);
    assert_eq!(h.len(), max);
    assert_eq!(h.first().map(|e| e.id), Some(1));
}

// Factor: selectedAfter=true
// Proves: TC-042-006-N
#[test]
fn later_change_of_the_selection_causes_no_alert_for_the_message() {
    let mut setup = Setup::default();
    // Under the test strategy the CQ is below its minimum; under the other it is a candidate.
    setup.keys.minimum_snr_db = Some(0);
    // The other strategy has the test strategy's minimum, below the CQ's SNR.
    let other = strategy("Other", strategy_keys(), Some(OperatorAlertSound::Beep));
    setup.other_strategies = vec![other.clone()];
    let mut bench = Bench::start(setup);
    bench.give(ja_cq());
    bench.end_period();
    assert!(history(&bench).is_empty());
    bench.station(StationAttribute::SelectedStrategy, |s| {
        s.selected_strategy = other
    });
    assert!(
        history(&bench).is_empty(),
        "no alert for a message judged before"
    );
}

// Factor: an alert without band and DXCCEntity
// Proves: TC-042-006-E
#[test]
fn alert_entry_without_band_and_dxcc_entity_leaves_them_absent() {
    let mut setup = Setup {
        band: None,
        ..Setup::default()
    };
    setup.keys.worked_before_thing.clear();
    let h = alerts(setup, cq("ZZ1ABC", Some("PM95")));
    assert_eq!(h.len(), 1, "{h:#?}");
    assert_eq!(h[0].band, None);
    assert_eq!(h[0].dxcc_entity_name, None);
}
