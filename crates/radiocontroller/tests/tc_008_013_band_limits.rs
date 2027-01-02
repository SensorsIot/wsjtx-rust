//! TC-008-013: the exact limit of a DialFrequency chosen at the ends of a band ('CL-008-11').

mod common;

use common::{working_frequency, Setup, World, A, DIAL_40M_FT8};
use wsjt_rust_radiocontroller::BandRefusal;
use wsjt_rust_settings::OperatingMode::Ft8;

/// The first and the last whole Hz of 20 m from which all the OwnStation can send stays inside the
/// band. 20 m is 14 000 000 to 14 350 000 Hz (ADIF); the highest Tx offset is 3450 Hz, and the
/// widest signal, that of FT4, has 4 tones of 12000/576 Hz, 83.3 Hz: 14 350 000 - 3450 - 83.3 = 14
/// 346 466.7.
const FIRST_TAKEN_HZ: i64 = 14_000_000;
const LAST_TAKEN_HZ: i64 = 14_346_466;

/// An OwnStation on 40 m types this frequency of 20 m, and goes there.
#[track_caller]
fn assert_taken(w: &mut World, dial_hz: i64) {
    w.choose_band(A, "40m");
    w.type_frequency(A, dial_hz);
    let slice = w.slice(A);
    assert_eq!(
        slice.band_refusal, None,
        "{dial_hz} Hz: all the OwnStation can send stays inside the band, so the operator may go \
         there"
    );
    assert_eq!(slice.band.as_deref(), Some("20m"), "{dial_hz} Hz");
    let desired = slice.desired_dial_frequency_hz;
    assert_eq!(desired, Some(dial_hz as f64), "{dial_hz} Hz");
}

/// An OwnStation on 40 m types this frequency, and stays where it is.
#[track_caller]
fn assert_refused(w: &mut World, dial_hz: i64) {
    w.choose_band(A, "40m");
    w.type_frequency(A, dial_hz);
    let slice = w.slice(A);
    assert_eq!(
        slice.band_refusal,
        Some(BandRefusal::OutsideBand),
        "{dial_hz} Hz: the OwnStation could transmit outside the band from there"
    );
    assert_eq!(slice.band.as_deref(), Some("40m"), "{dial_hz} Hz");
    let desired = slice.desired_dial_frequency_hz;
    assert_eq!(desired, Some(DIAL_40M_FT8), "{dial_hz} Hz");
}

// A frequency typed near the end of a band is taken as long as nothing the OwnStation can send
// leaves the band, and refused 1 Hz further: else the operator transmits outside the band without
// seeing it, or loses a part of the band.
// Proves: TC-008-013
#[test]
fn a_frequency_is_taken_up_to_the_last_hz_that_keeps_every_signal_inside_the_band() {
    let mut w = World::linked(Setup::cat());
    assert_taken(&mut w, FIRST_TAKEN_HZ);
    assert_refused(&mut w, FIRST_TAKEN_HZ - 1);
    assert_taken(&mut w, LAST_TAKEN_HZ);
    assert_refused(&mut w, LAST_TAKEN_HZ + 1);
}

// A working frequency the operator added himself near the end of a band stays choosable: else a
// frequency he used until now is refused.
// Proves: TC-008-013
#[test]
fn a_working_frequency_beyond_the_limit_but_inside_the_band_is_taken() {
    const OWN_HZ: i64 = 14_348_000;
    let own = working_frequency(Ft8, "20m", OWN_HZ as f64);
    let mut w = World::linked(Setup::cat().with(|s| s.working_frequencies.push(own)));
    assert_taken(&mut w, OWN_HZ);
}
