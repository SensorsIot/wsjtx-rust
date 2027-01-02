//! TC-039-040 'Each period's decoded messages ranked', verifying CL-039-02.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{QSOValueCriterion, RankingKeys};
use wsjt_rust_ranking::{
    DXpeditionAddressee, RankedList, RankedMessage, RankingClass, RankingResultKind,
    SettingsAttribute, StationAttribute, WhyText,
};

/// The base: the test strategy on 20 m.
fn base() -> Setup {
    Setup::default()
}

fn base_contest(contest_bands: &[&str]) -> Setup {
    Setup {
        contest: Some(contest(contest_bands)),
        ..base()
    }
}

// Auto needs one list for the finished period so it can act on the same top row the operator
// sees.
// Proves: TC-039-040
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
    assert_eq!(r.ranking_class, Some(RankingClass::CallsCQ));
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate));
    assert_eq!(r.dxpedition_addressee, None);
}

// A message from either neighbouring period could put the wrong OtherStation at the top.
// Proves: TC-039-040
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

// A QSO logged elsewhere in the shack must take a worked OtherStation out of contention before Auto
// calls again.
// Proves: TC-039-040
#[test]
fn worked_set_change_ranks_the_latest_period_again() {
    let mut bench = Bench::start(base());
    bench.give(cq("K1ABC", Some("FN42")));
    let list = bench.end_period();
    assert_eq!(
        list.ranked_messages[0].ranking_class,
        Some(RankingClass::CallsCQ)
    );

    bench.log(|l| {
        l.records.push(rec("K1ABC", Some("20m"), T0_DATE, "110000"));
    });

    let lists = bench.lists();
    assert_eq!(lists.len(), 2, "the RankedList is given again");
    let again = &lists[1];
    assert_eq!(again.period_decoded, list.period_decoded);
    assert_eq!(again.ranked_messages.len(), 1);
    assert_eq!(
        again.ranked_messages[0].ranking_class,
        Some(RankingClass::WorkedBefore)
    );
}

// The operator needs the contest tally alongside the OtherStations ranked for that contest.
// Proves: TC-039-040
#[test]
fn under_a_contest_the_list_ranks_by_the_contest_and_carries_its_tally() {
    let mut bench = Bench::start(base_contest(&["20m", "40m"]));
    let list = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    assert!(!list.off_band);
    assert!(list.tally.is_some(), "a tally under a contest");
    let r = &list.ranked_messages[0];
    assert_eq!(r.rank, Some(0));
    assert_eq!(r.result_kind, Some(RankingResultKind::Candidate));
    assert!(r.contest_result.is_some());
}

/// The OtherStation that calls the shack stands on top with a rank, also off the bands; the others
/// of the list.
#[track_caller]
fn others_below_the_caller<'a>(
    list: &'a RankedList,
    caller: &DecodedMessage,
) -> &'a [RankedMessage] {
    let (first, others) = list.ranked_messages.split_first().expect("the caller");
    assert_eq!(first.decoded_message.content, caller.content, "{list:#?}");
    assert_eq!(first.rank, Some(0), "who calls the shack is answered");
    assert_eq!(first.result_kind, Some(RankingResultKind::CallsOwnCallsign));
    others
}

// An OtherStation outside the contest bands must not draw Auto into a QSO that cannot count, but
// one that calls the shack there is still answered.
// Proves: TC-039-040
#[test]
fn off_the_contests_bands_the_list_is_off_band_and_ranks_none() {
    let mut bench = Bench::start(base_contest(&["40m"]));
    let caller = std_fields(call(SHACK_CALL), call("W1AW"), exch_grid("FN31"));
    let list = bench.period(vec![cq("JA1XYZ", Some("PM95")), caller.clone()]);
    assert!(list.off_band);
    let [r] = others_below_the_caller(&list, &caller) else {
        panic!("one OtherStation beside the caller: {list:#?}");
    };
    assert_eq!(r.ranking_class, Some(RankingClass::NotSuitable));
    assert_eq!(r.why.as_deref(), Some(WhyText::BAND_NOT_IN_CONTEST));
}

// While the band is unknown Auto must not assume that a QSO would count in the contest.
// Proves: TC-039-040
#[test]
fn unknown_band_under_a_contest_is_off_band() {
    let mut setup = base_contest(&["20m", "40m"]);
    setup.band = None;
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![cq("JA1XYZ", Some("PM95"))]);
    assert!(list.off_band);
    let r = &list.ranked_messages[0];
    assert_eq!(r.ranking_class, Some(RankingClass::NotSuitable));
    assert_eq!(r.why.as_deref(), Some(WhyText::UNKNOWN_BAND));
}

// A strategy holds on every band, so Auto must go on with it while the band is unknown.
// Proves: TC-039-040
#[test]
fn strategy_without_bands_is_never_off_band_also_with_unknown_band() {
    let mut setup = base();
    setup.band = None;
    let mut bench = Bench::start(setup);
    let list = bench.period(vec![cq("K1ABC", Some("FN42"))]);
    assert!(!list.off_band);
}

// A portable OtherStation with a nonstandard callsign must still have a chance of being called.
// Proves: TC-039-040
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

// The operator needs both DXpedition replies without inviting an ordinary OtherStation to call the
// Fox.
// Proves: TC-039-040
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
        let class = r.ranking_class;
        let why = "only a Hound can call the DXpedition";
        assert_eq!(class, Some(RankingClass::Ignored), "{why}");
        assert_eq!(r.why.as_deref(), Some(WhyText::CANNOT_BE_CALLED));
    }
}

// The operator must see the reply addressed to the shack first even when neither can be called; also
// off the contest's bands the reason is that only a Hound can call the DXpedition.
// Proves: TC-039-040
#[test]
fn dxpedition_message_to_the_shack_as_second_callsign_puts_that_ranked_message_first() {
    let mut bench = Bench::start(base_contest(&["40m"]));
    let list = bench.period(vec![dxpedition("K1ABC", SHACK_CALL, "KH1/KH7Z", -12)]);
    assert_eq!(list.ranked_messages.len(), 2, "{list:#?}");
    for r in &list.ranked_messages {
        assert_eq!(r.ranking_class, Some(RankingClass::Ignored), "{r:#?}");
        assert_eq!(r.why.as_deref(), Some(WhyText::CANNOT_BE_CALLED));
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

// A resolved hash must identify an OtherStation calling us so its reply gets priority.
// Proves: TC-039-040
#[test]
fn filled_hashed_callsign_names_the_other_station() {
    let mut bench = Bench::start(base());
    let m = std_fields(call(SHACK_CALL), hash_filled("JA1XYZ"), exch_report(-10));
    let list = bench.period(vec![m]);
    let r = &list.ranked_messages[0];
    assert_eq!(r.rank, Some(0), "an OtherStation that calls the OwnStation");
    assert_eq!(r.result_kind, Some(RankingResultKind::CallsOwnCallsign));
}

// Auto cannot safely call an OtherStation whose hash remains unresolved.
// Proves: TC-039-040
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

// Text, telemetry and WSPR must stay visible without giving Auto an OtherStation to call.
// Proves: TC-039-040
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
        assert_eq!((r.ranking_class, r.rank), (None, None), "{m:?}");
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
    bench.log(|l| {
        l.records.push(rec("W1AW", Some("20m"), T0_DATE, "110000"));
    });
    assert_eq!(bench.lists().len(), 2, "the RankedList is given again");
    (list, bench.last_list())
}

// A log update after a change of source must not bring back OtherStations from the old source.
// Proves: TC-039-040
#[test]
fn after_a_new_source_the_list_given_again_names_the_period_and_holds_nothing() {
    let (list, again) = ranked_then_dropped(|b| b.new_source());
    assert_eq!(again.period_decoded, list.period_decoded);
    assert!(again.ranked_messages.is_empty(), "{again:#?}");
}

// When reception stops, a log update must not offer Auto an OtherStation from the lost source.
// Proves: TC-039-040
#[test]
fn after_receive_becomes_not_ready_the_list_given_again_names_the_period_and_holds_nothing() {
    let (list, again) = ranked_then_dropped(|b| b.set_receive_ready(false));
    assert_eq!(again.period_decoded, list.period_decoded);
    assert!(again.ranked_messages.is_empty(), "{again:#?}");
}

/// The band of the OwnStation changes; None: it becomes unknown.
fn change_band(bench: &mut Bench, band: Option<&str>) {
    bench.own_station(StationAttribute::Band, |s| s.band = band.map(String::from));
}

/// What the messages of a list say, in the order of their numbers.
fn contents(list: &RankedList) -> Vec<&str> {
    let messages = list.ranked_messages.iter().map(|r| &r.decoded_message);
    let mut messages: Vec<&DecodedMessage> = messages.collect();
    messages.sort_by_key(|message| message.message_number);
    messages.iter().map(|m| m.content.as_str()).collect()
}

// Auto would call an OtherStation of the band just left, which cannot hear it, if a log update
// brought the OtherStations of that band back. Whether the band was unknown in between must make no
// difference.
// Proves: TC-039-040
#[test]
fn after_a_change_of_band_the_list_given_again_names_the_period_and_holds_nothing() {
    let changes: [fn(&mut Bench); 2] = [
        |b| change_band(b, Some("40m")),
        |b| {
            change_band(b, None);
            change_band(b, Some("40m"));
        },
    ];
    for change in changes {
        let (list, again) = ranked_then_dropped(change);
        assert_eq!(again.period_decoded, list.period_decoded);
        assert!(again.ranked_messages.is_empty(), "{again:#?}");
    }
}

// When the operator changes the band within a period, an OtherStation heard before must not stand
// in the list of the new band.
// Proves: TC-039-040
#[test]
fn message_given_before_a_change_of_band_has_no_ranked_message() {
    let mut bench = Bench::start(base());
    bench.give(cq("K1ABC", Some("FN42")));
    change_band(&mut bench, Some("40m"));
    bench.give(cq("JA1XYZ", Some("PM95")));
    assert_eq!(contents(&bench.end_period()), ["CQ JA1XYZ PM95"]);
}

// A radio that does not tell its band for a moment must cost the operator none of the OtherStations
// heard.
// Proves: TC-039-040
#[test]
fn band_unknown_for_a_time_that_comes_back_the_same_loses_no_message() {
    let mut bench = Bench::start(base());
    bench.period(vec![cq("K1ABC", Some("FN42"))]);
    bench.give(cq("DL1ABC", Some("JO51")));
    change_band(&mut bench, None);
    bench.give(cq("JA1XYZ", Some("PM95")));
    change_band(&mut bench, Some("20m"));

    bench.log(|l| {
        l.records.push(rec("W1AW", Some("20m"), T0_DATE, "110000"));
    });
    let again = bench.last_list();
    assert_eq!(bench.lists().len(), 2, "the RankedList is given again");
    assert_eq!(contents(&again), ["CQ K1ABC FN42"]);
    let list = bench.end_period();
    assert_eq!(contents(&list), ["CQ DL1ABC JO51", "CQ JA1XYZ PM95"]);
}

// Reusing a message number on another source must not put a new OtherStation into the old period.
// Proves: TC-039-040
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
    bench.log(|l| {
        l.records.push(rec("W1AW", Some("20m"), T0_DATE, "110000"));
    });
    let again = bench.last_list();
    assert_eq!(bench.lists().len(), 2);
    assert_eq!(again.period_decoded, list.period_decoded);
    assert!(again.ranked_messages.is_empty(), "{again:#?}");
}

// Only the current source can offer an OtherStation to call when message numbers overlap.
// Proves: TC-039-040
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

// A message received before readiness must not compete with an OtherStation heard after reception
// starts.
// Proves: TC-039-040
#[test]
fn message_given_while_receive_was_not_ready_has_no_ranked_message() {
    let mut setup = base();
    setup.receive_ready = false;
    let mut bench = Bench::start(setup);
    bench.give(cq("K1ABC", Some("FN42")));
    bench.set_receive_ready(true);
    let kept = bench.give(cq("JA1XYZ", Some("PM95")));
    let list = bench.end_period();
    assert_eq!(list.ranked_messages.len(), 1, "{list:#?}");
    assert_eq!(list.ranked_messages[0].decoded_message, kept);
}

const DL: &str = "CQ DL1ABC JO51";
const JA: &str = "CQ JA1XYZ PM95";
const K: &str = "CQ K1ABC FN42";

/// The period of three CQs whose order as decoded, by signal and by distance are all different.
fn period_of_three(bench: &mut Bench) -> RankedList {
    bench.period(vec![
        cq("DL1ABC", Some("JO51")).snr(0),
        cq("JA1XYZ", Some("PM95")).snr(-10),
        cq("K1ABC", Some("FN42")).snr(5),
    ])
}

/// The RankedList of the same period as `first`, which is the `count`th one and was given without
/// another period.
#[track_caller]
fn given_again(bench: &Bench, first: &RankedList, count: usize, why: &str) -> RankedList {
    let lists = bench.lists();
    assert_eq!(lists.len(), count, "{why}: the list is given again at once");
    let again = bench.last_list();
    assert_eq!(again.period_decoded, first.period_decoded, "{why}");
    again
}

// The operator must see the OtherStations by the criteria he has just set or selected, and Auto
// must get the same list, without waiting for another period; also where the OwnStation holds an
// older copy.
// Proves: TC-039-040
#[test]
fn changed_keys_of_the_strategy_or_another_strategy_rank_the_latest_period_again_at_once() {
    let mut bench = Bench::start(base());
    // Another strategy with the same "Worked since" and another order.
    let mut other = base().strategy();
    other.name = "Other strategy".into();
    other.ranking_keys.order = vec![QSOValueCriterion::Distance];
    let held = other.clone();
    bench.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies.push(held)
    });
    let first = period_of_three(&mut bench);
    assert_eq!(cqs(&first), [DL, JA, K], "without a criterion, as decoded");

    // The settings change the selected strategy's keys; the OwnStation's copy of the selection
    // stays as it was: the keys are those the settings hold.
    let edit = |bench: &mut Bench, f: fn(&mut RankingKeys)| {
        bench.settings(SettingsAttribute::OperatingStrategies, |s| {
            f(&mut s.operating_strategies[0].ranking_keys)
        });
    };
    edit(&mut bench, |keys| keys.order = vec![QSOValueCriterion::Snr]);
    let again = given_again(&bench, &first, 2, "Signal ticked");
    assert_eq!(cqs(&again), [K, DL, JA], "the stronger one first");

    edit(&mut bench, |keys| keys.order.clear());
    let again = given_again(&bench, &first, 3, "Signal unticked");
    assert_eq!(cqs(&again), [DL, JA, K], "the signal no longer counts");

    edit(&mut bench, |keys| keys.minimum_snr_db = Some(-5));
    let again = given_again(&bench, &first, 4, "the minimum SNR raised");
    assert_eq!(cqs(&again), [DL, K, JA], "the one too weak last");
    let weak = ranked(&again, JA);
    assert_eq!(weak.ranking_class, Some(RankingClass::NotSuitable));
    assert_eq!(weak.why.as_deref(), Some(WhyText::BELOW_MIN_SNR));
    assert!(weak.grey, "the one too weak is grey");

    bench.own_station(StationAttribute::SelectedStrategy, |s| {
        s.selected_strategy = other
    });
    let again = given_again(&bench, &first, 5, "another strategy selected");
    assert_eq!(cqs(&again), [JA, K, DL], "the farther one first");
    assert!(!ranked(&again, JA).grey, "strong enough for this strategy");
}

// A contest edit must sort the OtherStations of the selected contest at once, even when a different
// one heads the settings list.
// Proves: TC-039-040
#[test]
fn changed_keys_of_the_selected_contest_rank_the_latest_period_again_at_once() {
    let mut bench = Bench::start(base_contest(&["20m", "40m"]));
    // A second contest stands before the selected one in the settings, its keys unchanged.
    let mut other = contest(&["20m", "40m"]);
    other.id = "OTHERC".into();
    other.name = "Other contest".into();
    bench.settings(SettingsAttribute::Contests, |s| s.contests.insert(0, other));
    let first = period_of_three(&mut bench);
    assert_eq!(cqs(&first), [DL, JA, K], "without a criterion, as decoded");

    let set_order = |bench: &mut Bench, order: Vec<QSOValueCriterion>| {
        bench.settings(SettingsAttribute::Contests, |s| {
            let selected = s.contests.iter_mut().find(|c| c.name == CONTEST_NAME);
            let selected = selected.expect("the selected contest in the settings");
            selected.ranking_keys.order = order;
        });
    };
    set_order(&mut bench, vec![QSOValueCriterion::Snr]);
    let again = given_again(&bench, &first, 2, "Signal ticked");
    assert_eq!(cqs(&again), [K, DL, JA], "the stronger one first");

    set_order(&mut bench, Vec::new());
    let again = given_again(&bench, &first, 3, "Signal unticked");
    assert_eq!(cqs(&again), [DL, JA, K], "the signal no longer counts");
}

// After a change to a band that does not count in the contest Auto must look for nobody there.
// Proves: TC-039-040
#[test]
fn band_read_at_the_evaluation_decides_off_band() {
    let mut bench = Bench::start(base_contest(&["20m", "40m"]));
    let first = bench.period(vec![cq("K1ABC", Some("FN42"))]);
    assert!(!first.off_band, "inconclusive: 20 m counts");
    change_band(&mut bench, Some("15m"));
    let list = bench.period(vec![cq("K1ABC", Some("FN42"))]);
    assert!(list.off_band);
}
