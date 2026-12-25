//! TC-000-007 'Auto works stations one after another', on the assembled program with TestFakes at
//! the OutsideThings and the test's clock: Auto calls the first station that can be called, calls
//! CQ where none can be, and works by the contest selected for the shack.

use std::collections::BTreeSet;

use wsjt_rust_ranking::RankedList;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, OperatingMode};
use wsjt_rust_shack::UiChange;
use wsjt_rust_ui::StationItem;

use crate::common::program::{
    taken, RadioSetup, Start, TestProgram, CALLSIGN, GRID, OTHER, OTHER_GRID, PERIOD_MS,
};
use crate::common::signal::{self, Signal};
use crate::common::TestFolder;

/// A second station on the band.
const SECOND: &str = "DL1XYZ";
const SECOND_GRID: &str = "JO31";

/// Our messages of a QSO by a call, each with what the other station says to it.
const CALLED: [(&str, &str); 2] = [(GRID, "-10"), ("R", "RR73")];

fn active(folder: &TestFolder) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat))
}

fn auto_on(program: &TestProgram) {
    assert!(taken(&program.set_auto(A, true)));
    program.run_until("Auto on", |p| p.auto_on(A));
}

fn heard(text: &str, hz: f64) -> Signal {
    signal::signal(text, hz).snr(-5.0)
}

/// The RankedLists of complete periods the station has shown, the last one of each period, in
/// order.
fn lists(program: &TestProgram) -> Vec<RankedList> {
    let mut lists: Vec<RankedList> = Vec::new();
    for change in program.shown() {
        let UiChange::StationItem(A, sourced) = &*change else {
            continue;
        };
        let StationItem::RankedList(list) = &sourced.item else {
            continue;
        };
        if !list.period_decoded.complete {
            continue;
        }
        let period = list.period_decoded.period_start_ms;
        lists.retain(|l| l.period_decoded.period_start_ms != period);
        lists.push((**list).clone());
    }
    lists
}

/// The station calls on the band until Auto's message goes to it.
#[track_caller]
fn auto_calls(program: &TestProgram, callsign: &str, says: &str) {
    let ours = format!("{callsign} {CALLSIGN}");
    let cq = [heard(says, 1200.0)];
    program.called_until("Auto's call", OperatingMode::Ft8, &cq, |p, _| {
        p.message_to_send(A).is_some_and(|m| m.starts_with(&ours))
    });
}

// Proves: TC-000-007-P
#[test]
fn auto_works_a_station_stays_on_and_calls_the_next_one() {
    let folder = TestFolder::new();
    let program = active(&folder);
    auto_on(&program);
    auto_calls(&program, OTHER, &format!("CQ {OTHER} {OTHER_GRID}"));
    program.worked_by_steps(A, OTHER, &CALLED);
    assert_eq!(program.logged_calls(A), [OTHER]);
    assert!(program.auto_on(A), "Auto stays on");
    auto_calls(&program, SECOND, &format!("CQ {SECOND} {SECOND_GRID}"));
    let ours = format!("{SECOND} {CALLSIGN}");
    program.on_air_with(A, "the call of the next station", |m| m.starts_with(&ours));
    assert!(program.auto_on(A), "Auto stays on");
}

// Proves: TC-000-007-P
// Factor: course=callCQ
#[test]
fn auto_calls_cq_when_idle_and_works_the_station_that_answers() {
    let folder = TestFolder::new();
    let program = active(&folder);
    let strategies = program.strategies();
    let when_idle = strategies.iter().find(|s| s.auto_keys.cq_when_idle);
    let when_idle = when_idle.expect("a strategy with CQ when idle");
    assert!(taken(&program.select_strategy(A, &when_idle.name)));
    program.run_until("the strategy selected", |p| {
        p.selected_strategy(A).as_ref() == Some(&when_idle.name)
    });
    // Well after one period's list and before the next, so that none comes between the count and
    // Auto on.
    program.to_next_period();
    program.run(PERIOD_MS / 3);
    let before = lists(&program).len();
    auto_on(&program);
    program.run_until("Auto's CQ", |p| p.message_to_send(A).is_some());
    let taken_lists = (lists(&program).len() - before) as i64;
    assert_eq!(
        taken_lists, when_idle.auto_keys.cq_wait_periods,
        "the lists before the CQ"
    );
    let cq = format!("CQ {CALLSIGN} {GRID}");
    program.on_air_with(A, "the CQ on the air", |m| m == cq);

    let answer = [heard(&format!("{CALLSIGN} {OTHER} {OTHER_GRID}"), 1200.0)];
    let ours = format!("{OTHER} {CALLSIGN}");
    program.called_until("the QSO started", OperatingMode::Ft8, &answer, |p, _| {
        p.message_to_send(A).is_some_and(|m| m.starts_with(&ours))
    });
    // Our report has a sign, and our Tx4 is RRR in a new FT8 QSO ('CL-010-12').
    program.worked_by_steps(A, OTHER, &[("", "R-10"), ("RRR", "73")]);
    assert_eq!(program.logged_calls(A), [OTHER]);
    assert!(program.auto_on(A), "Auto stays on");
}

// Proves: TC-000-007-P
// Factor: selectedKind=aContest
#[test]
fn auto_works_the_first_station_of_the_list_under_a_contest() {
    let folder = TestFolder::new();
    let program = active(&folder);
    // The exchange of WW Digi is the grid locator, which the station can always send.
    let contests = program.contests();
    let contest = contests
        .iter()
        .find(|c| c.contest_special_activity == Activity::WwDigi)
        .expect("WW Digi among the shipped contests");
    assert!(taken(&program.select_contest(A, Some(contest.id.clone()))));
    program.run_until("its activity in force", |p| {
        p.activity_in_force(A) == Some(Activity::WwDigi)
    });
    auto_on(&program);

    let calls = [
        heard(&format!("CQ WW {OTHER} {OTHER_GRID}"), 1200.0),
        heard(&format!("CQ WW {SECOND} {SECOND_GRID}"), 1800.0),
    ];
    let mut called = None;
    program.called_until("Auto's call", OperatingMode::Ft8, &calls, |p, _| {
        called = [OTHER, SECOND].into_iter().find(|callsign| {
            let ours = format!("{callsign} {CALLSIGN}");
            p.message_to_send(A).is_some_and(|m| m.starts_with(&ours))
        });
        called.is_some()
    });
    let called = called.expect("the station called");
    let shown = lists(&program);
    let list = shown.last().expect("the list shown");
    let ranked = list.ranked_messages.iter().filter(|m| m.rank.is_some());
    let order: Vec<&str> = ranked
        .filter_map(|m| {
            let content = &m.decoded_message.content;
            [OTHER, SECOND].into_iter().find(|c| content.contains(c))
        })
        .collect();
    let both: BTreeSet<&str> = order.iter().copied().collect();
    assert_eq!(both.len(), 2, "both stations can be called: {list:?}");
    assert_eq!(called, order[0], "the first of the list: {order:?}");

    let his_grid = if called == OTHER {
        OTHER_GRID
    } else {
        SECOND_GRID
    };
    // The grid locators are exchanged, and our Tx4 is RRR in FT8 ('CL-010-12').
    let his_exchange = format!("R {his_grid}");
    program.worked_by_steps(A, called, &[(GRID, &his_exchange), ("RRR", "73")]);
    assert_eq!(program.logged_calls(A), [called]);
    assert!(program.auto_on(A), "Auto stays on");
}
