//! TC-007-018: which decoded messages are marked for Rx Frequency (CL-007-17).
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::signal::*;
use common::*;
use wsjt_rust_receive::DecoderPoint::Begun;
use wsjt_rust_receive::FT8DecoderRun::First;
use wsjt_rust_receive::OperatingMode::Ft8;
use wsjt_rust_receive::{Activity, DecodedMessage, SetRxOffset};

const RX_HZ: f64 = 1500.0;
/// The Rx offset under the hound, who decodes up to 1000 Hz.
const HOUND_RX_HZ: f64 = 400.0;
const COMPOUND: &str = "HB9BLA/P";
const OTHER: &str = "DL1ABC";

/// The messages of one period with these signals, the Rx offset at `rx_hz`.
fn decoded(signals: &[Signal], rx_hz: f64, set: impl FnOnce(&mut World)) -> Vec<DecodedMessage> {
    let mut b = Bench::at_t0(set);
    b.receive.set_rx_offset_by_waterfall(SetRxOffset {
        frequency_hz: rx_hz,
    });
    b.feed(&period(Ft8, signals, 1010));
    let messages = b.messages();
    assert_eq!(messages.len(), signals.len(), "{:?}", b.texts());
    messages
}

fn marked(m: &DecodedMessage) -> bool {
    m.for_rx_frequency
}

fn under_hound(hound: bool) -> impl FnOnce(&mut World) {
    move |w| {
        if hound {
            w.activity = Activity::Hound;
        }
    }
}

// Proves: TC-007-018-P
#[test]
fn message_within_10_hz_of_the_rx_offset_is_marked() {
    let mut seen = [false, false];
    for delta in [-12.0, -11.0, -10.0, -9.0, 9.0, 10.0, 11.0, 12.0] {
        let cq = signal("CQ F5XYZ JN18", RX_HZ + delta);
        let m = &decoded(&[cq], RX_HZ, |_| ())[0];
        // Both rounded to whole Hz.
        let within = (m.frequency_hz.round() - RX_HZ).abs() <= 10.0;
        assert_eq!(marked(m), within, "{m:?}");
        seen[usize::from(within)] = true;
    }
    assert_eq!(seen, [true, true], "both sides of the limit");
}

// Factor: underHound=true
// Proves: TC-007-018-N
#[test]
fn hound_marks_no_message_for_its_offset_alone() {
    let cq = signal("CQ F5XYZ JN18", HOUND_RX_HZ);
    let m = &decoded(&[cq], HOUND_RX_HZ, under_hound(true))[0];
    assert!(!marked(m), "{m:?}");
}

// Factor: messagePlace=oneWordAtRxOffset
// Proves: TC-007-018-N
#[test]
fn message_of_one_word_at_the_rx_offset_is_not_marked() {
    for text in ["123456789ABCDEF012", "HELLO"] {
        let m = &decoded(&[signal(text, RX_HZ)], RX_HZ, |_| ())[0];
        assert_eq!(m.content, text);
        assert!(!marked(m), "{m:?}");
    }
}

// Factor: messagePlace=toShackElsewhere, underHound=false
// Factor: messagePlace=toShackElsewhere, underHound=true
// Proves: TC-007-018-P
#[test]
fn message_to_the_shack_callsign_is_marked_anywhere() {
    for (hound, rx_hz, hz) in [(false, RX_HZ, 2500.0), (true, HOUND_RX_HZ, 900.0)] {
        let to_shack = signal("HB9BLA F5XYZ JN18", hz);
        let m = &decoded(&[to_shack], rx_hz, under_hound(hound))[0];
        assert!(marked(m), "hound {hound}: {m:?}");
    }
}

// Factor: messagePlace=shackAndOtherCallsign, underHound=false
// Factor: messagePlace=shackAndOtherCallsign, underHound=true
// Proves: TC-007-018-P
#[test]
fn base_of_the_shack_callsign_and_the_other_station_are_marked_anywhere() {
    for (hound, rx_hz, hz) in [(false, RX_HZ, 2500.0), (true, HOUND_RX_HZ, 900.0)] {
        let carried = signal(&format!("HB9BLA {OTHER} R-05"), hz);
        let m = &decoded(&[carried], rx_hz, |w| {
            w.callsign = COMPOUND.into();
            w.context = qso_with(OTHER, None, 2);
            under_hound(hound)(w);
        })[0];
        assert!(marked(m), "hound {hound}: {m:?}");
    }
}

// Factor: messagePlace=compoundShackCallsign
// Proves: TC-007-018-N
#[test]
fn base_of_a_compound_shack_callsign_alone_is_not_the_shack_callsign() {
    let m = &decoded(&[signal("HB9BLA F5XYZ JN18", 2500.0)], RX_HZ, |w| {
        w.callsign = COMPOUND.into();
        w.context = qso_with(OTHER, None, 2);
    })[0];
    assert!(!marked(m), "{m:?}");
}

// Factor: messagePlace=otherElsewhere
// Proves: TC-007-018-N
#[test]
fn other_message_away_from_the_rx_offset_is_not_marked() {
    let m = &decoded(&[signal("F5XYZ DL1ABC JO62", 2500.0)], RX_HZ, |_| ())[0];
    assert!(!marked(m), "{m:?}");
}

// Factor: base run, the Rx offset set while the decoder run is in work; from the requirement
// Proves: TC-007-018-E
#[test]
fn rx_offset_counts_when_the_message_comes() {
    for (set_hz, marked_then) in [(2500.0, true), (RX_HZ, false)] {
        let mut b = Bench::at_t0(|_| ());
        let rx = |hz| SetRxOffset { frequency_hz: hz };
        b.receive
            .set_rx_offset_by_waterfall(rx(2500.0 + RX_HZ - set_hz));
        b.pace.hold(hold(First, Begun));
        b.feed(&period(Ft8, &[signal("CQ F5XYZ JN18", 2500.0)], 1011)[..place(First)]);
        b.assert_held();
        b.receive.set_rx_offset_by_waterfall(rx(set_hz));
        b.release();
        let messages = b.messages();
        assert_eq!(messages.len(), 1);
        assert_eq!(marked(&messages[0]), marked_then, "set to {set_hz}");
    }
}
