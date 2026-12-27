//! TC-050-005 'The lines of the controls' (CL-050-05). The time a logged line stands is measured on
//! the TestFake of the page's clock.

use crate::prelude::*;
use wsjt_rust_auto::{LeaveCount, LeaveReason, Leaving};
use wsjt_rust_shacklog::{LogQSO, QSOKept};

const MESSAGE: &str = "K1ABC HB9BLA -12";
const LIMIT_LINE: &str = "Hound limit reached · not sending";

/// The base station with each of these values given anew.
fn station_with(changed: Vec<StationValue>) -> Vec<StationValue> {
    changed.into_iter().fold(station_base(A), with_station)
}

/// A station in a QSO with K1ABC with Auto off.
fn in_qso() -> Vec<StationValue> {
    station_with(vec![
        StationValue::MessageToSend(Some(MESSAGE.into())),
        StationValue::OtherCallsign(Some("K1ABC".into())),
    ])
}

/// What the QSO gives once a Hound's limit has halted its sending.
fn limit_reached() -> Vec<StationValue> {
    vec![
        StationValue::MessageToSend(None),
        StationValue::HoundLimitReached(true),
    ]
}

fn busy_with(callsign: Option<&str>) -> StationValue {
    StationValue::BusyWith(callsign.map(String::from))
}

/// The station gives these values while the page is open.
fn give(page: &mut Page, values: Vec<StationValue>) {
    page.station(A, values);
    page.settle();
}

fn shown_line(page: &mut Page, name: &str) -> String {
    page.text(&a(&line(name))).unwrap_or_default()
}

/// The place of the message to send, and the line of whom the other station works.
#[track_caller]
fn assert_lines(page: &mut Page, message: &str, busy: &str) {
    assert_eq!(shown_line(page, "message_to_send"), message);
    assert_eq!(shown_line(page, "busy_with"), busy);
}

/// Without a leave count the message to send stands alone. The count follows it, as it changes, in
/// the words Auto's line has for the same count once it is Auto's; then the message stands alone
/// again.
// Proves: TC-050-005
#[test]
fn the_leave_count_follows_the_message_to_send_in_the_words_of_autos_line() {
    let mut page = open(in_qso());
    assert_lines(&mut page, MESSAGE, "");
    assert_eq!(shown_line(&mut page, "left"), "");
    assert_eq!(shown_line(&mut page, "logged"), "");
    for (remaining, staying) in [(3, false), (2, false), (2, true)] {
        let count = StationValue::LeaveCount(Some(LeaveCount { remaining, staying }));
        give(&mut page, vec![StationValue::AutoOn(false), count]);
        let shown = shown_line(&mut page, "message_to_send");
        let words = shown
            .strip_prefix(&format!("{MESSAGE} · "))
            .unwrap_or_else(|| panic!("the count follows the message: {shown}"))
            .to_owned();
        assert!(words.contains(&remaining.to_string()), "{words}");

        give(&mut page, vec![StationValue::AutoOn(true)]);
        assert_lines(&mut page, MESSAGE, "");
        let autos = shown_line(&mut page, "auto");
        assert!(autos.contains(&words), "{words} in Auto's line: {autos}");
    }
}

/// The line stands while the manual selector gives it, so not for the station Auto left.
// Proves: TC-050-005
#[test]
fn the_station_given_up_last_shows_with_the_reason_in_words() {
    let mut page = open(in_qso());
    for (leave_reason, literal) in [
        (LeaveReason::Repetitions, "repetitions"),
        (LeaveReason::Gone, "gone"),
        (LeaveReason::TxChangesUsed, "tx_changes_used"),
    ] {
        let left = Leaving {
            other_callsign: "K1ABC".into(),
            leave_reason,
        };
        let given_up = vec![
            StationValue::MessageToSend(None),
            StationValue::OtherCallsign(None),
            StationValue::Left(Some(left)),
        ];
        give(&mut page, given_up);
        let words = in_words(&mut page, "left", literal);
        assert_eq!(
            shown_line(&mut page, "left"),
            format!("K1ABC left · {words}")
        );
        assert_lines(&mut page, "", "");
    }
    give(&mut page, vec![StationValue::AutoOn(true)]);
    assert_eq!(shown_line(&mut page, "left"), "", "Auto's own");
    let next_start = vec![StationValue::AutoOn(false), StationValue::Left(None)];
    give(&mut page, next_start);
    assert_eq!(shown_line(&mut page, "left"), "");
}

/// No QSO, and a message to send that is gone without a limit.
// Proves: TC-050-005
#[test]
fn without_a_message_to_send_its_place_is_empty() {
    let mut page = open_base();
    assert_lines(&mut page, "", "");
    let mut page = open(in_qso());
    give(&mut page, vec![StationValue::MessageToSend(None)]);
    assert_lines(&mut page, "", "");
}

/// The line goes with the limit.
// Proves: TC-050-005
#[test]
fn a_limit_of_the_hound_reached_shows_in_the_place_of_the_message() {
    let mut page = open(in_qso());
    give(&mut page, limit_reached());
    assert_lines(&mut page, LIMIT_LINE, "");
    give(&mut page, vec![StationValue::HoundLimitReached(false)]);
    assert_lines(&mut page, "", "");
}

// Proves: TC-050-005
#[test]
fn the_next_message_to_send_takes_the_place_of_the_limit() {
    let mut page = open(in_qso());
    give(&mut page, limit_reached());
    assert_lines(&mut page, LIMIT_LINE, "");
    let next = vec![
        StationValue::MessageToSend(Some("K1ABC HB9BLA R-12".into())),
        StationValue::HoundLimitReached(false),
    ];
    // Each value in a message of its own, as they may come.
    for value in next {
        give(&mut page, vec![value]);
    }
    assert_lines(&mut page, "K1ABC HB9BLA R-12", "");
}

// Proves: TC-050-005
#[test]
fn whom_the_other_station_works_shows_in_a_line_of_its_own() {
    let mut page = open(in_qso());
    give(&mut page, vec![busy_with(Some("DL1XYZ"))]);
    assert_lines(&mut page, MESSAGE, "K1ABC works DL1XYZ");
}

// Proves: TC-050-005-P
// Factor: otherStationBusy=busy; a callsign not resolved, from the requirement
#[test]
fn a_callsign_not_resolved_shows_as_given() {
    let mut page = open(with_station(in_qso(), busy_with(Some("<...>"))));
    assert_eq!(shown_line(&mut page, "busy_with"), "K1ABC works <...>");
}

// Proves: TC-050-005
#[test]
fn whom_the_other_station_works_shows_with_auto_on() {
    let mut values = with_station(in_qso(), busy_with(Some("DL1XYZ")));
    values = with_station(values, StationValue::AutoOn(true));
    let mut page = open(values);
    assert_lines(&mut page, MESSAGE, "K1ABC works DL1XYZ");
}

// Proves: TC-050-005
#[test]
fn whom_the_other_station_works_shows_beside_the_limit_reached() {
    let mut page = open(with_station(in_qso(), busy_with(Some("DL1XYZ"))));
    give(&mut page, limit_reached());
    assert_lines(&mut page, LIMIT_LINE, "K1ABC works DL1XYZ");
}

// Proves: TC-050-005
#[test]
fn the_line_of_whom_he_works_goes_when_he_is_no_longer_busy() {
    let mut page = open(with_station(in_qso(), busy_with(Some("DL1XYZ"))));
    assert_eq!(shown_line(&mut page, "busy_with"), "K1ABC works DL1XYZ");
    give(&mut page, vec![busy_with(None)]);
    assert_lines(&mut page, MESSAGE, "");
}

fn kept(letter: &str) -> SourcedItem {
    sourced(StationItem::QsoKept(QSOKept {
        qso: LogQSO {
            contact_id: "c-0001".into(),
            station_letter: letter.into(),
            call: "K1ABC".into(),
            qso_date: "20261220".into(),
            time_on: "120130".into(),
        },
    }))
}

// Proves: TC-050-005-P, TC-050-005-E
// Factor: log=kept
#[test]
fn a_qso_kept_shows_logged_for_logged_seconds() {
    let mut page = open(in_qso());
    let seconds = page_constant("MESSAGE_LINES", "LOGGED_SECONDS");
    page.item(A, kept("A"));
    assert_eq!(shown_line(&mut page, "logged"), "✓ Logged K1ABC");
    page.advance(seconds as u64 * 1000 - 1);
    assert_eq!(
        shown_line(&mut page, "logged"),
        "✓ Logged K1ABC",
        "just before its time"
    );
    page.advance(1);
    assert_eq!(shown_line(&mut page, "logged"), "", "gone at its time");
}

// Proves: TC-050-005-N
// Factor: log=otherStation
#[test]
fn a_qso_kept_of_another_station_shows_no_line() {
    let mut page = open(in_qso());
    page.item(A, kept("B"));
    assert_eq!(shown_line(&mut page, "logged"), "");
}
