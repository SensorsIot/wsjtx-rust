//! TC-039-032 'An operating strategy selected, not selected and in force again' ('CL-063-03'), on
//! the assembled program with the radio over CAT.

use wstx_settings::StationLetter::A;
use wstx_settings::{Activity, WhatRuns};
use wstx_ui::{ActAnswer, AnswerItem, StrategySelectionRefused};

use crate::common::program::{kept_record, taken, RadioSetup, Start, TestProgram, PERIOD_MS};
use crate::common::TestFolder;

/// The built-in strategy a station has at its first start.
const DEFAULT: &str = wstx_settings::builtin_operating_strategies::DEFAULT_NAME;
const MINE: &str = "Mine";

fn active(folder: &TestFolder) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat))
}

#[track_caller]
fn unchanged_and_not_kept(program: &TestProgram, folder_program: &std::path::Path) {
    program.run(PERIOD_MS);
    assert_eq!(program.selected_strategy(A).as_deref(), Some(DEFAULT));
    assert_eq!(kept_record(folder_program, "A"), None, "no record written");
}

// Proves: TC-039-032-P
// Factor: strategyNamed=heldStrategy
// Factor: strategyMoment=withoutContest
// Factor: underAuto=false
#[test]
fn a_held_strategy_is_selected_and_kept() {
    let folder = TestFolder::new();
    let program = active(&folder);
    assert_eq!(program.selected_strategy(A).as_deref(), Some(DEFAULT));
    program.create_strategy(MINE);
    assert!(taken(&program.select_strategy(A, MINE)));
    program.run_until("Mine selected", |p| {
        p.selected_strategy(A).as_deref() == Some(MINE)
    });
    program.run_until("Mine kept in the record", |p| {
        kept_record(&p.program_directory, "A").is_some_and(|r| r.selected_strategy.name == MINE)
    });
}

// Proves: TC-039-032-P
// Factor: strategyNamed=selectedOne
#[test]
fn the_selected_strategy_named_again_changes_nothing() {
    let folder = TestFolder::new();
    let program = active(&folder);
    let _answer = program.select_strategy(A, DEFAULT);
    unchanged_and_not_kept(&program, &program.program_directory);
}

// Proves: TC-039-032-N
// Factor: strategyNamed=unknownName
#[test]
fn an_unknown_name_changes_nothing() {
    let folder = TestFolder::new();
    let program = active(&folder);
    let _answer = program.select_strategy(A, "Nobody's");
    unchanged_and_not_kept(&program, &program.program_directory);
    // A name differs also in its case alone: only the exact name is held.
    let _answer = program.select_strategy(A, "default");
    unchanged_and_not_kept(&program, &program.program_directory);
}

// Proves: TC-039-032-P
// Factor: strategyMoment=whileContestSelected
#[test]
fn a_strategy_selected_under_a_contest_is_in_force_after_it() {
    let folder = TestFolder::new();
    let program = active(&folder);
    program.create_strategy(MINE);
    let contest = program
        .contests()
        .into_iter()
        .find(|c| c.contest_special_activity != Activity::None)
        .expect("a contest with an activity");
    let activity = contest.contest_special_activity;
    assert!(taken(&program.select_contest(A, Some(contest.id))));
    program.run_until("the contest's activity in force", |p| {
        p.activity_in_force(A) == Some(activity)
    });
    assert!(taken(&program.select_strategy(A, MINE)));
    program.run_until("Mine selected", |p| {
        p.selected_strategy(A).as_deref() == Some(MINE)
    });
    assert_eq!(
        program.activity_in_force(A),
        Some(activity),
        "the contest holds"
    );
    assert!(taken(&program.select_contest(A, None)));
    program.run_until("the station's own activity in force", |p| {
        p.activity_in_force(A) == Some(Activity::None)
    });
    assert_eq!(
        program.selected_strategy(A).as_deref(),
        Some(MINE),
        "in force now"
    );
}

// Proves: TC-039-032-P
// Factor: strategyMoment=settingsChangeOther
#[test]
fn another_change_of_the_strategies_leaves_it_selected() {
    let folder = TestFolder::new();
    let program = active(&folder);
    program.create_strategy(MINE);
    assert!(taken(&program.select_strategy(A, MINE)));
    program.run_until("Mine selected", |p| {
        p.selected_strategy(A).as_deref() == Some(MINE)
    });
    program.create_strategy("Other");
    program.run(PERIOD_MS);
    assert_eq!(program.selected_strategy(A).as_deref(), Some(MINE));
}

// Proves: TC-039-032-N
// Factor: underAuto=true
#[test]
fn auto_on_refuses_another_strategy() {
    let folder = TestFolder::new();
    let program = active(&folder);
    program.create_strategy(MINE);
    assert!(taken(&program.set_auto(A, true)));
    program.run_until("Auto on", |p| p.auto_on(A));
    let answer = program.select_strategy(A, MINE);
    let refused = StrategySelectionRefused {
        what_runs: WhatRuns::Auto,
    };
    let expected = ActAnswer::Item(Box::new(AnswerItem::StrategySelectionRefused(refused)));
    assert_eq!(answer, expected);
    program.run(PERIOD_MS);
    assert_eq!(program.selected_strategy(A).as_deref(), Some(DEFAULT));
}
