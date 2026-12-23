//! TC-042-007 'The OperatorAlert history, its sound and its notification' (CL-042-07, CL-042-08).
//! The browser's sounds and notifications are its TestFake's records; a hidden page is the
//! document's visibility set to hidden.

use crate::prelude::*;
use wsjt_rust_ranking::settings::{OperatingMode as RankingMode, OperatorAlertSound};
use wsjt_rust_ranking::OperatorAlertEntry;

/// An OperatorAlert of this id, 15 s after the base period per id, with the bell.
fn alert(id: u64, callsign: &str) -> OperatorAlertEntry {
    OperatorAlertEntry {
        id,
        period_start_ms: T0 + 15_000 * id as i64,
        callsign: callsign.into(),
        message_text: format!("CQ {callsign} FN42"),
        selection_name: "new DXCC".into(),
        band: Some("20m".into()),
        operating_mode: RankingMode::Ft8,
        calls_own_station: false,
        snr_db: -7,
        dxcc_entity_name: Some("United States".into()),
        sound: Some(OperatorAlertSound::Bell),
    }
}

/// The shack with the alert settings: sound and notification.
fn shack(sound: bool, notification: bool) -> Vec<ShackValue> {
    with_shack(
        shack_base(),
        display_with(|d| {
            d.alert_sound = sound;
            d.alert_notification = notification;
        }),
    )
}

/// The page opened with this history, then given a new one. Ranking gives a history oldest
/// first (OperatorAlertHistory), so every history here is written oldest first.
fn given(
    shack: Vec<ShackValue>,
    at_opening: Vec<OperatorAlertEntry>,
    new: Vec<OperatorAlertEntry>,
) -> Page {
    let mut page = Page::open(Opening::new(
        shack,
        base_with(StationValue::OperatorAlertHistory(at_opening)),
    ));
    if !new.is_empty() {
        page.station(A, vec![StationValue::OperatorAlertHistory(new)]);
        page.settle();
    }
    page
}

/// The notifications the page gave: title, body and whether the page was hidden.
fn notes(page: &mut Page) -> Vec<(String, String, bool)> {
    match page.records("notes") {
        Json::Array(notes) => notes
            .iter()
            .map(|n| {
                let text = |name| match member(n, name) {
                    Some(Json::String(t)) => t.clone(),
                    _ => String::new(),
                };
                (
                    text("title"),
                    text("body"),
                    member(n, "hidden") == Some(&Json::Bool(true)),
                )
            })
            .collect(),
        other => panic!("the notes: {}", other.text()),
    }
}

/// The base run: with sound and notification off a new alert is listed and not announced; Alerts
/// opens the history newest first, each in its line.
// Proves: TC-042-007-P
#[test]
fn the_history_lists_newest_first_and_nothing_is_announced_with_both_off() {
    let mut page = given(
        shack(false, false),
        vec![alert(1, "K1ABC")],
        vec![alert(1, "K1ABC"), alert(2, "JA1AAA")],
    );
    assert!(sounds(&mut page).is_empty());
    assert!(notes(&mut page).is_empty());
    page.click(&a(&control("alerts")));
    let list = a(&overlay("alerts"));
    let text = page.shown_text(&list);
    let newest = text.find("JA1AAA").expect("the new alert");
    let older = text.find("K1ABC").expect("the older alert");
    assert!(newest < older, "newest first: {text}");
    let line = format!(
        "{} JA1AAA CQ JA1AAA FN42 · new DXCC · 20m FT8 · -7 dB",
        utc(T0 + 30_000)
    );
    assert!(text.contains(&line), "{line} in {text}");
}

// Proves: TC-042-007-P
// Factor: choice=sound
#[test]
fn with_the_sound_on_a_new_alert_plays_its_sound_once() {
    let mut page = given(
        shack(true, false),
        vec![alert(1, "K1ABC")],
        vec![alert(1, "K1ABC"), alert(2, "JA1AAA")],
    );
    assert_eq!(sounds(&mut page), vec!["bell".to_owned()]);
    assert!(notes(&mut page).is_empty());
}

// Proves: TC-042-007-P
// Factor: choice=notification
#[test]
fn with_the_notification_on_a_new_alert_gives_it_without_a_sound() {
    let mut page = given(shack(false, true), Vec::new(), vec![alert(2, "JA1AAA")]);
    assert_eq!(
        notes(&mut page),
        vec![(
            "Alert JA1AAA".to_owned(),
            "CQ JA1AAA FN42 · new DXCC".to_owned(),
            false
        )]
    );
    assert!(sounds(&mut page).is_empty());
}

// Proves: TC-042-007-P
// Factor: choice=notification, page=hidden
#[test]
fn a_hidden_page_gives_the_notification_too() {
    let mut page = given(shack(false, true), Vec::new(), Vec::new());
    page.eval(
        "(() => { Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true }); \
         Object.defineProperty(document, 'hidden', { value: true, configurable: true }); \
         document.dispatchEvent(new Event('visibilitychange')); })()",
    );
    page.station(
        A,
        vec![StationValue::OperatorAlertHistory(vec![alert(2, "JA1AAA")])],
    );
    page.settle();
    let given = notes(&mut page);
    assert_eq!(given.len(), 1, "{given:?}");
    assert!(given[0].2, "while hidden");
    assert!(sounds(&mut page).is_empty());
}

// Proves: TC-042-007-P
// Factor: clear=true
#[test]
fn clear_gives_ranking_clear_operator_alerts() {
    let mut page = given(shack(false, false), vec![alert(1, "K1ABC")], Vec::new());
    page.click(&a(&control("alerts")));
    page.click(&format!(
        "{} {}",
        a(&overlay("alerts")),
        act("clear_operator_alerts")
    ));
    let post = page.one_post();
    assert_eq!(post.name, "clear_operator_alerts");
    assert_eq!(post.station.as_deref(), Some("A"));
}

// Proves: TC-042-007-P
// Factor: choice=sound, alertKind=ring
#[test]
fn a_station_that_calls_the_shack_rings_the_old_phone_alone() {
    let mut ring = alert(2, "JA1AAA");
    ring.calls_own_station = true;
    ring.message_text = "HB9BLA JA1AAA PM95".into();
    let mut page = given(shack(true, false), Vec::new(), vec![ring]);
    assert_eq!(sounds(&mut page), vec!["old_phone".to_owned()]);
}

// Proves: TC-042-007-P
// Factor: choice=notification, alertKind=ring
#[test]
fn a_ring_tells_who_calls_by_the_notification() {
    let mut ring = alert(2, "JA1AAA");
    ring.calls_own_station = true;
    ring.message_text = "HB9BLA JA1AAA PM95".into();
    let mut page = given(shack(false, true), Vec::new(), vec![ring]);
    let given = notes(&mut page);
    assert_eq!(given.len(), 1, "{given:?}");
    assert_eq!(given[0].0, "JA1AAA calls you");
    assert!(given[0].1.contains("HB9BLA JA1AAA PM95"), "{given:?}");
}

// Proves: TC-042-007-N
// Factor: choice=sound, alertGiven=atOpening
#[test]
fn what_is_given_at_the_opening_is_listed_and_not_announced() {
    let mut ring = alert(3, "W1AW");
    ring.calls_own_station = true;
    let mut page = given(shack(true, true), vec![alert(1, "K1ABC"), ring], Vec::new());
    assert!(sounds(&mut page).is_empty());
    assert!(notes(&mut page).is_empty());
    page.click(&a(&control("alerts")));
    let text = page.shown_text(&a(&overlay("alerts")));
    assert!(text.contains("W1AW") && text.contains("K1ABC"), "{text}");
}
