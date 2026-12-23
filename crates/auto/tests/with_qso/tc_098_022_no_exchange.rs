//! TC-098-022 "Auto waits when the contest's QSO exchange cannot be sent". Base run: a contest whose
//! activity needs a QSO exchange is selected, the station has none, and no CQ is in progress.

use wsjt_rust_auto::WaitReason;
use wsjt_rust_settings::Activity;

use crate::bench::*;

// Proves: TC-098-022-P
#[test]
fn without_the_exchange_of_the_contest_auto_waits_until_it_is_given() {
    let mut rtty = contest(CONTEST, keys());
    rtty.contest_special_activity = Activity::Rtty;
    for (contest, exchange) in [(contest("arrl_field_day", keys()), "1D DX"), (rtty, "DX")] {
        let mut b = Bench::under(contest);
        assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoQsoExchange));
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), []);
        b.set_qso_exchange(Some(exchange));
        assert_eq!(b.auto.wait_reason(), None);
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), [called(HIS)]);
    }
}

// Factor: exchangeCase=exchangeGiven
// Proves: TC-098-022-P
#[test]
fn with_the_exchange_auto_calls() {
    let mut b = Bench::with(
        keys(),
        |s| {
            s.values.activity = Activity::FieldDay;
            s.values.qso_exchange = Some("1D DX".into());
        },
        |v| v.contest = Some(contest("arrl_field_day", keys())),
        |_| {},
    );
    assert_eq!(b.auto.wait_reason(), None);
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
}

// Factor: exchangeCase=exchangeNotSendable
// Proves: TC-098-022-N
#[test]
fn an_exchange_that_cannot_be_sent_is_waited_on_as_a_missing_one() {
    let mut rtty = contest(CONTEST, cq_keys());
    rtty.contest_special_activity = Activity::Rtty;
    let field_day = contest("arrl_field_day", cq_keys());
    // Just past and at the edge of the forms CL-010-12 can send.
    for (contest, unsendable, sendable) in
        [(field_day, "33A EMA", "32A EMA"), (rtty, "8000", "7999")]
    {
        let activity = contest.contest_special_activity;
        let mut b = Bench::with(
            keys(),
            |s| {
                s.values.activity = activity;
                s.values.qso_exchange = Some(unsendable.into());
            },
            |v| v.contest = Some(contest),
            |_| {},
        );
        assert_eq!(
            b.auto.wait_reason(),
            Some(WaitReason::NoQsoExchange),
            "{unsendable}"
        );
        for _ in 0..3 {
            b.list(vec![]);
        }
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), [], "{unsendable}: no CQ and no call");
        assert!(!b.active(), "{unsendable}");
        b.set_qso_exchange(Some(sendable));
        assert_eq!(b.auto.wait_reason(), None, "{sendable}");
        b.list(vec![]);
        b.list(vec![]);
        assert_eq!(b.asked(), [Asked::StartCq], "{sendable}");
    }
}

// Factor: exchangeCase=noExchangeNeeded
// Proves: TC-098-022-P
#[test]
fn a_contest_whose_exchange_is_the_grid_locator_needs_none() {
    for id in ["ww_digi", "arrl_digi", "arrl_vhf_jan", CONTEST] {
        let mut b = Bench::under(contest(id, keys()));
        assert_eq!(b.auto.wait_reason(), None, "{id}");
        b.list(vec![cq(HIS)]);
        assert_eq!(b.asked(), [called(HIS)], "{id}");
    }
}

// Factor: duringCQ=true
// Proves: TC-098-022-P
#[test]
fn an_exchange_taken_away_ends_the_cq() {
    let mut b = Bench::with(
        keys(),
        |s| {
            s.values.activity = Activity::FieldDay;
            s.values.qso_exchange = Some("1D DX".into());
        },
        |v| v.contest = Some(contest("arrl_field_day", cq_keys())),
        |_| {},
    );
    b.list(vec![]);
    b.list(vec![]);
    assert_eq!(b.asked(), [Asked::StartCq]);
    b.set_qso_exchange(None);
    assert_eq!(b.asked(), [Asked::Halt]);
    assert!(!b.active());
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::NoQsoExchange));
}

// Factor: contestSelected=false
// Proves: TC-098-022-N
#[test]
fn without_a_contest_the_activity_is_the_reason() {
    let field_day = |s: &mut shack::Start| s.values.activity = Activity::FieldDay;
    let mut b = Bench::with(keys(), field_day, |_| {}, |_| {});
    assert_eq!(b.auto.wait_reason(), Some(WaitReason::ActivitySet));
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), []);
}
