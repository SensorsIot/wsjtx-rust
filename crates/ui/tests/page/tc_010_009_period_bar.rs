//! TC-010-009 'The period bar' (CL-010-14), on the page: the share as transmit gives it, green, red
//! while on the air.

use crate::prelude::*;
use wsjt_rust_settings::OperatingMode;

/// The share the bar fills and its colour, for these values of station A.
fn bar(values: Vec<StationValue>) -> (f64, Option<String>) {
    let mut page = open(values);
    let selector = a(&value("period_gone_pct"));
    let share = number(&page.eval(&format!("__wsjtRust.share({})", quoted(&selector))));
    (share, page.attr(&selector, "data-state"))
}

/// The base run: nothing of the period gone, the bar empty and green.
// Proves: TC-010-009-P, TC-010-009-E
#[test]
fn at_the_start_of_a_period_the_bar_is_empty_and_green() {
    let (share, state) = bar(station_base(A));
    assert!(share.abs() < 0.01, "empty: {share}");
    assert_eq!(state.as_deref(), Some("green"));
}

// Proves: TC-010-009-P
// Factor: periodGone=50
#[test]
fn half_the_period_gone_fills_half_the_bar() {
    let (share, _) = bar(base_with(StationValue::PeriodGonePct(50)));
    assert!((share - 0.5).abs() < 0.02, "half: {share}");
}

// Proves: TC-010-009-E
// Factor: periodGone=100
#[test]
fn the_whole_period_gone_fills_the_bar() {
    let (share, _) = bar(base_with(StationValue::PeriodGonePct(100)));
    assert!((share - 1.0).abs() < 0.01, "full: {share}");
}

// Proves: TC-010-009-P
// Factor: onAir=true
#[test]
fn the_bar_is_red_while_the_station_is_on_the_air() {
    let (_, state) = bar(base_with(StationValue::OnAir(true)));
    assert_eq!(state.as_deref(), Some("red"));
}

// Proves: TC-010-009-P
// Factor: stationOperatingMode=ft4, periodGone=50
#[test]
fn in_ft4_the_bar_fills_the_share_transmit_gives() {
    let values = with_station(
        base_with(StationValue::OperatingMode(OperatingMode::Ft4)),
        StationValue::PeriodGonePct(50),
    );
    let (share, state) = bar(values);
    assert!(
        (share - 0.5).abs() < 0.02,
        "the share transmit gives: {share}"
    );
    assert_eq!(state.as_deref(), Some("green"));
}

/// The bar runs on no clock of its own: time passing on the page's timers moves nothing.
// Proves: TC-010-009-N
// Factor: periodGone=50
#[test]
fn the_bar_moves_only_with_what_transmit_gives() {
    let mut page = open(base_with(StationValue::PeriodGonePct(50)));
    let selector = a(&value("period_gone_pct"));
    page.advance(7_500);
    let share = number(&page.eval(&format!("__wsjtRust.share({})", quoted(&selector))));
    assert!((share - 0.5).abs() < 0.02, "no clock of its own: {share}");
}
