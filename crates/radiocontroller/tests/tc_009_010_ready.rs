//! TC-009-010: whether the radio can transmit for an OwnStation, why it cannot, and how long each
//! fault lasts ('CL-009-09').

mod common;

use common::radio::X;
use common::{Setup, World, A};
use wsjt_rust_radiocontroller::RadioNotReady;
use wsjt_rust_settings::StationLetter;
use wsjt_rust_transmit::TransmitterRefusal::RadioNotReady as NotReady;
use wsjt_rust_transmit::TransmitterUse::ForMessage;

/// The OwnStation has made its own halt, and asks for a message.
#[track_caller]
fn refused(w: &mut World, letter: StationLetter) {
    w.release(letter, true);
    message_refused(w, letter);
}

/// A request for a message is refused, with no act of the OwnStation before it.
#[track_caller]
fn message_refused(w: &mut World, letter: StationLetter) {
    let mark = w.mark();
    w.request(letter, ForMessage);
    assert_eq!(w.refusals(mark, letter), [NotReady]);
    assert!(w.approvals(mark, letter).is_empty());
}

// No message may start on a new link until the radio is known to be released.
// Proves: TC-009-010
#[test]
fn the_radio_is_ready_once_its_link_is_there_and_it_counts_as_released() {
    let mut w = World::new(Setup::cat().direct());
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    let mark = w.mark();
    w.in_service();
    refused(&mut w, A);
    while !w.not_ready().is_empty() {
        assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
        w.step();
        assert!(w.clock.passed_ms() < 1_030_000, "a link");
    }
    assert!(w.count(mark, X::ReadTransmitting) >= 1);
    w.request(A, ForMessage);
    assert_eq!(w.approvals(mark, A).len(), 1);
    assert_eq!(w.halt_causes(mark), []);
}
