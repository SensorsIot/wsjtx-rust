//! TC-003-008: two BrowserPages on one thin link, measured by the link byte log against
//! ThinLinkBudget ('CL-003-10'). The two pages, their link and the judgement stand in
//! `common::budget`.

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::thin_link_budget::{
    BITS_PER_SECOND, IDLE_BYTES_PER_SECOND, MEASUREMENT_SECONDS, STATUS_SHOWN_MS,
    THIN_BYTES_PER_SECOND,
};
use wsjt_rust_ui::StationValue;

use crate::common::budget::{ThinPages, BUSY_STATIONS, FINE_STEP_MS, STEP_MS};
use crate::common::uis::thin_row;

/// Both pages at thin on a busy band: at most thinBytesPerSecond over measurementSeconds, and the
/// link keeps up.
// Proves: TC-003-008-P
// Factor: load=thinBusyBand
#[test]
fn two_pages_at_thin_on_a_busy_band_stay_within_thin_bytes_per_second_and_are_kept_up_to_date() {
    let mut shown = ThinPages::open();
    let measured = shown.keeps_up(BUSY_STATIONS);
    println!("{BUSY_STATIONS} stations at {BITS_PER_SECOND} bit/s: {measured:?}");
    let measured = measured.expect("the link keeps up");
    let budget = THIN_BYTES_PER_SECOND as usize * MEASUREMENT_SECONDS as usize;
    let bytes = measured.bytes;
    assert!(
        bytes <= budget,
        "{bytes} bytes over {MEASUREMENT_SECONDS} s"
    );
    assert!(bytes > 0, "the band was carried");
    shown.all_carried();
}

/// Both pages at off with the operator idle: at most idleBytesPerSecond.
// Proves: TC-003-008-P
// Factor: load=offIdle
#[test]
fn two_idle_pages_at_off_stay_within_idle_bytes_per_second() {
    let mut shown = ThinPages::open();
    let from = shown.link.clock.now();
    let until = from + MEASUREMENT_SECONDS * 1000;
    let mut first_sample = 0;
    while shown.link.clock.now() < until {
        // Receive goes on, but no page asks for rows.
        shown.link.uis.item(A, thin_row(first_sample));
        first_sample += 512;
        shown.step(STEP_MS).expect("the socket stays open");
    }
    shown.all_carried();
    let bytes = shown.bytes_between(from, until);
    let budget = IDLE_BYTES_PER_SECOND as usize * MEASUREMENT_SECONDS as usize;
    assert!(
        bytes <= budget,
        "{bytes} bytes over {MEASUREMENT_SECONDS} s"
    );
    assert!(bytes > 0, "the pages were kept up to date");
}

/// On the thin link, once what the busy band gave is carried, a value changed is shown within
/// statusShownMs of the clock.
// Proves: TC-003-008-P
// Factor: valueChanged=true
#[test]
fn a_value_changed_is_shown_within_status_shown_ms() {
    let mut shown = ThinPages::open();
    shown.at_thin(&["A"]);
    let busy = shown.busy_period(BUSY_STATIONS);
    busy.expect("the socket stays open");
    shown.all_carried();
    let from = shown.link.clock.now();
    shown.link.uis.value(A, StationValue::AutoOn(true));
    let mut waiting = vec![0, 1];
    loop {
        shown.settle().expect("the socket stays open");
        waiting.retain(|page| !shown.texts(*page).iter().any(|t| t.contains("auto_on")));
        let took = shown.link.clock.now() - from;
        assert!(took <= STATUS_SHOWN_MS, "{took} ms, pages {waiting:?}");
        if waiting.is_empty() {
            return;
        }
        shown.link.clock.step(FINE_STEP_MS);
    }
}
