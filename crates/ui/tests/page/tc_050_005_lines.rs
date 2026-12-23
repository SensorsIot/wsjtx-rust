//! TC-050-005 'The lines of the controls' (CL-050-05). The time a logged line stands is measured on
//! the TestFake of the page's clock.

use crate::prelude::*;
use wsjt_rust_manualselector::WaitingStart;
use wsjt_rust_shacklog::{LogQSO, QSOKept};

const MESSAGE: &str = "K1ABC HB9BLA -12";

/// A station in a QSO, its message to send given.
fn in_qso() -> Vec<StationValue> {
    base_with(StationValue::MessageToSend(Some(MESSAGE.into())))
}

fn shown_line(page: &mut Page, name: &str) -> String {
    page.text(&a(&line(name))).unwrap_or_default()
}

/// The base run: the message to send shows, with Auto off and on; no start waits, nothing logged.
// Proves: TC-050-005-P
#[test]
fn the_message_to_send_shows_with_auto_off_and_on() {
    let mut page = open(in_qso());
    assert_eq!(shown_line(&mut page, "message_to_send"), MESSAGE);
    assert_eq!(shown_line(&mut page, "after_this_qso"), "");
    assert_eq!(shown_line(&mut page, "logged"), "");
    page.station(A, vec![StationValue::AutoOn(true)]);
    page.settle();
    assert_eq!(shown_line(&mut page, "message_to_send"), MESSAGE);
}

// Proves: TC-050-005-P
// Factor: messagePresent=false
#[test]
fn without_a_message_to_send_its_line_is_empty() {
    let mut page = open_base();
    assert_eq!(shown_line(&mut page, "message_to_send"), "");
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
