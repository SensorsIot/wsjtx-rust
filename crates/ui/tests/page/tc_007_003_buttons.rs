//! TC-007-003 'The buttons and the activity's mark' (CL-037-04), on the page.

use crate::prelude::*;
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_settings::Activity;
use wsjt_rust_shacklog::{LogAgain, LogAgainAnswer};
use wsjt_rust_transmit::TransmitterRefusal;
use wsjt_rust_ui::AnswerItem;

/// The seven buttons of the row, left to right.
fn buttons() -> [String; 7] {
    [
        act("start_cq"),
        act("set_auto"),
        act("set_tune"),
        act("halt_qso"),
        act("log_again"),
        control("erase"),
        act("emergency_halt_request"),
    ]
}

/// The base run: the seven buttons in one row in their order, no mark, nothing given.
// Proves: TC-007-003-P
#[test]
fn the_controls_offer_the_seven_buttons_in_one_row_in_their_order() {
    let mut page = open_base();
    let mut lefts = Vec::new();
    let mut tops = Vec::new();
    for button in buttons() {
        let [left, top, _, _] = place(&mut page, &a(&format!("{} {button}", part("controls"))));
        lefts.push(left);
        tops.push(top);
    }
    assert!(
        lefts.windows(2).all(|w| w[0] < w[1]),
        "in their order: {lefts:?}"
    );
    assert!(
        tops.iter().all(|t| (t - tops[0]).abs() < 4.0),
        "in one row: {tops:?}"
    );
    let mark = page
        .text(&a(&value("special_activity")))
        .unwrap_or_default();
    assert!(mark.is_empty(), "no mark under none: {mark}");
    page.assert_no_post();
}

// Proves: TC-007-003-P
// Factor: button=cq
#[test]
fn cq_gives_the_manual_selector_a_start_cq() {
    let mut page = open_base();
    page.click(&a(&act("start_cq")));
    let post = page.one_post();
    assert_eq!(
        (post.station.as_deref(), post.name.as_str()),
        (Some("A"), "start_cq")
    );
}

// Proves: TC-007-003-P
// Factor: button=cqDuringQSO
#[test]
fn cq_during_a_qso_in_progress_is_given_at_once_too() {
    let mut page = open(base_with(StationValue::MessageToSend(Some(
        "K1ABC HB9BLA -07".into(),
    ))));
    page.click(&a(&act("start_cq")));
    assert_eq!(page.one_post().name, "start_cq");
}

// Proves: TC-007-003-P
// Factor: button=tuneOn
#[test]
fn tune_gives_transmit_a_set_tune_on() {
    let mut page = open_base();
    page.click(&a(&act("set_tune")));
    let post = page.one_post();
    assert_eq!(post.name, "set_tune");
    assert_eq!(post.get("enabled"), Some(&Json::Bool(true)));
}

// Proves: TC-007-003-P
// Factor: button=tuneOff
#[test]
fn tune_while_on_shows_its_seconds_and_gives_set_tune_off() {
    let values = with_station(
        base_with(StationValue::TuneOn(true)),
        StationValue::TuneRemainingSeconds(17),
    );
    let mut page = open(values);
    let tune = page.shown_text(&a(&act("set_tune")));
    assert!(tune.contains("17"), "the seconds left: {tune}");
    page.click(&a(&act("set_tune")));
    let post = page.one_post();
    assert_eq!(post.get("enabled"), Some(&Json::Bool(false)));
}

/// The seconds left of a Tune that is on and was given `seconds`, `ms` later on the page's clock:
/// the one number of the Tune button.
#[track_caller]
fn tune_seconds_after(page: &mut Page, seconds: i64, ms: u64) -> u64 {
    page.station(
        A,
        vec![
            StationValue::TuneOn(true),
            StationValue::TuneRemainingSeconds(seconds),
        ],
    );
    page.settle();
    page.advance(ms);
    tune_seconds(page)
}

#[track_caller]
fn tune_seconds(page: &mut Page) -> u64 {
    let text = page.shown_text(&a(&act("set_tune")));
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or_else(|_| panic!("the seconds left: {text}"))
}

/// The seconds left run down by the time passed since the last value came, and the next value takes
/// their place at once.
// Proves: TC-007-003-P
// Factor: button=tuneOn, tuneSeconds=counted
#[test]
fn the_seconds_left_of_a_tune_run_down_between_two_values() {
    let mut page = open_base();
    assert_eq!(tune_seconds_after(&mut page, 17, 0), 17);
    page.advance(3_000);
    assert_eq!(tune_seconds(&mut page), 14);
    assert_eq!(tune_seconds_after(&mut page, 16, 0), 16, "the next value");
}

/// At its end the count is 0, and it stays there.
// Proves: TC-007-003-E
// Factor: button=tuneOn, tuneSeconds=counted
#[test]
fn the_seconds_left_of_a_tune_do_not_run_below_0() {
    let mut page = open_base();
    assert_eq!(tune_seconds_after(&mut page, 2, 1_000), 1);
    page.advance(1_000);
    assert_eq!(tune_seconds(&mut page), 0);
    page.advance(5_000);
    assert_eq!(tune_seconds(&mut page), 0);
    let text = page.shown_text(&a(&act("set_tune")));
    assert!(!text.contains(['-', '−']), "not below 0: {text}");
}

// Proves: TC-007-003-N
// Factor: button=tuneOn, tuneSeconds=counted
#[test]
fn the_seconds_left_of_a_tune_stand_still_while_the_socket_is_lost() {
    let mut page = open_base();
    let before = tune_seconds_after(&mut page, 17, 3_000);
    page.eval("__wsjtRust.lose()");
    page.advance(5_000);
    assert_eq!(tune_seconds(&mut page), before);
}

// Proves: TC-007-003-P
// Factor: button=haltQSO
#[test]
fn halt_qso_gives_halt_qso() {
    let mut page = open_base();
    page.click(&a(&act("halt_qso")));
    assert_eq!(page.one_post().name, "halt_qso");
}

// Proves: TC-007-003-P
// Factor: button=haltQSO, autoOn=true
#[test]
fn halt_qso_is_offered_and_given_while_auto_is_on() {
    let mut page = open(base_with(StationValue::AutoOn(true)));
    assert_eq!(page.disabled(&a(&act("halt_qso"))), Some(false));
    page.click(&a(&act("halt_qso")));
    assert_eq!(page.one_post().name, "halt_qso");
}

fn log_again(given: bool) -> String {
    let mut page = open_base();
    let answer = AnswerItem::LogAgainAnswer(LogAgainAnswer {
        log_again: LogAgain {
            station_letter: "A".into(),
        },
        given,
    });
    answer_with(&mut page, "log_again", &answer);
    page.click(&a(&act("log_again")));
    assert_eq!(page.one_post().name, "log_again");
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&result_a())),
        "the answer of Log again shows",
    );
    page.shown_text(&result_a())
}

// Proves: TC-007-003-P
// Factor: button=logAgain
#[test]
fn log_again_given_shows_sent_again() {
    assert_eq!(log_again(true), "Log again: sent again");
}

// Proves: TC-007-003-P
// Factor: button=logAgainEmpty
#[test]
fn log_again_with_no_qso_kept_says_so() {
    assert_eq!(
        log_again(false),
        "Log again: no QSO of this station kept in this run"
    );
}

// Proves: TC-007-003-P
// Factor: button=emergencyHalt
#[test]
fn emergency_halt_gives_the_request_at_once_and_asks_nothing() {
    let mut page = open_base();
    page.click(&a(&act("emergency_halt_request")));
    let post = page.one_post();
    assert_eq!(post.name, "emergency_halt_request");
    assert_eq!(page.count("[data-overlay]"), 0, "no question");
}

// Proves: TC-007-003-P
// Factor: swrFault=true
#[test]
fn tune_is_red_while_the_halt_cause_is_an_swr_fault() {
    let mut page = open(base_with(StationValue::EmergencyHaltCause(Some(
        HaltCause::SwrFault,
    ))));
    assert_eq!(
        page.attr(&a(&act("set_tune")), "data-state").as_deref(),
        Some("red")
    );
}

// Proves: TC-007-003-P
// Factor: swrFault=true
#[test]
fn tune_is_red_while_transmit_gives_the_swr_fault_lasting() {
    let mut page = open(base_with(StationValue::TransmitterRefusal(Some(
        TransmitterRefusal::SwrFaultLasts,
    ))));
    assert_eq!(
        page.attr(&a(&act("set_tune")), "data-state").as_deref(),
        Some("red")
    );
}

// Proves: TC-007-003-N
// Factor: swrFault=true
#[test]
fn tune_is_not_red_once_the_swr_fault_has_gone() {
    let mut page = open(base_with(StationValue::EmergencyHaltCause(Some(
        HaltCause::SwrFault,
    ))));
    page.station(A, vec![StationValue::EmergencyHaltCause(None)]);
    page.settle();
    assert_ne!(
        page.attr(&a(&act("set_tune")), "data-state").as_deref(),
        Some("red")
    );
}

fn mark(activity: Activity, verified: bool) -> (String, Option<String>) {
    let values = with_station(
        base_with(StationValue::SpecialActivity(activity)),
        StationValue::HoundVerified(verified),
    );
    let mut page = open(values);
    let selector = a(&value("special_activity"));
    (
        page.shown_text(&selector),
        page.attr(&selector, "data-state"),
    )
}

// Proves: TC-007-003-P
// Factor: activity=fieldDay
#[test]
fn field_day_shows_its_name_as_a_plain_mark() {
    let (text, state) = mark(Activity::FieldDay, false);
    assert!(text.contains("Field Day"), "the mark: {text}");
    assert_eq!(state, None);
}

// Proves: TC-007-003-P
// Factor: activity=houndVerified
#[test]
fn a_verified_hound_shows_its_mark_green() {
    let (text, state) = mark(Activity::Hound, true);
    assert!(text.contains("Hound"), "the mark: {text}");
    assert_eq!(state.as_deref(), Some("green"));
}

// Proves: TC-007-003-P
// Factor: activity=houndNotVerified
#[test]
fn a_hound_not_verified_shows_its_mark_red() {
    let (_, state) = mark(Activity::Hound, false);
    assert_eq!(state.as_deref(), Some("red"));
}
