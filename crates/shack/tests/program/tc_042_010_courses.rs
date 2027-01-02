//! TC-042-010 'A DXCCEntity and a callsign on the ignoreList stay out until the operator takes them
//! off': its course, on the assembled program with TestFakes at the OutsideThings and the test's
//! clock. What holds in every course, `common::course` checks at each step: nothing is sent but the
//! messages the test names.

use wsjt_rust_ranking::RankingClass;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_ui::{StationValue, StationValueName};

use crate::common::course::{Course, Other};
use crate::common::program::{RadioSetup, Start};
use crate::common::signal::Signal;
use crate::common::TestFolder;
use crate::tc_039_062_courses::{changes_ignore_list, contest_on, with, works, works_caller};
use crate::tc_039_074_courses::{ranking_of, Row};

const COUNTRY: &str = "Japan";
const PATTERN: &str = "N5*";

/// Of the country, and calls the shack.
const COUNTRY_CALLS: Other = Other::new("JA1ABC", "PM95", 1700.0);
/// Of the country too, and calls CQ.
const COUNTRY_CQ: Other = Other::new("JH8XYZ", "QN02", 2200.0);
/// His callsign is on the list, and he calls the shack.
const CALLSIGN_CALLS: Other = Other::new("K6ABC", "CM87", 700.0);
/// The pattern names him, and he calls CQ.
const PATTERN_CQ: Other = Other::new("N5KO", "EM12", 400.0);

fn row_of<'a>(rows: &'a [Row], signal: &Signal) -> &'a Row {
    let row = rows.iter().find(|(content, ..)| *content == signal.text);
    row.expect("a row of the list")
}

/// Each of these is ignored, and the reason the page gives names the entry beside him.
#[track_caller]
fn are_ignored(rows: &[Row], ignored: &[(Signal, &str)], when: &str) {
    for (signal, entry) in ignored {
        let (content, class, why) = row_of(rows, signal);
        let is_ignored = *class == Some(RankingClass::Ignored);
        assert!(is_ignored, "{when}: {content} is ignored: {class:?}");
        let why = why.as_deref().unwrap_or_default();
        let is_named = why.contains("ignore list") && why.contains(entry);
        assert!(
            is_named,
            "{when}: {content}: the reason names {entry}: {why}"
        );
    }
}

/// The entries of the list, as the page shows them.
#[track_caller]
fn ignore_list(course: &Course) -> Vec<String> {
    match course
        .program
        .station_value(A, StationValueName::IgnoreList)
    {
        Some(StationValue::IgnoreList(entries)) => entries,
        other => panic!("the ignore list on the page: {other:?}"),
    }
}

/// The OtherStations for which it rang since the start because they call the shack.
#[track_caller]
fn rang_for(course: &Course) -> Vec<String> {
    let history = StationValueName::OperatorAlertHistory;
    match course.program.station_value(A, history) {
        Some(StationValue::OperatorAlertHistory(alerts)) => {
            alerts.into_iter().map(|alert| alert.callsign).collect()
        }
        other => panic!("the alerts on the page: {other:?}"),
    }
}

/// The operator leaves out a country, a callsign and a pattern in one place. Else Auto works an
/// OtherStation he wants no QSO with, in a contest or after a change of the strategy, or his list
/// is lost at the next start; or a country taken off stays lost without a reason he sees.
// Proves: TC-042-010
#[test]
fn a_country_a_callsign_and_a_pattern_stay_out_under_strategies_a_contest_and_a_restart_until_taken_off(
) {
    /// Whom Auto works meanwhile, each of another country, since a strategy may want a new one.
    const WORKED: [Other; 3] = [
        Other::new("DL1XYZ", "JN58", 1200.0),
        Other::new("G4ABC", "IO91", 1200.0),
        Other::new("VE3ABC", "FN03", 1200.0),
    ];
    let of_the_country = [
        (COUNTRY_CALLS.calls(), COUNTRY),
        (COUNTRY_CQ.cq(""), COUNTRY),
    ];
    let of_the_others = [
        (CALLSIGN_CALLS.calls(), CALLSIGN_CALLS.callsign),
        (PATTERN_CQ.cq(""), PATTERN),
    ];
    let ignored = [of_the_country.clone(), of_the_others.clone()].concat();
    let signals = |of: &[(Signal, &str)]| -> Vec<Signal> {
        of.iter().map(|(signal, _)| signal.clone()).collect()
    };
    let on_the_band = signals(&ignored);

    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    let entries = [CALLSIGN_CALLS.callsign, COUNTRY, PATTERN];
    for entry in entries {
        changes_ignore_list(&course, entry, true);
    }
    assert_eq!(ignore_list(&course), entries);

    let under = ["Default", "New DXCC on Band and Mode", "the contest"];
    for (selection, worked) in under.into_iter().zip(WORKED) {
        if selection == "the contest" {
            let mut contest = contest_on("20m");
            contest.auto_keys.cq_when_idle = false;
            course.program.contest_selected(A, contest);
        } else {
            course.program.strategy_selected(A, selection);
        }
        course.sets_auto(true);
        for _ in 0..2 {
            let rows = ranking_of(&course, &on_the_band);
            are_ignored(&rows, &ignored, selection);
            course.sends_nothing(1);
        }
        let rows = ranking_of(&course, &with(worked.cq(""), &on_the_band));
        are_ignored(&rows, &ignored, selection);
        let cq = course.program.heard(A, &worked.cq("").text).expect("heard");
        let tops = course.program.top_rows(A, cq.period_start_ms);
        let (top, _) = tops.last().expect("the list of the period");
        assert_eq!(top.decoded_message.content, cq.content, "{selection}");
        assert_eq!(
            top.contest_result.is_some(),
            selection == "the contest",
            "inconclusive: the list is one of {selection}"
        );
        works(&mut course, &worked, &on_the_band);
        course.sets_auto(false);
    }
    let rang = rang_for(&course);
    for (signal, _) in &ignored {
        let is_silent = rang.iter().all(|call| !signal.text.contains(call));
        assert!(is_silent, "no ring for {}: {rang:?}", signal.text);
    }
    course.closes();

    let again = course.program.started_again(&start);
    let mut course = Course::of(again, OperatingMode::Ft4);
    assert_eq!(ignore_list(&course), entries, "after the restart");
    course.sets_auto(true);
    let rows = ranking_of(&course, &on_the_band);
    are_ignored(&rows, &ignored, "after the restart");
    course.sends_nothing(1);
    assert_eq!(rang_for(&course), [""; 0], "after the restart");
    course.sets_auto(false);

    changes_ignore_list(&course, COUNTRY, false);
    assert_eq!(ignore_list(&course), [CALLSIGN_CALLS.callsign, PATTERN]);
    let rows = ranking_of(&course, &on_the_band);
    for ((signal, _), its) in of_the_country
        .iter()
        .zip([RankingClass::CallsUs, RankingClass::CallsCQ])
    {
        let (content, class, why) = row_of(&rows, signal);
        assert_eq!(*class, Some(its), "{content} may be called again: {why:?}");
    }
    are_ignored(&rows, &of_the_others, "the country taken off");
    // With Auto off nobody is called; once it is on, he still waits and is answered.
    course.sends_nothing(1);
    course.sets_auto(true);
    let still_ignored = signals(&of_the_others);
    let others = with(COUNTRY_CQ.cq(""), &still_ignored);
    works_caller(&mut course, &COUNTRY_CALLS, &others);
    let rang = rang_for(&course);
    assert!(rang.contains(&COUNTRY_CALLS.callsign.into()), "{rang:?}");
    assert!(!rang.contains(&CALLSIGN_CALLS.callsign.into()), "{rang:?}");
    course.hears_all(&others);
    works(&mut course, &COUNTRY_CQ, &still_ignored);
    course.hears_all(&still_ignored);
    course.ends();
}
