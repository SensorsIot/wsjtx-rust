//! TC-024-015 'The activity in force kept' ('CL-024-06'), on the assembled program with the radio
//! over CAT. The contests are the shipped ones the settings hold.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, Contest, OperatingMode};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, PERIOD_MS};
use crate::common::TestFolder;

fn active(folder: &TestFolder) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat))
}

fn contest_with(program: &TestProgram, matches: impl Fn(Activity) -> bool) -> Contest {
    let contests = program.contests();
    let found = contests
        .into_iter()
        .find(|c| matches(c.contest_special_activity));
    found.expect("a shipped contest of the kind")
}

fn set_activity(program: &TestProgram, activity: Activity, exchange: Option<&str>) {
    assert!(taken(&program.set_special_activity(A, activity, exchange)));
    program.run_until("the special activity taken", |p| {
        p.special_activity(A) == Some(activity)
    });
}

fn select(program: &TestProgram, contest: &Contest) {
    assert!(taken(&program.select_contest(A, Some(contest.id.clone()))));
    program.run_until("the contest selected", |p| {
        p.selected_contest().is_some_and(|c| c.id == contest.id)
    });
}

// Proves: TC-024-015-P
// Factor: source=configActivity
// Factor: houndMode=ft8
#[test]
fn the_stations_own_activity_is_in_force_without_a_contest() {
    let folder = TestFolder::new();
    let program = active(&folder);
    assert_eq!(
        program.special_activity(A),
        Some(Activity::None),
        "none at the first start"
    );
    assert_eq!(program.qso_exchange(A), None);
    set_activity(&program, Activity::FieldDay, Some("1A EMA"));
    program.run_until("fieldDay in force", |p| {
        p.activity_in_force(A) == Some(Activity::FieldDay)
    });
    assert_eq!(program.qso_exchange(A).as_deref(), Some("1A EMA"));
}

// Proves: TC-024-015-P
// Factor: source=houndNamed
#[test]
fn hound_named_is_in_force_in_ft8() {
    let folder = TestFolder::new();
    let program = active(&folder);
    set_activity(&program, Activity::Hound, None);
    program.run_until("hound in force", |p| {
        p.activity_in_force(A) == Some(Activity::Hound)
    });
}

// Proves: TC-024-015-N
// Factor: source=houndNamed
// Factor: houndMode=ft4
#[test]
fn hound_named_in_ft4_is_none() {
    let folder = TestFolder::new();
    let program = active(&folder);
    assert!(taken(&program.set_mode(A, OperatingMode::Ft4)));
    program.run_until("FT4", |p| p.operating_mode(A) == Some(OperatingMode::Ft4));
    set_activity(&program, Activity::Hound, None);
    program.run(PERIOD_MS);
    assert_eq!(program.activity_in_force(A), Some(Activity::None));
    assert_eq!(
        program.special_activity(A),
        Some(Activity::Hound),
        "the station keeps it"
    );
}

// Proves: TC-024-015-P
// Factor: source=contestActivity
#[test]
fn a_contest_with_an_activity_puts_it_in_force() {
    let folder = TestFolder::new();
    let program = active(&folder);
    set_activity(&program, Activity::Rtty, Some("MA"));
    let contest = contest_with(&program, |a| a != Activity::None && a != Activity::Rtty);
    let activity = contest.contest_special_activity;
    select(&program, &contest);
    program.run_until("the contest's activity in force", |p| {
        p.activity_in_force(A) == Some(activity)
    });
    assert_eq!(
        program.special_activity(A),
        Some(Activity::Rtty),
        "the station keeps its own"
    );
    assert!(taken(&program.select_contest(A, None)));
    program.run_until("the station's own again", |p| {
        p.activity_in_force(A) == Some(Activity::Rtty)
    });
}

// Proves: TC-024-015-P
// Factor: source=contestWithoutActivity
#[test]
fn a_contest_without_an_activity_puts_none_in_force() {
    let folder = TestFolder::new();
    let program = active(&folder);
    set_activity(&program, Activity::FieldDay, Some("1A EMA"));
    let contest = contest_with(&program, |a| a == Activity::None);
    select(&program, &contest);
    program.run_until("none in force", |p| {
        p.activity_in_force(A) == Some(Activity::None)
    });
}

// Proves: TC-024-015-P
// Factor: source=exchangeChangedUnderContest
#[test]
fn another_exchange_under_a_field_day_contest_counts_at_once() {
    let folder = TestFolder::new();
    let program = active(&folder);
    set_activity(&program, Activity::FieldDay, Some("1A EMA"));
    let contest = contest_with(&program, |a| a == Activity::FieldDay);
    select(&program, &contest);
    program.run_until("fieldDay in force", |p| {
        p.activity_in_force(A) == Some(Activity::FieldDay)
    });
    assert!(taken(&program.set_special_activity(
        A,
        Activity::FieldDay,
        Some("2B EMA")
    )));
    program.run_until("the new exchange", |p| {
        p.qso_exchange(A).as_deref() == Some("2B EMA")
    });
    assert_eq!(
        program.activity_in_force(A),
        Some(Activity::FieldDay),
        "it stays"
    );
}
