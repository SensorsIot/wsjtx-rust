//! TC-010-026 'A press of Free in the StationUI moves the Tx offset' ('CL-010-35'), on the assembled
//! program: the real receive judges the free slots from the audio of the test's band, the real QSO
//! chooses, and the real transmit takes the offset. The band is still, so that once a period has
//! counted every offset is quiet; before that no offset is free.

use wsjt_rust_qso::{MoveToFreeSlot, NoFreeSlot};
use wsjt_rust_receive::free_slot_limits::FT8_SIGNAL_HZ;
use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_ui::{ActAnswer, AnswerItem, StationAct, StationValue, StationValueName};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, PERIOD_MS};
use crate::common::TestFolder;

fn tx_offset(program: &TestProgram) -> f64 {
    match program.station_value(A, StationValueName::TxOffset) {
        Some(StationValue::TxOffset(hz)) => hz,
        other => panic!("txOffset given: {other:?}"),
    }
}

fn free_slots(program: &TestProgram) -> Option<FreeSlotStatus> {
    match program.station_value(A, StationValueName::FreeSlotStatus) {
        Some(StationValue::FreeSlotStatus(status)) => status,
        _ => None,
    }
}

fn press_free(program: &TestProgram) -> ActAnswer {
    program.station_act(A, StationAct::MoveToFreeSlot(MoveToFreeSlot))
}

/// The station with free slots of a counted period, before a press.
fn with_free_slots(folder: &TestFolder) -> TestProgram {
    let program = TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat));
    program.run_until("free slots", |p| {
        free_slots(p).is_some_and(|status| !status.slots.is_empty())
    });
    program
}

/// A press is answered by nothing more than Given, and the Tx offset the StationUI shows becomes
/// one whose signal lies in one free slot and does not overlap the signal before.
#[track_caller]
fn free_moves(program: &TestProgram) {
    let before = tx_offset(program);
    let slots = free_slots(program).expect("the free slots").slots;
    assert_eq!(press_free(program), ActAnswer::Given);
    program.run_until("the Tx offset moved", |p| tx_offset(p) != before);
    let after = tx_offset(program);
    let width = FT8_SIGNAL_HZ as f64;
    assert!(
        (after - before).abs() >= width,
        "{before} Hz to {after} Hz: the signals do not overlap"
    );
    let inside = slots
        .iter()
        .any(|s| s.lo_hz as f64 <= after && after + width <= s.hi_hz as f64);
    assert!(inside, "{after} Hz in one of {slots:?}");
}

// Proves: TC-010-026-P
#[test]
fn a_press_of_free_moves_the_tx_offset_into_a_free_slot() {
    let folder = TestFolder::new();
    let program = with_free_slots(&folder);
    free_moves(&program);
    assert_eq!(program.message_to_send(A), None, "nothing is started");
}

// Proves: TC-010-026-N
// Factor: freeSlotThere=false
#[test]
fn a_press_with_no_free_slot_brings_no_free_slot_back_and_the_tx_offset_stays() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    let none = |p: &TestProgram| free_slots(p).map_or(true, |status| status.slots.is_empty());
    assert!(none(&program), "inconclusive: a period has counted already");
    let before = tx_offset(&program);
    let answer = press_free(&program);
    assert!(none(&program), "inconclusive: a period counted meanwhile");
    let refused = NoFreeSlot {
        move_to_free_slot: MoveToFreeSlot,
    };
    let expected = ActAnswer::Item(Box::new(AnswerItem::NoFreeSlot(refused)));
    assert_eq!(answer, expected);
    program.run(PERIOD_MS);
    assert_eq!(tx_offset(&program), before);
}

// Proves: TC-010-026-P
// Factor: freeSlotThere=true; during a Tune, from the requirement
#[test]
fn a_press_of_free_during_a_tune_moves_the_tx_offset_and_the_tune_runs_on() {
    let folder = TestFolder::new();
    let program = with_free_slots(&folder);
    assert!(taken(&program.tune(A, true)));
    program.run_until("the Tune on the air", |p| p.tune_on(A) && p.on_air(A));
    free_moves(&program);
    assert!(program.tune_on(A) && program.on_air(A), "the Tune runs on");
}
