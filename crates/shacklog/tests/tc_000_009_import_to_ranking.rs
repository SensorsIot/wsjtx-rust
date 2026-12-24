//! TC-000-009 'An ADIF file taken into the shack log' (FR-034): the real ShackLog and the real
//! Ranking over workedBefore. The entry point's part is done here: once the shack log tells that
//! its records changed, Ranking is told and reads them.
//!
//! Base run: qsoHeldAlready false: a file of another log program holds a confirmed QSO with
//! JA2ABC on 20m; once taken, Ranking counts the station as WorkedBefore.

#[path = "../../ranking/tests/common/mod.rs"]
#[allow(unused_imports)]
mod common;
mod support;

use wsjt_rust_ranking::{RankedMessage, RankingResultKind, WhyText, WorkedBeforeResult};
use wsjt_rust_settings::SettingChange;
use wsjt_rust_shacklog::*;

const CQ: &str = "CQ JA2ABC PM96";

/// The shack log's records, read by Ranking as the entry point hands them on.
fn hand_on(log: &mut support::Bench, ranking: &mut common::Bench) {
    let records = log.records();
    ranking.log(|l| *l.records = records);
}

fn rank_cq(ranking: &mut common::Bench) -> RankedMessage {
    let list = ranking.period(vec![common::cq("JA2ABC", Some("PM96"))]);
    common::ranked(&list, CQ).clone()
}

/// The station counts as worked before on this band in this mode (FR-034): Ranking's own words
/// for it.
fn assert_worked_before(r: &RankedMessage) {
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(
        r.callsign_standing,
        Some(WorkedBeforeResult::WorkedThisBandAndOperatingMode),
        "{r:#?}"
    );
    assert_eq!(r.why.as_deref(), Some(WhyText::WORKED), "{r:#?}");
}

/// The shack log with the real settings, started.
fn started() -> support::Bench {
    let mut log = support::Bench::with_real_neighbours(vec![SettingChange::Callsign(
        support::adif::SHACK_CALL.into(),
    )]);
    log.start();
    log
}

fn assert_new(r: &RankedMessage) {
    assert_eq!(r.rank, Some(0), "{r:#?}");
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate), "{r:#?}");
}

/// The QSO with JA2ABC on 20m in FT8, of the day before the period Ranking ranks.
fn qso_with_ja() -> CompletedQSO {
    CompletedQSO {
        call: "JA2ABC".into(),
        gridsquare: Some("PM96".into()),
        qso_date: "20261213".into(),
        qso_date_off: "20261213".into(),
        time_on: "120000".into(),
        time_off: "120045".into(),
        ..support::adif::qso(1)
    }
}

/// A file of another log program with the QSO, confirmed by LoTW.
fn confirmed_file() -> Vec<u8> {
    let q = qso_with_ja();
    support::adif::file_of(&[vec![
        ("call", q.call.as_str()),
        ("qso_date", q.qso_date.as_str()),
        ("time_on", q.time_on.as_str()),
        ("band", "20m"),
        ("mode", "FT8"),
        ("gridsquare", "PM96"),
        ("lotw_qsl_rcvd", "Y"),
        ("lotw_qslrdate", "20261214"),
    ]])
}

// Proves: TC-000-009-P
#[test]
fn qso_of_a_file_taken_into_the_shack_log_is_worked_before_for_ranking() {
    let mut log = started();
    let mut ranking = common::Bench::new();
    assert_new(&rank_cq(&mut ranking));

    let answer = log.import(&confirmed_file());
    assert!(
        matches!(answer.as_slice(), [support::UiItem::Result(r)] if r.added == 1),
        "{answer:?}"
    );
    hand_on(&mut log, &mut ranking);
    assert_worked_before(&rank_cq(&mut ranking));
}

/// Its call in lower case and its band and date in need of a correction ('CL-010-18').
// Proves: TC-000-009-E
#[test]
fn qso_whose_values_were_corrected_is_worked_before_for_ranking() {
    let mut log = started();
    let mut ranking = common::Bench::new();
    let file = "a log <eoh>\n<call:6>ja2abc <qso_date:10>2026-12-13 <time_on:4>1200 \
                <band:4>20 M <mode:3>ft8 <eor>\n";
    let answer = log.import(file.as_bytes());
    assert!(
        matches!(answer.as_slice(), [support::UiItem::Result(r)]
            if r.added == 1 && r.values_corrected == 2),
        "{answer:?}"
    );
    hand_on(&mut log, &mut ranking);
    assert_worked_before(&rank_cq(&mut ranking));
}

// Factor: qsoHeldAlready=true
// Proves: TC-000-009-P
#[test]
fn qso_the_shack_log_holds_already_is_taken_once_with_its_confirmation() {
    let mut log = started();
    log.complete("A", qso_with_ja());
    let mut ranking = common::Bench::new();
    hand_on(&mut log, &mut ranking);
    assert_worked_before(&rank_cq(&mut ranking));

    let answer = log.import(&confirmed_file());
    assert!(
        matches!(answer.as_slice(), [support::UiItem::Result(r)]
            if r.added == 0 && r.present == 1 && r.confirmed == 1),
        "{answer:?}"
    );
    let records = log.records();
    assert_eq!(records.len(), 1, "taken once");
    assert_eq!(
        (
            records[0].lotw_qsl_rcvd.as_deref(),
            records[0].lotw_qslrdate.as_deref()
        ),
        (Some("Y"), Some("20261214")),
        "its confirmation is taken"
    );
    hand_on(&mut log, &mut ranking);
    assert_worked_before(&rank_cq(&mut ranking));
}
