//! Tests of an open rig that need what the ModuleAPI does not show.

use std::ffi::c_int;
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_radiocontroller::{HamlibExchange, RigModel};

use super::OpenRig;
use crate::ffi;

/// Hamlib's own radio, which has no port.
const DUMMY: RigModel = RigModel(1);
/// Hamlib's change of its cache time was seen within 2 ms of the opening.
const WATCHED: Duration = Duration::from_millis(100);

#[link(name = "libhamlib-4", kind = "raw-dylib")]
extern "C" {
    fn rig_get_cache_timeout_ms(rig: *mut ffi::Rig, selection: c_int) -> c_int;
}

/// With its cache on, Hamlib gives the value just set as the radio's answer: a frequency or a release
/// the radio did not carry out would count as confirmed. No exchange stands between the opening and
/// the readings: each one switches the cache off itself and would hide the fault.
// Proves: TC-009-023
#[test]
fn the_cache_stays_off_after_a_radio_is_opened() {
    let mut radio = OpenRig::new(DUMMY).expect("Hamlib has its dummy radio");
    let open = HamlibExchange::Open {
        model: DUMMY,
        serial_port: String::new(),
        serial_rate: 9600,
    };
    assert!(radio.open(&open, "", 9600, 1000).is_ok(), "it is opened");

    let opened = Instant::now();
    // Each cache time that differs from the one before, with when it was read.
    let mut cache_times: Vec<(Duration, c_int)> = Vec::new();
    while opened.elapsed() < WATCHED {
        // SAFETY: `rig` is from rig_init and lives as long as `radio`; the call only reads a number.
        let ms = unsafe { rig_get_cache_timeout_ms(radio.rig, ffi::CACHE_ALL) };
        if cache_times.last().is_none_or(|(_, before)| *before != ms) {
            cache_times.push((opened.elapsed(), ms));
        }
        thread::yield_now();
    }

    assert!(
        matches!(cache_times[..], [(_, 0)]),
        "Hamlib's cache is on after the opening, so a setting the radio did not carry out can count \
         as confirmed; (since the opening, cache time in ms), 0 throughout expected: {cache_times:?}"
    );
}
