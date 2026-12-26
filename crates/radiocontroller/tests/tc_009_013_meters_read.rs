//! TC-009-013: the meters read while the radio may be keyed ('CL-008-17').

mod common;

use common::radio::{Does, X};
use common::{Setup, World, A};
use wsjt_rust_radiocontroller::{
    audio_drive, cat_link, ExchangeFailure, HamlibExchange, Meter, MeterReadings,
};
use wsjt_rust_transmit::TransmitterUse;

/// The meters asked for since then.
fn asked(w: &World, mark: usize) -> Vec<Meter> {
    let of = |x: &HamlibExchange| match x {
        HamlibExchange::ReadMeter(meter) => Some(*meter),
        _ => None,
    };
    w.exchanges(mark).iter().filter_map(of).collect()
}

/// A message is on the air, and the reading of its transmission begins.
#[track_caller]
fn until_read(w: &mut World) -> usize {
    w.on_the_air(A);
    let mark = w.mark();
    w.until("the reading", 15_000, |w| w.count(mark, X::ReadMeter) == 1);
    mark
}

// Proves: TC-009-013-P
#[test]
fn a_reading_takes_alc_power_and_swr_in_this_order_and_rounds_them() {
    let mut w = World::linked(Setup::cat());
    w.radio.set(|r| {
        r.alc = Some(0.276);
        r.po = Some(0.904);
        r.swr = Some(1.56);
    });
    let mark = until_read(&mut w);
    w.run_ms(200);
    assert_eq!(asked(&w, mark), [Meter::Alc, Meter::Po, Meter::Swr]);
    let meters = MeterReadings {
        alc: Some(28),
        po_pct: Some(90),
        swr_times_ten: Some(16),
    };
    assert_eq!(w.twin().meters, Some(meters));
    assert!(!w.twin().meter_read_failed);
}

// Proves: TC-009-013-N
#[test]
fn a_meter_the_radio_refuses_is_absent_and_the_reading_goes_on() {
    for refused in [Meter::Alc, Meter::Po, Meter::Swr] {
        let mut w = World::linked(Setup::cat());
        w.radio.set(|r| match refused {
            Meter::Alc => r.alc = None,
            Meter::Po => r.po = None,
            Meter::Swr => r.swr = None,
        });
        let mark = until_read(&mut w);
        w.run_ms(200);
        assert_eq!(asked(&w, mark), [Meter::Alc, Meter::Po, Meter::Swr]);
        let meters = MeterReadings {
            alc: (refused != Meter::Alc).then_some(1),
            po_pct: (refused != Meter::Po).then_some(90),
            swr_times_ten: (refused != Meter::Swr).then_some(11),
        };
        assert_eq!(w.twin().meters, Some(meters));
        assert!(!w.twin().meter_read_failed);
    }
}

// Proves: TC-009-013-E
#[test]
fn a_reading_not_ended_within_its_longest_time_fails() {
    let third = audio_drive::METER_READ_MAX_MS / 3;
    for (each_ms, in_time) in [(third - 25, true), (third + 10, false)] {
        let mut w = World::linked(Setup::cat());
        w.radio.times(X::ReadMeter, Does::AnswersAfter(each_ms), 3);
        until_read(&mut w);
        w.run_ms(audio_drive::METER_READ_MAX_MS + 50);
        let twin = w.twin();
        assert_eq!(twin.meter_read_failed, !in_time, "{each_ms}");
        assert_eq!(twin.meters.is_some(), in_time, "{each_ms}");
    }
}

// Proves: TC-009-013-N
#[test]
fn a_reading_that_fails_leaves_the_link_and_the_transmission() {
    for does in [
        Does::NoAnswer,
        Does::Fails(ExchangeFailure::Protocol),
        Does::Fails(ExchangeFailure::Timeout),
    ] {
        let mut w = World::linked(Setup::cat());
        w.radio.once(X::ReadMeter, does.clone());
        let mark = until_read(&mut w);
        w.run_ms(1000);
        assert!(w.twin().meter_read_failed, "{does:?}");
        assert_eq!(asked(&w, mark), [Meter::Alc], "{does:?}");
        assert_eq!(w.count(mark, X::Close), 0, "{does:?}");
        assert_eq!(w.not_ready(), [], "{does:?}");
        assert!(w.radio.transmitting(), "{does:?}");
    }
}

/// The readings of the meters stand in no row: more of them than end a link fail during a Tune.
// Factor: base; from the requirement
// Proves: TC-009-013-N
#[test]
fn readings_that_fail_one_after_the_other_leave_the_link_and_the_tone() {
    let mut w = World::linked(Setup::cat().direct());
    w.tone_for(A, TransmitterUse::ForTune);
    w.radio.always(X::ReadMeter, Does::NoAnswer);
    let mark = w.mark();
    let more = cat_link::FAILED_READINGS as usize + 1;
    w.until("the failed readings", 20_000, |w| {
        w.ends_of(mark, X::ReadMeter).len() == more
    });
    w.run_ms(1000);
    assert!(w.ends_of(mark, X::ReadMeter).iter().all(|e| e.1.is_err()));
    assert_eq!(w.count(mark, X::Close), 0);
    assert_eq!(w.not_ready(), []);
    assert!(w.radio.transmitting());
}

// Proves: TC-009-013-N
#[test]
fn a_release_during_a_reading_ends_it_as_failed() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadMeter, Does::AnswersAfter(300));
    let mark = until_read(&mut w);
    w.station_halts(A);
    w.until_released();
    assert_eq!(asked(&w, mark), [Meter::Alc]);
    assert!(w.twin().meter_read_failed);
    assert_eq!(w.twin().meters, None);
}

// Proves: TC-009-013-N
#[test]
fn no_meter_is_read_while_the_radio_is_not_keyed() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    w.run_ms(1000);
    w.station_halts(A);
    let mark = w.mark();
    w.run_ms(30_000);
    assert_eq!(asked(&w, mark), []);
    assert!(!w.twin().meter_read_failed);
}
