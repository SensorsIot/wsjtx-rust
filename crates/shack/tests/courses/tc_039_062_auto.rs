//! TC-039-062 'Auto works the top line, one QSO after another'. The Bench asserts at every
//! CallStation of Auto that it goes to the top line of the list Band Activity was given last.

use wsjt_rust_auto::{LeaveReason, Leaving};
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_ranking::{RankingResultKind, WhyText};
use wsjt_rust_settings::{
    contest_table, AutoKeys, Contest, DXCCEntityEntry, DXCCEntityEntryKind, OperatingMode,
    QSOValueCriterion, RankingKeys,
};

use crate::bench::{auto_keys, leave_modes, station, strategy, Setup, Station};
use crate::messages::{standard, to_me, MessageExt};
use crate::{HIS, OWN};

/// Worked before, and of the DXCCEntity the courses exclude.
const CALLER: &str = "DL1XYZ";
/// Another station of that DXCCEntity.
const EXCLUDED: &str = "DK5AB";
const WANTED: &str = "JA1ABC";
const OTHER: &str = "W9XYZ";
/// How often an other station that is to be left alone goes on.
const GOES_ON: usize = 4;

fn exclude_germany(keys: &mut RankingKeys) {
    keys.dxcc_entities.excluded = vec![DXCCEntityEntry {
        kind: DXCCEntityEntryKind::DxccEntity,
        value: "Fed. Rep. of Germany".into(),
        bands: None,
    }];
}

/// What a station with this grid locator answers our message; none where it has nothing to say.
fn answer(ours: &str, callsign: &str, his_grid: &str, contest: bool) -> Option<DecodedMessage> {
    let said = ours.strip_prefix(&format!("{callsign} {OWN} "))?;
    let r_grid = format!("R {his_grid}");
    let tail = match said {
        "RRR" | "RR73" => "73",
        "73" => return None,
        _ if said.starts_with('R') => "RRR",
        _ if said.starts_with(['+', '-']) => "R-12",
        _ if contest => &r_grid,
        _ => "-12",
    };
    Some(standard(OWN, callsign, tail))
}

/// The stations of a course, each with its grid locator, call on until each of them is logged that
/// is to be, in this order: `opening` in the first period, then the CQs with the answers. Gives the
/// first message to each station Auto called.
#[track_caller]
fn worked_in_turn(
    s: &mut Station,
    opening: Vec<DecodedMessage>,
    cqs: &[DecodedMessage],
    grids: &[(&str, &str)],
    contest: bool,
) -> Vec<String> {
    let mut first_messages: Vec<String> = Vec::new();
    let mut heard = opening;
    for _ in 0..60 {
        s.round(heard);
        heard = cqs.to_vec();
        let (Some(message), Some(other)) = (s.message(), s.other()) else {
            continue;
        };
        if !first_messages.iter().any(|m| m.starts_with(&other)) {
            first_messages.push(message.clone());
        }
        let (_, grid) = grids
            .iter()
            .find(|(callsign, _)| *callsign == other)
            .unwrap_or_else(|| panic!("{other} is not to be called"));
        // He answers the message once it has gone on the air, in the next period of his.
        heard.retain(|m| !m.content.contains(&other));
        heard.extend(answer(&message, &other, grid, contest));
    }
    first_messages
}

/// The shack has worked CALLER, by the operator's double-click, before Auto is on.
fn caller_worked_before(s: &mut Station, his_grid: &str, contest: bool) {
    s.round(vec![standard("CQ", CALLER, his_grid)]);
    assert_eq!(s.double_click(&format!("CQ {CALLER} {his_grid}")), None);
    while let Some(message) = s.message() {
        let answers = answer(&message, CALLER, his_grid, contest);
        s.round(answers.into_iter().collect());
    }
    assert_eq!(s.logged(), [CALLER], "worked before");
}

// Proves: TC-039-062
#[test]
fn auto_works_the_caller_then_the_wanted_one_then_the_candidates_in_the_order_of_the_criteria() {
    let mut strategy = strategy(auto_keys(3));
    exclude_germany(&mut strategy.ranking_keys);
    strategy.ranking_keys.order = vec![QSOValueCriterion::Snr];
    let mut s = Station::start(Setup {
        mode: OperatingMode::Ft8,
        strategy,
        contest: None,
        wanted: Some(WANTED),
    });
    caller_worked_before(&mut s, "JN58", false);
    s.auto(true);

    let cqs = [
        standard("CQ", OTHER, "EN37").snr(-14),
        standard("CQ", WANTED, "PM95").snr(-15),
        standard("CQ", EXCLUDED, "JO31").snr(9),
        standard("CQ", HIS, "FN42").snr(-3),
    ];
    let mut opening = cqs.to_vec();
    opening.insert(2, standard(OWN, CALLER, "JN58").snr(-13));
    let grids = [
        (CALLER, "JN58"),
        (WANTED, "PM95"),
        (HIS, "FN42"),
        (OTHER, "EN37"),
    ];
    let first = worked_in_turn(&mut s, opening, &cqs, &grids, false);
    assert_eq!(
        first,
        [
            format!("{CALLER} {OWN} -13"),
            format!("{WANTED} {OWN} JN47"),
            format!("{HIS} {OWN} JN47"),
            format!("{OTHER} {OWN} JN47"),
        ]
    );
    assert_eq!(s.logged(), [CALLER, CALLER, WANTED, HIS, OTHER]);
    assert_eq!(s.message(), None, "nobody else is called");
    let excluded = s.row(&cqs[2].content);
    assert_eq!(excluded.rank, None);
    assert_eq!(excluded.why.as_deref(), Some(WhyText::DXCC_ENTITY_LIST));
}

/// The contest of the table with this id, with the keys of the course.
fn contest(id: &str, auto_keys: AutoKeys) -> Contest {
    let mut table = contest_table().into_iter();
    let mut contest = table.find(|c| c.id == id).expect("a contest of the table");
    contest.auto_keys = auto_keys;
    exclude_germany(&mut contest.ranking_keys);
    contest
}

/// The caller gave the shack the grid field JN. Of the two candidates, of equal points and SNR, the
/// one of the field IO brings a new Multiplier.
// Proves: TC-039-062
#[test]
fn auto_works_the_same_order_under_a_contest_with_the_new_multiplier_first() {
    const NEW_FIELD: &str = "G4ABC";
    const SAME_FIELD: &str = "OE1ABC";
    let mut s = Station::start(Setup {
        mode: OperatingMode::Ft8,
        strategy: strategy(auto_keys(3)),
        contest: Some(contest("ww_digi", auto_keys(3))),
        wanted: Some(WANTED),
    });
    caller_worked_before(&mut s, "JN58", true);
    s.auto(true);

    let cqs = [
        standard("CQ", SAME_FIELD, "JN88"),
        standard("CQ", WANTED, "PM95"),
        standard("CQ", EXCLUDED, "JO31"),
        standard("CQ", NEW_FIELD, "IO91"),
    ];
    let mut opening = cqs.to_vec();
    opening.insert(2, standard(OWN, CALLER, "JN58"));
    let grids = [
        (CALLER, "JN58"),
        (WANTED, "PM95"),
        (NEW_FIELD, "IO91"),
        (SAME_FIELD, "JN88"),
    ];
    let first = worked_in_turn(&mut s, opening, &cqs, &grids, true);
    assert_eq!(
        first,
        [
            format!("{CALLER} {OWN} R JN47"),
            format!("{WANTED} {OWN} JN47"),
            format!("{NEW_FIELD} {OWN} JN47"),
            format!("{SAME_FIELD} {OWN} JN47"),
        ]
    );
    assert_eq!(s.logged(), [CALLER, CALLER, WANTED, NEW_FIELD, SAME_FIELD]);
    assert_eq!(s.message(), None, "nobody else is called");
    let excluded = s.row(&cqs[2].content);
    assert_eq!(excluded.rank, None);
    assert_eq!(excluded.why.as_deref(), Some(WhyText::DXCC_ENTITY_LIST));
}

// Proves: TC-039-062
#[test]
fn a_station_that_does_not_answer_is_left_after_leave_calls_and_answered_when_he_calls() {
    let calls = 3;
    let mut s = station(strategy(auto_keys(calls)));
    s.auto(true);
    let cq = standard("CQ", HIS, "FN42");
    s.round(vec![cq.clone()]);
    let ours = format!("{HIS} {OWN} JN47");
    for call in 1..=calls {
        assert_eq!(s.message().as_ref(), Some(&ours), "before call {call}");
        assert_eq!(s.round(vec![cq.clone()]).as_ref(), Some(&ours));
    }
    let left = Leaving {
        other_callsign: HIS.into(),
        leave_reason: LeaveReason::Repetitions,
    };
    assert_eq!(s.left(), Some(left));

    for _ in 0..GOES_ON {
        assert_eq!(s.message(), None, "his CQ in his retry pause is not called");
        assert_eq!(s.row(&cq.content).rank, None);
        let why = s.row(&cq.content).why;
        assert_eq!(why.as_deref(), Some(WhyText::RETRY_PAUSE_TEXT));
        assert_eq!(s.round(vec![cq.clone()]), None);
    }

    s.round(vec![to_me("FN42")]);
    assert_eq!(s.message(), Some(format!("{HIS} {OWN} -07")));
}

// Proves: TC-039-062
#[test]
fn with_nobody_to_call_auto_calls_cq_and_works_the_station_that_answers() {
    let keys = AutoKeys {
        cq_when_idle: true,
        cq_wait_periods: 3,
        ..auto_keys(3)
    };
    let mut s = station(strategy(keys));
    s.auto(true);
    for list in 1..=keys.cq_wait_periods {
        assert_eq!(s.message(), None, "before list {list}");
        s.period(Vec::new());
    }
    let cq = format!("CQ {OWN} JN47");
    assert_eq!(s.message().as_ref(), Some(&cq));
    assert_eq!(
        s.round(vec![standard(OWN, OTHER, "EN37")]).as_ref(),
        Some(&cq)
    );
    assert_eq!(s.message(), Some(format!("{OTHER} {OWN} -07")));
    s.round(vec![standard(OWN, OTHER, "R-12")]);
    s.round(vec![standard(OWN, OTHER, "73")]);
    assert_eq!(s.logged(), [OTHER]);
}

// Proves: TC-039-062
#[test]
fn a_cq_without_an_answer_ends_after_cq_calls_and_comes_again_after_the_quiet_periods() {
    let keys = AutoKeys {
        cq_when_idle: true,
        cq_wait_periods: 1,
        cq_calls: 2,
        cq_quiet_periods: 5,
        ..auto_keys(3)
    };
    let mut s = station(strategy(keys));
    s.auto(true);
    s.period(Vec::new());
    let cq = format!("CQ {OWN} JN47");
    for call in 1..=keys.cq_calls {
        assert_eq!(s.message().as_ref(), Some(&cq), "before CQ {call}");
        assert_eq!(s.round(Vec::new()).as_ref(), Some(&cq));
    }
    for list in 1..=keys.cq_quiet_periods {
        assert_eq!(s.message(), None, "before list {list} of the CQ pause");
        s.period(Vec::new());
    }
    assert_eq!(s.message(), None, "after the last list of the CQ pause");
    s.period(Vec::new());
    assert_eq!(s.message().as_ref(), Some(&cq));
}

// Proves: TC-039-062
#[test]
fn a_station_that_repeats_without_end_is_left_by_each_leave_mode_and_gets_nothing_more() {
    for (keys, calls, leave_reason) in leave_modes() {
        let mut s = station(strategy(keys));
        s.auto(true);
        s.round(vec![standard("CQ", HIS, "FN42")]);
        s.round(vec![to_me("-12")]);
        let ours = format!("{HIS} {OWN} R-07");
        for call in 1..=calls {
            assert_eq!(s.message().as_ref(), Some(&ours), "{leave_reason:?} {call}");
            assert_eq!(s.round(vec![to_me("-12")]).as_ref(), Some(&ours));
        }
        let left = Leaving {
            other_callsign: HIS.into(),
            leave_reason,
        };
        assert_eq!(s.left(), Some(left));
        for _ in 0..GOES_ON {
            assert_eq!(s.message(), None, "{leave_reason:?}: in his retry pause");
            let row = s.row(&to_me("-12").content);
            assert_eq!(row.rank, None, "{leave_reason:?}");
            assert_eq!(row.why.as_deref(), Some(WhyText::RETRY_PAUSE_TEXT));
            assert_eq!(s.round(vec![to_me("-12")]), None, "{leave_reason:?}");
        }
        assert_eq!(s.logged(), [""; 0]);
    }
}

// Proves: TC-039-062
#[test]
fn a_station_that_repeats_after_its_logged_qso_gets_rr73_leave_calls_times_and_one_record() {
    let answers = 3;
    let mut s = Station::start(Setup {
        mode: OperatingMode::Ft4,
        strategy: strategy(auto_keys(answers)),
        contest: None,
        wanted: None,
    });
    s.auto(true);
    s.round(vec![to_me("FN42")]);
    s.round(vec![to_me("R-12")]);
    let rr73 = format!("{HIS} {OWN} RR73");
    assert_eq!(s.message().as_ref(), Some(&rr73));
    let other_cq = standard("CQ", OTHER, "EN37");
    assert_eq!(s.round(vec![other_cq.clone()]).as_ref(), Some(&rr73));
    assert_eq!(s.logged(), [HIS], "our RR73 has logged the QSO");

    s.round(vec![standard(OWN, OTHER, "-10")]);
    s.round(vec![standard(OWN, OTHER, "RR73")]);
    s.round(Vec::new());
    assert_eq!(s.logged(), [HIS, OTHER], "another station worked since");

    // The CQ of the other one is decoded first, and stands below him.
    let repeat = to_me("R-12");
    let again = vec![other_cq.clone(), repeat.clone()];
    assert_eq!(s.round(again.clone()), None);
    for answer in 1..=answers {
        let top = s.top_line();
        assert_eq!(top.decoded_message.content, repeat.content);
        assert_eq!(top.result_kind, Some(RankingResultKind::CallsOwnCallsign));
        assert_eq!(s.message().as_ref(), Some(&rr73), "answer {answer}");
        if answer == 2 {
            // This period of his is not decoded.
            assert_eq!(s.round(vec![other_cq.clone()]).as_ref(), Some(&rr73));
            assert_eq!(s.message(), None, "one answer for each repeat");
            assert_eq!(s.round(again.clone()), None);
        } else {
            assert_eq!(s.round(again.clone()).as_ref(), Some(&rr73));
        }
    }
    for _ in 0..GOES_ON {
        assert_eq!(s.message(), None, "after the last answer");
        assert_eq!(s.row(&repeat.content).rank, None);
        assert_eq!(s.round(again.clone()), None);
    }
    assert_eq!(s.logged(), [HIS, OTHER]);
    let record = s.records().remove(0);
    assert_eq!(record.rst_sent.as_deref(), Some("-07"));
    assert_eq!(record.rst_rcvd.as_deref(), Some("-12"));
}

// Proves: TC-039-062
#[test]
fn receive_turning_not_ready_ends_the_qso_at_once_and_nothing_is_sent() {
    let mut s = station(strategy(auto_keys(3)));
    s.auto(true);
    s.round(vec![standard("CQ", HIS, "FN42")]);
    s.round(vec![to_me("-12")]);
    assert_eq!(s.message(), Some(format!("{HIS} {OWN} R-07")));
    s.receive_ready(false);
    assert_eq!(s.message(), None);
    assert_eq!(s.other(), None);
    for _ in 0..GOES_ON {
        assert_eq!(s.round(Vec::new()), None);
    }
    assert_eq!(s.logged(), [""; 0]);
}
