//! TC-010-006: levels to colours in the waterfall ('CL-054-02'), on the page: rows of both kinds
//! after flatten is switched off, and the waterfall's own Zero, Gain and Speed. The mapping itself
//! is run by node on waterfall.mjs (crates/ui/tests/modules/waterfall.test.js).

use crate::prelude::fit::fraction;
use crate::prelude::*;
use crate::spectrum::*;
use wsjt_rust_settings::{DisplaySettingChange, DisplaySettings};

// Proves: TC-010-006-P
// Factor: flatten=switchedOff
#[test]
fn a_row_keeps_its_kind_when_flatten_is_switched_off() {
    let mut page = open_base();
    let reference = reference_dbfs(&mut page);
    let at = give_detailed(&mut page, FIRST, 4, 20, false);
    page.shack(vec![display_with(|d| d.flatten = false)]);
    page.settle();
    give_detailed(&mut page, at, 4, 45, false);
    let zero = DisplaySettings::ZERO_DB;
    let gain = DisplaySettings::GAIN_DB;
    let flattened = colour(&mut page, expected_index(20, zero, gain, true, reference));
    let unflattened = colour(&mut page, expected_index(45, zero, gain, false, reference));
    assert_ne!(flattened, unflattened, "the two kinds differ here");
    let shown = bands(&column(&mut page, 0.5));
    assert_eq!(
        &shown[..2],
        &[unflattened, flattened],
        "the new row by black {}, the older by black 0",
        reference + 120.0
    );
}

/// Rows of level 22 stand on the screen; the Zero chosen at the waterfall gives one SaveShack of
/// zeroDb, and once the settings give it every row is coloured again.
// Proves: TC-010-006-P
// Factor: zero=5
#[test]
fn zero_chosen_at_the_waterfall_is_saved_and_recolours_every_row() {
    let mut page = open_base();
    let reference = reference_dbfs(&mut page);
    give_detailed(&mut page, FIRST, 4, 22, false);
    let gain = DisplaySettings::GAIN_DB;
    let before = colour(&mut page, expected_index(22, 0, gain, true, reference));
    assert_eq!(bands(&column(&mut page, 0.5)).first(), Some(&before));

    page.choose(&a(&control("zero")), "5");
    assert_eq!(
        display_change(&page.one_post()),
        DisplaySettingChange::ZeroDb(5)
    );
    page.shack(vec![display_with(|d| d.zero_db = 5)]);
    page.settle();
    let after = colour(&mut page, expected_index(22, 5, gain, true, reference));
    assert_eq!(bands(&column(&mut page, 0.5)).first(), Some(&after));
}

// Proves: TC-010-006-P
// Factor: gain=10
#[test]
fn gain_chosen_at_the_waterfall_is_saved_and_recolours_every_row() {
    let mut page = open_base();
    let reference = reference_dbfs(&mut page);
    give_detailed(&mut page, FIRST, 4, 8, false);
    page.choose(&a(&control("gain")), "10");
    assert_eq!(
        display_change(&page.one_post()),
        DisplaySettingChange::GainDb(10)
    );
    page.shack(vec![display_with(|d| d.gain_db = 10)]);
    page.settle();
    let after = colour(&mut page, expected_index(8, 0, 10, true, reference));
    assert_eq!(bands(&column(&mut page, 0.5)).first(), Some(&after));
}

// Proves: TC-010-006-P
// Factor: speed=0.5
#[test]
fn speed_chosen_at_the_waterfall_is_saved_and_sets_the_row_height() {
    let mut page = open_base();
    page.choose(&a(&control("speed")), "0.5");
    assert_eq!(
        display_change(&page.one_post()),
        DisplaySettingChange::Speed(0.5)
    );
    page.shack(vec![display_with(|d| d.speed = 0.5)]);
    page.settle();
    // So many rows of one level that the height tells this speed from another.
    let newest = 20;
    let at = give_detailed(&mut page, FIRST, 1, 10, false);
    give_detailed(&mut page, at, newest, 30, false);
    let row = row_height(&mut page, DETAILED_MS, 0.5) * fraction(&mut page);
    let height = row * f64::from(newest);
    let runs = runs(&column(&mut page, 0.5));
    assert!(
        (runs[0].1 as f64 - height).abs() <= 1.0,
        "the newest {newest} rows {height} px high at speed 0.5: {runs:?}"
    );
}
