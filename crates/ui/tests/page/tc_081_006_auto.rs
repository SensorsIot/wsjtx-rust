//! TC-081-006 'The Auto toggle and Auto's line' (CL-039-31). A value in words is the page's own
//! `words`.

use crate::prelude::*;
use wsjt_rust_auto::{LeaveCount, LeaveReason, Leaving, WaitReason};
use wsjt_rust_qso::TxChoice;
use wsjt_rust_ranking::settings::OperatingMode;
use wsjt_rust_ranking::RetryPause;
use wsjt_rust_ui::OffReason;

fn auto_line(page: &mut Page) -> String {
    page.text(&a(&line("auto"))).unwrap_or_default()
}

/// The page with Auto on and one more value of Auto's status.
fn auto_on_with(value: StationValue) -> Page {
    open(with_station(base_with(StationValue::AutoOn(true)), value))
}

/// The base run: Auto switched on gives SetAuto on, asks nothing first, and its title tells what
/// Auto off does; waiting, the line shows the reason in words.
// Proves: TC-081-006-P
#[test]
fn auto_on_gives_set_auto_on_and_the_line_shows_why_it_waits() {
    let mut page = open_base();
    let toggle = a(&act("set_auto"));
    let title = page.help(&toggle).unwrap_or_default();
    assert!(
        title.contains("QSO") && title.contains("end"),
        "Auto off lets a QSO already started run to its end: {title}"
    );
    page.click(&toggle);
    let post = page.one_post();
    assert_eq!(post.name, "set_auto");
    assert_eq!(body_text(&post, "on").as_deref(), Some("true"));
    assert!(!page.exists("[data-overlay]"), "nothing asks first");
    page.station(
        A,
        vec![
            StationValue::AutoOn(true),
            StationValue::WaitReason(Some(WaitReason::CallsignOrGridUnusable)),
        ],
    );
    page.settle();
    let line = auto_line(&mut page);
    assert!(
        line.contains("callsign or grid locator not usable"),
        "{line}"
    );
}

// Proves: TC-081-006-P
// Factor: autoSwitch=off
#[test]
fn auto_off_gives_set_auto_off() {
    let mut page = open(base_with(StationValue::AutoOn(true)));
    page.click(&a(&act("set_auto")));
    let post = page.one_post();
    assert_eq!(post.name, "set_auto");
    assert_eq!(body_text(&post, "on").as_deref(), Some("false"));
}

// Proves: TC-081-006-P
// Factor: autoLine=offWithReason
#[test]
fn after_it_was_on_the_line_shows_off_with_the_reason() {
    let mut page = open(base_with(StationValue::OffReason(Some(
        OffReason::OffByOperator,
    ))));
    let reason = in_words(&mut page, "off_reason", "off_by_operator");
    let line = auto_line(&mut page);
    assert!(line.contains(&format!("off · {reason}")), "{line}");
}

/// While Auto is on alone.
// Proves: TC-081-006
#[test]
fn each_retry_pause_shows_with_its_end() {
    let pauses = vec![
        RetryPause {
            other_callsign: "K1ABC".into(),
            band: Some("20m".into()),
            operating_mode: OperatingMode::Ft8,
            end_ms: T0 + 600_000,
        },
        RetryPause {
            other_callsign: "JA1AAA".into(),
            band: Some("20m".into()),
            operating_mode: OperatingMode::Ft8,
            end_ms: T0 + 900_000,
        },
    ];
    let mut page = auto_on_with(StationValue::RetryPauses(pauses));
    let line = auto_line(&mut page);
    for part in ["K1ABC", "12:10", "JA1AAA", "12:15"] {
        assert!(line.contains(part), "{part} in {line}");
    }
    page.station(A, vec![StationValue::AutoOn(false)]);
    page.settle();
    let line = auto_line(&mut page);
    for callsign in ["K1ABC", "JA1AAA"] {
        assert!(!line.contains(callsign), "Auto is off: {line}");
    }
}

// Proves: TC-081-006-P
// Factor: autoLine=cqPause
#[test]
fn the_cq_pause_shows_its_periods_left() {
    let mut page = auto_on_with(StationValue::CqPauseLeft(Some(3)));
    let line = auto_line(&mut page);
    assert!(line.contains('3') && line.contains("CQ"), "{line}");
}

// Proves: TC-081-006-P
// Factor: autoLine=stationLeft
#[test]
fn the_station_it_last_left_shows_with_why() {
    let mut page = auto_on_with(StationValue::Left(Some(Leaving {
        other_callsign: "K1ABC".into(),
        leave_reason: LeaveReason::Gone,
    })));
    let why = in_words(&mut page, "left", "gone");
    let line = auto_line(&mut page);
    assert!(line.contains("K1ABC") && line.contains(&why), "{line}");
}

// Proves: TC-081-006-P
// Factor: autoLine=leaveCount
#[test]
fn the_leave_count_shows() {
    let mut page = auto_on_with(StationValue::LeaveCount(Some(LeaveCount {
        remaining: 2,
        staying: false,
    })));
    let line = auto_line(&mut page);
    assert!(line.contains('2'), "{line}");
}

// Proves: TC-081-006-P
// Factor: autoLine=txChoice
#[test]
fn its_choice_of_the_tx_offset_shows() {
    let mut page = auto_on_with(StationValue::TxChoice(Some(TxChoice {
        tx_offset_hz: 1234,
        level_db: Some(-3),
    })));
    let line = auto_line(&mut page);
    assert!(line.contains("1234"), "{line}");
}
