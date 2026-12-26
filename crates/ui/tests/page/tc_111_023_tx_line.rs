//! TC-111-023 'Each transmit condition on the transmit line' (CL-111-04), on the page.

use crate::prelude::*;
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_transmit::{TransmissionRefusal, TransmitterRefusal};
use wsjt_rust_ui::TransmitCondition;

/// The transmit line of station A with these values, and the texts of TX_LINE.
fn line_with(values: Vec<StationValue>) -> (String, Page) {
    let mut page = open(values);
    (page.shown_text(&a(&line("tx_line"))), page)
}

fn condition(condition: TransmitCondition) -> Vec<StationValue> {
    base_with(StationValue::TransmitCondition(condition))
}

/// The base run: Tx off, nothing refused, no Tune, not on the air.
// Proves: TC-111-023-P
#[test]
fn tx_off_shows_its_text_alone() {
    let (shown, mut page) = line_with(condition(TransmitCondition::Off));
    assert_eq!(shown, page.word("TX_LINE", "off"));
}

// Proves: TC-111-023-P
// Factor: condition=on
#[test]
fn tx_on_shows_its_text() {
    let (shown, mut page) = line_with(condition(TransmitCondition::On));
    assert_eq!(shown, page.word("TX_LINE", "on"));
}

// Proves: TC-111-023-P
// Factor: condition=onAuto
#[test]
fn tx_on_auto_shows_its_text() {
    let (shown, mut page) = line_with(condition(TransmitCondition::OnAuto));
    assert_eq!(shown, page.word("TX_LINE", "on_auto"));
}

// Proves: TC-111-023-P
// Factor: condition=sliceNotLive
#[test]
fn slice_not_live_shows_its_text() {
    let (shown, mut page) = line_with(condition(TransmitCondition::SliceNotLive));
    assert_eq!(shown, page.word("TX_LINE", "slice_not_live"));
}

// Proves: TC-111-023-P
// Factor: condition=halted
#[test]
fn halted_shows_its_cause_in_words() {
    let values = with_station(
        condition(TransmitCondition::Halted),
        StationValue::EmergencyHaltCause(Some(HaltCause::RadioError)),
    );
    let (shown, mut page) = line_with(values);
    let template = page.word("TX_LINE", "halted");
    let head = template.trim_end_matches("<cause>");
    let cause = shown
        .strip_prefix(head)
        .unwrap_or_else(|| panic!("{shown} begins {head}"));
    assert!(!cause.is_empty() && !cause.contains('<') && !cause.contains("radioError"));
}

/// What follows the condition's text, which must begin the line.
fn after_off(values: Vec<StationValue>) -> String {
    let (shown, mut page) = line_with(values);
    let off = page.word("TX_LINE", "off");
    shown
        .strip_prefix(&off)
        .unwrap_or_else(|| panic!("{shown} begins {off}"))
        .to_owned()
}

// Proves: TC-111-023-P
// Factor: refused=true
#[test]
fn a_refusal_of_transmit_follows_as_not_sent_in_words() {
    let values = with_station(
        condition(TransmitCondition::Off),
        StationValue::Refusal(Some(TransmissionRefusal::PackRefused)),
    );
    let rest = after_off(values);
    let words = rest
        .strip_prefix(" · not sent: ")
        .unwrap_or_else(|| panic!("not sent: {rest}"));
    assert!(
        !words.is_empty() && !words.contains("packRefused"),
        "in words: {words}"
    );
}

// Proves: TC-111-023-P
// Factor: refused=true
#[test]
fn a_refusal_of_the_transmitter_twin_follows_as_not_sent_in_words() {
    let values = with_station(
        condition(TransmitCondition::Off),
        StationValue::TransmitterRefusal(Some(TransmitterRefusal::RadioNotReady)),
    );
    let rest = after_off(values);
    assert!(rest.starts_with(" · not sent: "), "not sent: {rest}");
    assert!(rest.len() > " · not sent: ".len() && !rest.contains("radioNotReady"));
}

/// The refusal of a Tune is a value, so it shows here and not in the result line too ('CL-010-16').
// Proves: TC-111-023-P
// Factor: refused=true
#[test]
fn a_refused_tune_shows_on_the_transmit_line_alone() {
    let (before, mut page) = line_with(condition(TransmitCondition::Off));
    page.click(&a(&act("set_tune")));
    page.one_post();
    page.station(
        A,
        vec![StationValue::TransmitterRefusal(Some(
            TransmitterRefusal::RadioNotReady,
        ))],
    );
    page.settle();
    let shown = page.shown_text(&a(&line("tx_line")));
    assert!(
        shown.starts_with(&format!("{before} · not sent: ")),
        "{shown}"
    );
    assert_eq!(page.text(&result_a()).unwrap_or_default(), "");
}

// Proves: TC-111-023-P
// Factor: tuneOn=true
#[test]
fn a_tune_on_follows_as_tune() {
    let values = with_station(
        condition(TransmitCondition::Off),
        StationValue::TuneOn(true),
    );
    assert_eq!(after_off(values), " · Tune");
}

// Proves: TC-111-023-P
// Factor: onAir=true
#[test]
fn on_the_air_follows_as_on_the_air() {
    let values = with_station(condition(TransmitCondition::Off), StationValue::OnAir(true));
    assert_eq!(after_off(values), " · on the air");
}

/// The line takes no input: a click on it gives nothing.
// Proves: TC-111-023-N
// Factor: condition=on
#[test]
fn the_transmit_line_takes_no_input() {
    let (_, mut page) = line_with(condition(TransmitCondition::On));
    page.click(&a(&line("tx_line")));
    page.double_click(&a(&line("tx_line")));
    page.assert_no_post();
}

/// The line stands at every width ('CL-111-04'), also on a phone's.
// Proves: TC-111-023-P
// Factor: condition=on
#[test]
fn the_transmit_line_stands_on_a_phone_too() {
    let opening = Opening::new(shack_base(), condition(TransmitCondition::On))
        .sized(layout::phone_width_px(), 700)
        .touch();
    let mut page = Page::open(opening);
    assert!(page.exists(&a(&line("tx_line"))));
    assert_eq!(
        page.shown_text(&a(&line("tx_line"))),
        page.word("TX_LINE", "on")
    );
}
