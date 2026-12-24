//! TC-050-005 'The lines of the controls' (CL-050-05). The time a logged line stands is measured on
//! the TestFake of the page's clock.

use crate::prelude::*;
use wsjt_rust_manualselector::{HeldStartRefused, WaitingStart};
use wsjt_rust_qso::{RepetitionCount, StartRefusal};
use wsjt_rust_shacklog::{LogQSO, QSOKept};

const MESSAGE: &str = "K1ABC HB9BLA -12";
const LIMIT_LINE: &str = "Repetition limit reached · not sending";

/// The QSO gives the message to send this count of a limit of 6.
fn count(transmissions: u32) -> StationValue {
    let limit = 6;
    StationValue::RepetitionCount(Some(RepetitionCount {
        transmissions,
        limit,
    }))
}

/// The base station with each of these values given anew.
fn station_with(changed: Vec<StationValue>) -> Vec<StationValue> {
    changed.into_iter().fold(station_base(A), with_station)
}

/// A station in a QSO with K1ABC with Auto off, its message to send sent 3 times.
fn in_qso() -> Vec<StationValue> {
    station_with(vec![
        StationValue::MessageToSend(Some(MESSAGE.into())),
        StationValue::OtherCallsign(Some("K1ABC".into())),
        count(3),
    ])
}

/// What the QSO gives once the repetition limit has halted its sending.
fn limit_reached() -> Vec<StationValue> {
    vec![
        StationValue::MessageToSend(None),
        StationValue::RepetitionCount(None),
        StationValue::RepetitionLimitReached(true),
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

/// The base run: the message to send shows with its count, which follows each transmission and the
/// limit; the other station is not busy, no start waits, nothing logged.
// Proves: TC-050-005-P
#[test]
fn the_message_to_send_shows_with_its_count_of_the_limit() {
    let mut page = open(in_qso());
    assert_lines(&mut page, "K1ABC HB9BLA -12 · 3 of 6", "");
    assert_eq!(shown_line(&mut page, "after_this_qso"), "");
    assert_eq!(shown_line(&mut page, "logged"), "");
    give(&mut page, vec![count(4)]);
    assert_lines(&mut page, "K1ABC HB9BLA -12 · 4 of 6", "");
    let raised = RepetitionCount {
        transmissions: 4,
        limit: 9,
    };
    let raised = StationValue::RepetitionCount(Some(raised));
    give(&mut page, vec![raised]);
    assert_lines(&mut page, "K1ABC HB9BLA -12 · 4 of 9", "");
    give(&mut page, vec![count(0)]);
    assert_lines(&mut page, "K1ABC HB9BLA -12 · 0 of 6", "");
}

// Proves: TC-050-005-P
// Factor: countGiven=whileAutoOn
#[test]
fn with_auto_on_the_message_to_send_stands_alone() {
    let mut page = open(in_qso());
    let auto_on = vec![
        StationValue::AutoOn(true),
        StationValue::RepetitionCount(None),
    ];
    give(&mut page, auto_on);
    assert_lines(&mut page, MESSAGE, "");
    give(&mut page, vec![StationValue::AutoOn(false), count(3)]);
    assert_lines(&mut page, "K1ABC HB9BLA -12 · 3 of 6", "");
}

/// No QSO, and a message to send that is gone without a limit.
// Proves: TC-050-005-P
// Factor: messagePlace=absent
#[test]
fn without_a_message_to_send_its_place_is_empty() {
    let mut page = open_base();
    assert_lines(&mut page, "", "");
    let mut page = open(in_qso());
    let gone = vec![
        StationValue::MessageToSend(None),
        StationValue::RepetitionCount(None),
    ];
    give(&mut page, gone);
    assert_lines(&mut page, "", "");
}

/// The line goes with the limit.
// Proves: TC-050-005-P
// Factor: messagePlace=houndLimitReached
#[test]
fn a_limit_of_the_hound_reached_shows_in_the_place_of_the_message() {
    let mut page = open(in_qso());
    let halted = vec![
        StationValue::MessageToSend(None),
        StationValue::RepetitionCount(None),
        StationValue::HoundLimitReached(true),
    ];
    give(&mut page, halted);
    assert_lines(&mut page, "Hound limit reached · not sending", "");
    give(&mut page, vec![StationValue::HoundLimitReached(false)]);
    assert_lines(&mut page, "", "");
}

/// Also while the last transmission allowed still runs to its end.
// Proves: TC-050-005-P
// Factor: messagePlace=limitReached
#[test]
fn the_repetition_limit_reached_shows_in_the_place_of_the_message() {
    let mut page = open(in_qso());
    give(&mut page, vec![StationValue::OnAir(true)]);
    give(&mut page, limit_reached());
    assert_lines(&mut page, LIMIT_LINE, "");
    give(&mut page, vec![StationValue::OnAir(false)]);
    assert_lines(&mut page, LIMIT_LINE, "");
}

// Proves: TC-050-005-P
// Factor: messagePlace=nextAfterLimit
#[test]
fn the_next_message_to_send_takes_the_place_of_the_limit() {
    let mut page = open(in_qso());
    give(&mut page, limit_reached());
    assert_lines(&mut page, LIMIT_LINE, "");
    let next = vec![
        StationValue::MessageToSend(Some("K1ABC HB9BLA R-12".into())),
        count(0),
        StationValue::RepetitionLimitReached(false),
    ];
    // Each value in a message of its own, as they may come.
    for value in next {
        give(&mut page, vec![value]);
    }
    assert_lines(&mut page, "K1ABC HB9BLA R-12 · 0 of 6", "");
}

// Proves: TC-050-005-P
// Factor: otherStationBusy=busy
#[test]
fn whom_the_other_station_works_shows_in_a_line_of_its_own() {
    let mut page = open(in_qso());
    give(&mut page, vec![busy_with(Some("DL1XYZ"))]);
    assert_lines(&mut page, "K1ABC HB9BLA -12 · 3 of 6", "K1ABC works DL1XYZ");
}

// Proves: TC-050-005-P
// Factor: otherStationBusy=busy; a callsign not resolved, from the requirement
#[test]
fn a_callsign_not_resolved_shows_as_given() {
    let mut page = open(with_station(in_qso(), busy_with(Some("<...>"))));
    assert_eq!(shown_line(&mut page, "busy_with"), "K1ABC works <...>");
}

// Proves: TC-050-005-P
// Factor: otherStationBusy=busy, countGiven=whileAutoOn; from the requirement
#[test]
fn whom_the_other_station_works_shows_with_auto_on() {
    let mut values = with_station(in_qso(), busy_with(Some("DL1XYZ")));
    values = with_station(values, StationValue::AutoOn(true));
    values = with_station(values, StationValue::RepetitionCount(None));
    let mut page = open(values);
    assert_lines(&mut page, MESSAGE, "K1ABC works DL1XYZ");
}

// Proves: TC-050-005-P
// Factor: otherStationBusy=busy, messagePlace=limitReached; from the requirement
#[test]
fn whom_the_other_station_works_shows_beside_the_limit_reached() {
    let mut page = open(with_station(in_qso(), busy_with(Some("DL1XYZ"))));
    give(&mut page, limit_reached());
    assert_lines(&mut page, LIMIT_LINE, "K1ABC works DL1XYZ");
}

// Proves: TC-050-005-P
// Factor: otherStationBusy=busyEnded
#[test]
fn the_line_of_whom_he_works_goes_when_he_is_no_longer_busy() {
    let mut page = open(with_station(in_qso(), busy_with(Some("DL1XYZ"))));
    assert_eq!(shown_line(&mut page, "busy_with"), "K1ABC works DL1XYZ");
    give(&mut page, vec![busy_with(None)]);
    assert_lines(&mut page, "K1ABC HB9BLA -12 · 3 of 6", "");
}

// Proves: TC-050-005-P
// Factor: waiting=cq
#[test]
fn a_cq_that_waits_shows_after_this_qso_cq() {
    let values = with_station(
        in_qso(),
        StationValue::WaitingStart(Some(WaitingStart {
            other_callsign: None,
        })),
    );
    let mut page = open(values);
    assert_eq!(
        shown_line(&mut page, "after_this_qso"),
        "After this QSO: CQ"
    );
}

// Proves: TC-050-005-P
// Factor: waiting=call
#[test]
fn a_call_that_waits_shows_its_callsign() {
    let values = with_station(
        in_qso(),
        StationValue::WaitingStart(Some(WaitingStart {
            other_callsign: Some("DL1XYZ".into()),
        })),
    );
    let mut page = open(values);
    assert_eq!(
        shown_line(&mut page, "after_this_qso"),
        "After this QSO: call DL1XYZ"
    );
}

/// Every reason a start began nothing for, with its literal.
const REASONS: [(StartRefusal, &str); 7] = [
    (StartRefusal::SliceNotLive, "slice_not_live"),
    (
        StartRefusal::CallsignOrGridUnusable,
        "callsign_or_grid_unusable",
    ),
    (StartRefusal::HoundCallsNoCq, "hound_calls_no_cq"),
    (StartRefusal::StationNotCallable, "station_not_callable"),
    (StartRefusal::NoQsoExchange, "no_qso_exchange"),
    (
        StartRefusal::ContestSerialTooHigh,
        "contest_serial_too_high",
    ),
    (StartRefusal::CallsignsNotSendable, "callsigns_not_sendable"),
];

fn held_refused(other_callsign: Option<&str>, reason: StartRefusal) -> StationValue {
    StationValue::HeldStartRefused(Some(HeldStartRefused {
        other_callsign: other_callsign.map(String::from),
        reason,
    }))
}

/// It takes the place of the start that waited, each reason in words of its own, and goes once the
/// manual selector no longer gives it.
// Proves: TC-050-005-P
// Factor: waiting=heldCallRefused
#[test]
fn a_held_call_refused_shows_its_callsign_and_the_reason_in_words() {
    let waits = StationValue::WaitingStart(Some(WaitingStart {
        other_callsign: Some("DL1XYZ".into()),
    }));
    let mut page = open(with_station(station_base(A), waits));
    give(&mut page, vec![StationValue::WaitingStart(None)]);
    assert_eq!(shown_line(&mut page, "after_this_qso"), "");
    let mut all = Vec::new();
    for (reason, literal) in REASONS {
        give(&mut page, vec![held_refused(Some("DL1XYZ"), reason)]);
        let shown = shown_line(&mut page, "after_this_qso");
        let words = shown
            .strip_prefix("Not started: call DL1XYZ · ")
            .unwrap_or_else(|| panic!("{literal}: {shown}"))
            .to_owned();
        assert!(words.contains(' '), "{literal} in words: {words}");
        assert!(!words.contains(literal), "{literal} in words: {words}");
        assert!(!all.contains(&words), "its own words: {words}");
        all.push(words);
    }
    give(&mut page, vec![StationValue::HeldStartRefused(None)]);
    assert_eq!(shown_line(&mut page, "after_this_qso"), "");
}

// Proves: TC-050-005-P
// Factor: waiting=heldCQRefused
#[test]
fn a_held_cq_refused_shows_not_started_cq_and_the_reason_in_words() {
    let refused = held_refused(None, StartRefusal::SliceNotLive);
    let mut page = open(with_station(station_base(A), refused));
    let words = in_words(&mut page, "held_start_refused", "slice_not_live");
    assert_eq!(
        shown_line(&mut page, "after_this_qso"),
        format!("Not started: CQ · {words}")
    );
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
