//! TC-009-016: one station at a time on the transmitter, kept with its QSO and then given to the
//! stations that wait ('CL-009-17').

mod common;

use common::radio::X;
use common::{Event, Setup, World, A, B, C};
use wsjt_rust_radiocontroller::FlexCommand;
use wsjt_rust_settings::StationLetter;
use wsjt_rust_transmit::TransmitterNeed::{ForCq, ForQso};
use wsjt_rust_transmit::TransmitterRefusal::{
    OtherStationTransmits, RadioNotReady as NotReady, SwrFaultLasts,
};
use wsjt_rust_transmit::TransmitterUse::{ForMessage, ForTune};

/// The stations of this many slices at one transmitter.
fn stations(slice_count: i64) -> World {
    World::linked(Setup::flex(slice_count).direct())
}

#[track_caller]
fn approved(w: &mut World, letter: StationLetter) {
    let mark = w.mark();
    w.request(letter, ForMessage);
    assert_eq!(w.refusals(mark, letter), []);
    assert_eq!(w.approvals(mark, letter).len(), 1);
}

#[track_caller]
fn refused(w: &mut World, letter: StationLetter) {
    let mark = w.mark();
    w.request(letter, ForMessage);
    assert_eq!(w.refusals(mark, letter), [OtherStationTransmits]);
    assert!(w.approvals(mark, letter).is_empty());
}

/// The station is approved, keyed, and gives the transmitter back.
#[track_caller]
fn transmits(w: &mut World, letter: StationLetter) {
    approved(w, letter);
    w.until_keyed();
    gives_back(w, letter);
}

#[track_caller]
fn gives_back(w: &mut World, letter: StationLetter) {
    w.release(letter, false);
    w.until_released();
}

fn transmitter_commands(w: &World, mark: usize) -> Vec<FlexCommand> {
    let mut commands = w.flex_commands(mark);
    commands.retain(|c| {
        matches!(
            c,
            FlexCommand::Key | FlexCommand::Release | FlexCommand::MoveTransmitter(_)
        )
    });
    commands
}

// Proves: TC-009-016-P
#[test]
fn a_second_station_is_refused_while_the_first_is_approved() {
    let mut w = stations(2);
    w.need(A, Some(ForQso));
    w.need(B, Some(ForQso));
    let mark = w.mark();
    approved(&mut w, A);
    refused(&mut w, B);
    w.until_keyed();
    refused(&mut w, B);
    w.run_ms(1000);
    assert!(w.approved(A));
    let at_a = [FlexCommand::MoveTransmitter('A'), FlexCommand::Key];
    assert_eq!(transmitter_commands(&w, mark), at_a);
}

// Factor: secondRequest=noSecond
// Proves: TC-009-016-P
#[test]
fn a_station_alone_is_approved_at_once_every_time() {
    let mut w = World::linked(Setup::cat().direct());
    w.need(A, Some(ForCq));
    for _ in 0..3 {
        transmits(&mut w, A);
    }
}

// Factor: secondRequest=whileChecking
// Proves: TC-009-016-P
#[test]
fn a_second_station_is_refused_while_the_first_ones_check_runs() {
    let mut w = stations(2);
    w.need(B, Some(ForQso));
    let mark = w.mark();
    w.request(A, ForTune);
    refused(&mut w, B);
    w.until("the approval", 5000, |w| !w.approvals(mark, A).is_empty());
}

// Factor: secondRequest=whileListeningInQSO
// Proves: TC-009-016-P
#[test]
fn the_transmitter_stays_with_a_qso_while_it_listens() {
    let mut w = stations(2);
    w.need(A, Some(ForQso));
    w.need(B, Some(ForQso));
    transmits(&mut w, A);
    w.run_ms(10_000);
    refused(&mut w, B);
    approved(&mut w, A);
}

// Factor: secondRequest=afterQSOEnded
// Proves: TC-009-016-P
#[test]
fn the_end_of_a_qso_gives_the_transmitter_to_the_station_that_waits() {
    let mut w = stations(2);
    w.need(A, Some(ForQso));
    w.need(B, Some(ForQso));
    transmits(&mut w, A);
    refused(&mut w, B);
    w.need(A, None);
    w.need(A, Some(ForQso));
    refused(&mut w, A);
    let mark = w.mark();
    transmits(&mut w, B);
    let moved = FlexCommand::MoveTransmitter('B');
    let at_b = [moved, FlexCommand::Key, FlexCommand::Release];
    assert_eq!(transmitter_commands(&w, mark), at_b);
    w.need(B, None);
    approved(&mut w, A);
}

// Factor: secondRequest=afterUnansweredCQ
// Proves: TC-009-016-P
#[test]
fn a_cq_yields_to_the_station_that_waits() {
    let mut w = stations(2);
    w.need(A, Some(ForCq));
    w.need(B, Some(ForQso));
    approved(&mut w, A);
    refused(&mut w, B);
    w.until_keyed();
    gives_back(&mut w, A);
    refused(&mut w, A);
    approved(&mut w, B);
    w.need(A, Some(ForQso));
    refused(&mut w, A);
    w.until_keyed();
    gives_back(&mut w, B);
    refused(&mut w, A);
    w.need(B, None);
    approved(&mut w, A);
}

// Factor: secondRequest=afterAnsweredCQ
// Proves: TC-009-016-P
#[test]
fn a_cq_answered_before_the_other_is_approved_keeps_the_transmitter() {
    let mut w = stations(2);
    w.need(A, Some(ForCq));
    w.need(B, Some(ForQso));
    approved(&mut w, A);
    refused(&mut w, B);
    w.until_keyed();
    gives_back(&mut w, A);
    w.need(A, Some(ForQso));
    refused(&mut w, B);
    transmits(&mut w, A);
    w.need(A, None);
    approved(&mut w, B);
}

// Factor: secondRequest=twoWaiting
// Proves: TC-009-016-P
#[test]
fn two_stations_that_wait_are_served_in_the_order_they_were_refused() {
    let mut w = stations(3);
    for letter in [A, B, C] {
        w.need(letter, Some(ForQso));
    }
    approved(&mut w, A);
    refused(&mut w, B);
    refused(&mut w, C);
    w.until_keyed();
    gives_back(&mut w, A);
    w.need(A, None);
    refused(&mut w, C);
    transmits(&mut w, B);
    w.need(B, None);
    approved(&mut w, C);
}

// Factor: secondUse=forTune
// Proves: TC-009-016-P
#[test]
fn a_tune_is_refused_while_another_station_is_approved_and_waits_nowhere() {
    let mut w = stations(2);
    w.need(A, Some(ForCq));
    approved(&mut w, A);
    let mark = w.mark();
    w.request(B, ForTune);
    assert_eq!(w.refusals(mark, B), [OtherStationTransmits]);
    w.until_keyed();
    gives_back(&mut w, A);
    approved(&mut w, A);
}

// Factor: otherSlice=false
// Proves: TC-009-016-P
#[test]
fn a_transmitter_already_at_the_slice_is_not_moved() {
    let mut w = stations(2);
    w.need(A, Some(ForQso));
    transmits(&mut w, A);
    let mark = w.mark();
    approved(&mut w, A);
    w.until_keyed();
    assert_eq!(transmitter_commands(&w, mark), [FlexCommand::Key]);
}

// Proves: TC-009-016-P
#[test]
fn the_transmitter_moves_only_once_the_radio_is_confirmed_released() {
    let mut w = stations(2);
    w.need(A, Some(ForCq));
    w.need(B, Some(ForQso));
    approved(&mut w, A);
    refused(&mut w, B);
    w.until_keyed();
    let mark = w.mark();
    w.release(A, false);
    approved(&mut w, B);
    let keyed = |c: &FlexCommand| *c == FlexCommand::Key;
    w.until("the key", 5000, |w| w.flex_count(mark, keyed) == 1);
    let commands = w.flex_commands(mark);
    let place = |of: FlexCommand| commands.iter().position(|c| *c == of);
    let release = place(FlexCommand::Release).expect("a release");
    let moved = place(FlexCommand::MoveTransmitter('B')).expect("a move");
    let between = &commands[release..moved];
    assert!(between.contains(&FlexCommand::ReadTransmitting));
    assert!(moved < place(FlexCommand::Key).expect("a key"));
}

// Proves: TC-009-016-N
#[test]
fn a_station_whose_need_ends_waits_no_longer() {
    let mut w = stations(2);
    w.need(A, Some(ForCq));
    w.need(B, Some(ForQso));
    approved(&mut w, A);
    refused(&mut w, B);
    w.until_keyed();
    gives_back(&mut w, A);
    w.need(B, None);
    approved(&mut w, A);
}

// Proves: TC-009-016-N
#[test]
fn a_tune_holds_nothing_after_its_end() {
    let mut w = stations(2);
    w.need(B, Some(ForQso));
    let mark = w.mark();
    w.request(A, ForTune);
    w.until("the approval", 5000, |w| !w.approvals(mark, A).is_empty());
    w.until_keyed();
    gives_back(&mut w, A);
    approved(&mut w, B);
}

// Proves: TC-009-016-N
#[test]
fn another_stations_hold_is_named_before_a_halt() {
    let mut w = stations(2);
    w.need(A, Some(ForQso));
    w.need(B, Some(ForQso));
    transmits(&mut w, A);
    w.halt_transmitter();
    w.run_ms(500);
    refused(&mut w, B);
    let mark = w.mark();
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), [NotReady]);
}

// Factor: secondRequest=noSecond
// Proves: TC-009-016-N
#[test]
fn a_halt_is_named_before_an_swr_fault() {
    let mut w = World::linked(Setup::cat().direct());
    w.radio.set(|r| r.swr = Some(3.0));
    w.request(A, ForMessage);
    w.until_keyed();
    let mark = w.mark();
    w.waveform(A, 6000, 0);
    w.until("the fault", 10_000, |w| {
        w.refusals(mark, A) == [SwrFaultLasts]
    });
    w.run_ms(1000);
    assert_eq!(w.count(mark, X::Key), 0);
    let mark = w.mark();
    w.request(A, ForMessage);
    w.release(A, true);
    w.request(A, ForMessage);
    assert_eq!(w.refusals(mark, A), [NotReady, SwrFaultLasts]);
    assert_eq!(w.happened(mark, &Event::Approval(A, true, 0)), 0);
}
