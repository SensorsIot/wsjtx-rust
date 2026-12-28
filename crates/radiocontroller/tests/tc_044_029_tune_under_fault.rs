//! TC-044-029: the readings of a Tune tone, and the tone that clears an SWR fault ('CL-044-21').

mod common;

use common::{Setup, World, A};
use wsjt_rust_radiocontroller::{level_finding, HaltCause, LevelWarning};
use wsjt_rust_transmit::TransmitterRefusal::SwrFaultLasts;
use wsjt_rust_transmit::TransmitterUse::ForTune;

const FAULT_SWR: f64 = level_finding::SWR_FAULT_X10 as f64 / 10.0;
const CLEAN_SWR: f64 = FAULT_SWR - 0.1;

fn linked() -> World {
    World::linked(Setup::cat().direct())
}

fn fault_shown(w: &World) -> bool {
    w.twin().warnings.contains(&LevelWarning::SwrFault)
}

#[track_caller]
fn tone_ended_at_fault(w: &mut World, mark: usize) {
    w.until("the end of the tone", 3000, |w| {
        w.refusals(mark, A) == [SwrFaultLasts]
    });
    w.until_released();
    assert!(fault_shown(w));
    assert_eq!(w.twin().tone_level, None);
}

// Tune must stop at the SWR fault threshold to protect the transmitter while allowing lower
// readings.
// Proves: TC-044-029
#[test]
fn a_tone_without_a_fault_before_ends_at_a_fault_level_swr_only() {
    let mut w = linked();
    w.radio.set(|r| r.swr = Some(CLEAN_SWR));
    let mark = w.mark();
    w.tone_for(A, ForTune);
    w.run_ms(2500);
    assert_eq!(w.twin().warnings, []);
    w.radio.set(|r| r.swr = Some(FAULT_SWR));
    tone_ended_at_fault(&mut w, mark);
    assert_eq!(w.halt_causes(mark), [HaltCause::SwrFault]);
}
