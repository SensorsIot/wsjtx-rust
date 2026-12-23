//! DetailTests of what the radio thread takes first and what it hands on.

use wsjt_rust_transmit::{FindLevel, SetTune};

use super::{halts_first, handed_on};
use crate::threads::{RadioEvent, TransmitEvent};

#[test]
fn every_halt_of_the_transmitter_overtakes_what_waits() {
    let events = halts_first(vec![
        RadioEvent::ShackInService(true),
        RadioEvent::HaltTransmitter,
        RadioEvent::ShackEnds,
        RadioEvent::HaltTransmitter,
    ]);
    assert!(matches!(
        events[..],
        [
            RadioEvent::HaltTransmitter,
            RadioEvent::HaltTransmitter,
            RadioEvent::ShackInService(true),
            RadioEvent::ShackEnds,
        ]
    ));
}

#[test]
fn nothing_that_starts_is_handed_on_from_before_a_halt() {
    let starts = |halts| {
        [
            TransmitEvent::TransmitAllowed {
                allowed: true,
                halts,
            },
            TransmitEvent::SetTune {
                set_tune: SetTune {
                    enabled: true,
                    tx_offset_hz: None,
                },
                halts,
            },
            TransmitEvent::FindLevel {
                find_level: FindLevel,
                halts,
            },
        ]
    };
    assert!(starts(1).iter().all(|event| !handed_on(event, 2)));
    assert!(starts(2).iter().all(|event| handed_on(event, 2)));
}

#[test]
fn what_ends_something_is_always_handed_on() {
    for event in [
        TransmitEvent::TransmitAllowed {
            allowed: false,
            halts: 0,
        },
        TransmitEvent::SetTune {
            set_tune: SetTune {
                enabled: false,
                tx_offset_hz: None,
            },
            halts: 0,
        },
        TransmitEvent::SliceLive(false),
    ] {
        assert!(handed_on(&event, 2));
    }
}
