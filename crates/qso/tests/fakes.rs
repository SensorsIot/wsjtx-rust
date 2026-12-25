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

/// Overlapping free signals join, touching ones stay apart, and a loud offset or one on a decoded
/// station is not free ('CL-065-01').
#[test]
fn the_judged_slots_join_overlapping_signals_and_keep_touching_ones_apart() {
    let free = [600, 640, 1000, 1050, 1500];
    let level = |hz: i64| if free.contains(&hz) { 1 } else { 2 };
    let bounds = |mode| {
        let status = judged_slots(mode, level, &[1549]);
        let slots = status.slots.iter().map(|s| (s.lo_hz, s.hi_hz));
        slots.collect::<Vec<_>>()
    };
    assert_eq!(bounds(Ft8), [(600, 690), (1000, 1050), (1050, 1100)]);
    assert_eq!(bounds(Ft4), [(600, 730), (1000, 1140)]);
    let status = judged_slots(Ft8, level, &[1549]);
    let judged = |hz| status.grid_offsets.iter().find(|g| g.tx_offset_hz == hz);
    assert!(judged(1500).expect("on the grid").decoded, "49 Hz apart");
    assert!(!judged(1600).expect("on the grid").decoded, "51 Hz apart");
    assert_eq!(status.grid_offsets.len(), 236, "300 to 2650 Hz by 10 Hz");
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
