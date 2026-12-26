//! TC-010-024 'Every section of a station's settings' (CL-227-02).

use crate::prelude::*;
use wsjt_rust_transmit::TransmitterRefusal;

/// Station A's drawer.
fn drawer() -> String {
    a(&overlay("settings"))
}

/// A setting in station A's drawer.
fn setting(path: &str) -> String {
    format!("{} [data-setting=\"{path}\"]", drawer())
}

/// The page with station A's drawer open, the station's Tx power and propagation mode given.
fn opened() -> Page {
    let values = with_station(
        base_with(StationValue::TxPower(Some("100".into()))),
        StationValue::PropagationMode(Some("F2".into())),
    );
    let mut page = open(values);
    page.click(&a(&control("settings")));
    page
}

/// The base run: Settings opens the drawer over the StationUI with its two sections in order,
/// showing the station's values; the waterfall keeps running; its close control closes it.
// Proves: TC-010-024-P
#[test]
fn settings_opens_the_drawer_with_the_station_values_in_its_sections() {
    let mut page = opened();
    assert!(page.visible(&drawer()));
    let sections = page.eval(&format!(
        "__wsjtRust.all({}).map(e => e.getAttribute('data-section'))",
        quoted(&format!("{} [data-section]", drawer()))
    ));
    assert_eq!(
        sections,
        Json::Array(vec![string("log_fields"), string("level")])
    );
    assert_eq!(
        control_value(&mut page, &setting("tx_power")).as_deref(),
        Some("100")
    );
    assert_eq!(
        control_value(&mut page, &setting("propagation_mode")).as_deref(),
        Some("F2")
    );
    assert!(
        page.exists(&a(&format!(
            "{} [data-canvas=\"waterfall\"]",
            part("waterfall")
        ))),
        "the waterfall keeps running"
    );
    page.click(&format!("{} {}", drawer(), control("close")));
    page.settle();
    assert!(!page.visible(&drawer()));
    page.assert_no_post();
}

// Proves: TC-010-024-P
// Factor: logFields=true
#[test]
fn a_changed_tx_power_gives_the_station_set_log_fields() {
    let mut page = opened();
    page.fill(&setting("tx_power"), "50");
    page.key(Key::Enter, 0);
    let post = page.one_post();
    assert_eq!(post.name, "set_log_fields");
    assert_eq!(post.station.as_deref(), Some("A"));
    assert_eq!(body_text(&post, "tx_power").as_deref(), Some("50"));
    assert_eq!(body_text(&post, "propagation_mode").as_deref(), Some("F2"));
    page.station(A, vec![StationValue::TxPower(Some("50".into()))]);
    page.settle();
    assert_eq!(
        control_value(&mut page, &setting("tx_power")).as_deref(),
        Some("50")
    );
}

// Proves: TC-010-024-N
// Factor: logFields=true
#[test]
fn a_refused_tx_power_shows_its_reason_at_its_field_and_the_stations_value_again() {
    let mut page = opened();
    page.refuse("set_log_fields", 409, "inUse", "Auto uses it");
    page.fill(&setting("tx_power"), "50");
    page.key(Key::Tab, 0);
    page.one_post();
    page.settle();
    let reason = format!("{} [data-refusal=\"tx_power\"]", drawer());
    assert_eq!(page.shown_text(&reason), "Auto uses it");
    assert_eq!(
        control_value(&mut page, &setting("tx_power")).as_deref(),
        Some("100")
    );
    assert_eq!(page.text(&result_a()).unwrap_or_default(), "");
}

/// The click that closes the drawer leaves the field, which gives its text; the reason comes when
/// the drawer is closed.
// Proves: TC-010-024-N
// Factor: logFields=true
#[test]
fn a_tx_power_refused_after_the_drawer_is_closed_shows_in_the_result_line() {
    let mut page = opened();
    page.refuse("set_log_fields", 409, "inUse", "Auto uses it");
    page.fill(&setting("tx_power"), "50");
    page.click(&format!("{} {}", drawer(), control("close")));
    page.one_post();
    assert!(!page.exists(&drawer()), "closed");
    assert_eq!(page.shown_text(&result_a()), "Auto uses it");
}

// Proves: TC-010-024-P
// Factor: section=level, level=asked
#[test]
fn set_level_gives_transmit_find_level() {
    let mut page = opened();
    page.click(&format!("{} {}", drawer(), act("find_level")));
    let post = page.one_post();
    assert_eq!(post.name, "find_level");
    assert_eq!(post.station.as_deref(), Some("A"));
}

// Proves: TC-010-024-N
// Factor: section=level, level=refused
#[test]
fn a_refusal_of_find_level_shows_as_transmit_gives_it() {
    let mut page = opened();
    page.click(&format!("{} {}", drawer(), act("find_level")));
    page.one_post();
    page.station(
        A,
        vec![StationValue::TransmitterRefusal(Some(
            TransmitterRefusal::NotAutomatic,
        ))],
    );
    page.settle();
    let words = in_words(&mut page, "transmitter_refusal", "not_automatic");
    let text = page.shown_text(&format!("{} [data-section=\"level\"]", drawer()));
    assert!(text.contains(&words), "{words} in {text}");
}
