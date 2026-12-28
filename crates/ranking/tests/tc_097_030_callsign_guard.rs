//! TC-097-030 'A callsign that ends in /R ranked like any other', verifying CL-097-02 and
//! CL-063-04.
//!
//! Each CQ is the only decoded message of a bench of its own. The callsigns of a pair differ in
//! the ending /R alone; the callsign without a digit differs from them in nothing else the guard
//! or another line asks for.

mod common;

use common::*;
use wsjt_rust_ranking::settings::DuplicateQSORule;
use wsjt_rust_ranking::{RankedMessage, RankingResultKind, WhyText};

const GRID: &str = "PM96";

/// The CQ of this callsign, evaluated alone.
fn cq_alone(setup: Setup, callsign: &str) -> RankedMessage {
    let message = cq(callsign, Some(GRID));
    let content = message.content.clone();
    let list = Bench::start(setup).period(vec![message]);
    ranked(&list, &content).clone()
}

/// The CQ of JA3DEF is a candidate, and that of JA3DEF/R has the same rank, kind, why and contest
/// facts. Returns the one of JA3DEF.
fn assert_rover_ranked_like_plain(setup: Setup) -> RankedMessage {
    let plain = cq_alone(setup.clone(), "JA3DEF");
    assert_eq!(plain.rank, Some(0), "JA3DEF is ranked: {plain:#?}");
    assert_eq!(plain.result_kind, Some(RankingResultKind::Candidate));

    let rover = cq_alone(setup, "JA3DEF/R");
    let judged = |r: &RankedMessage| (r.rank, r.result_kind, r.why.clone(), r.contest_result);
    assert_eq!(
        judged(&rover),
        judged(&plain),
        "rank, kind, why and contest facts of JA3DEF/R (left) and of JA3DEF (right)"
    );
    plain
}

// Proves: TC-097-030
#[test]
fn under_a_strategy_a_cq_of_a_callsign_ending_in_r_is_ranked_like_the_one_without() {
    assert_rover_ranked_like_plain(Setup::default());
}

// Proves: TC-097-030
#[test]
fn under_a_contest_a_cq_of_a_callsign_ending_in_r_is_ranked_like_the_one_without() {
    let contest = contest(&["20m"]);
    assert_ne!(contest.duplicate_qso_rule, DuplicateQSORule::PerBandGrid);
    let plain = assert_rover_ranked_like_plain(Setup {
        contest: Some(contest),
        ..Setup::default()
    });
    assert!(
        plain.contest_result.is_some(),
        "there are contest facts to compare: {plain:#?}"
    );
}

// Proves: TC-097-030
#[test]
fn under_a_strategy_a_cq_of_a_callsign_without_a_digit_is_held_by_the_callsign_guard() {
    let r = cq_alone(Setup::default(), "JADEF");
    assert_eq!(r.rank, None, "{r:#?}");
    assert_eq!(r.why.as_deref(), Some(WhyText::CALLSIGN_GUARD), "{r:#?}");
}
