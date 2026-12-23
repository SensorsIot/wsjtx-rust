//! The tests' own means hold: the hash of the made messages is the one the real Receive has.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::*;
use wsjt_rust_receive::{APrioriContext, PackedText};

#[test]
fn the_hashes_of_made_messages_are_those_of_receive() {
    let folder = folder::TestFolder::new();
    let clock = SharedMs::new(T0);
    let shack_time = real::shack_time(clock.clone());
    let settings = real::RealSettings::start(shack_time.clone(), folder.path(), Vec::new());
    let values = Rc::new(RefCell::new(Values {
        mode: Ft8,
        activity: Activity::None,
        qso_exchange: None,
        auto_on: false,
        tx_power: None,
        propagation_mode: None,
        own_parity: Odd,
        last_transmission_start_ms: None,
        previous_rr73_ms: None,
        fox_verified_minute_ms: None,
        slice_live: true,
        dial_hz: Some(DIAL_HZ),
        free_slots: None,
        tx_offset_hz: TX_HZ,
        fox_answers: Vec::new(),
    }));
    let context = Rc::new(RefCell::new(APrioriContext {
        other_callsign: None,
        other_grid: None,
        step: 0,
        qso_active: false,
    }));
    let mut receive = below::receive(&shack_time, &settings, &values, &context, &clock);
    for callsign in [OWN, "PJ4/K1ABC"] {
        receive.packed_text(PackedText {
            text: format!("CQ {callsign}"),
        });
    }
    let table = receive.hashed_callsign_table().hashed_callsigns;
    let mut compared = 0;
    for entry in &table {
        if [OWN, "PJ4/K1ABC"].contains(&entry.callsign.as_str()) {
            assert_eq!(hash(&entry.callsign, entry.hash_bits), entry.hash_value);
            compared += 1;
        }
    }
    assert!(
        compared >= 2,
        "receive has learned the callsigns: {table:?}"
    );
}

#[test]
fn the_start_of_the_bench_is_an_even_period_of_both_modes() {
    for length in [
        wsjt_rust_receive::operating_mode_figures::FT8_PERIOD_MS,
        wsjt_rust_receive::operating_mode_figures::FT4_PERIOD_MS,
        MINUTE_MS,
    ] {
        assert_eq!(T0 % length, 0);
        assert_eq!(T0 / length % 2, 0);
    }
}
