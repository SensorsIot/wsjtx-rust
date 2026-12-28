//! TC-009-017: the shift of a split operation confirmed before the key, and set back after it
//! ('CL-008-13').

mod common;

use common::radio::{Does, X};
use common::{Setup, World, A};
use wsjt_rust_radiocontroller::{ExchangeFailure, RadioNotReady, SplitOperation};
use wsjt_rust_transmit::TransmitterUse::ForMessage;

/// A Tx offset that calls for a nonzero shift.
const TX_OFFSET_HZ: f64 = 2400.0;
const REFUSED: Does = Does::Fails(ExchangeFailure::Rejected);

fn setup(split: SplitOperation) -> Setup {
    Setup::cat().with(|s| s.split = split).direct()
}

fn linked(split: SplitOperation) -> World {
    World::linked(setup(split))
}

fn ask(w: &mut World) {
    w.request_at(A, ForMessage, TX_OFFSET_HZ);
}

// A wrong second VFO frequency or mode must prevent keying on the wrong channel.
// Proves: TC-009-017
#[test]
fn a_second_vfo_not_set_as_asked_keys_nothing() {
    // A RadioMode of the second VFO refused with its width is set once more without one
    // ('CL-044-09'); only a refusal of that one too is a shift not confirmed.
    for (on, does, times) in [
        (X::SetSecondVfoRadioMode, REFUSED, 2),
        (X::SetSecondVfo, Does::TakesOnly, 1),
    ] {
        let mut w = linked(SplitOperation::Rig);
        w.radio.times(on, does, times);
        let mark = w.mark();
        ask(&mut w);
        w.run_ms(3000);
        assert_eq!(w.count(mark, X::Key), 0, "{on:?}");
        assert_eq!(w.count(mark, on), times, "{on:?}");
        let fault = [RadioNotReady::KeyNotConfirmed];
        assert_eq!(w.not_ready(), fault, "{on:?}");
    }
}

// A lost split readback must prevent a key on an unverified transmit frequency.
// Proves: TC-009-017
#[test]
fn a_failed_reading_of_the_shift_before_a_key_ends_the_link_and_keys_nothing() {
    let not_understood = Does::Fails(ExchangeFailure::Protocol);
    let shifts = [
        (SplitOperation::Rig, X::ReadSecondVfo, X::SetSecondVfo),
        (SplitOperation::FakeIt, X::ReadFrequency, X::SetFrequency),
    ];
    for (split, read, set) in shifts {
        for does in [Does::NoAnswer, not_understood.clone()] {
            for sets in [0, 1] {
                let shown = format!("{split:?} {does:?} after {sets} sets");
                let mut w = linked(split);
                let mark = w.mark();
                ask(&mut w);
                if sets == 1 {
                    w.until("the set", 1000, |w| w.count(mark, set) == 1);
                }
                w.radio.once(read, does.clone());
                w.until("the link missing", 3000, |w| w.link_missing());
                assert_eq!(w.count(mark, set), sets, "{shown}");
                assert_eq!(w.count(mark, X::Key), 0, "{shown}");
                assert_eq!(w.logged(mark).len(), 1, "{shown}");
            }
        }
    }
}
