//! TC-009-015 'An emergency halt from each cause' ('CL-008-20'), on the assembled program.
//!
//! One OwnStation is the IC-7300 stand-in over CAT. The runs with more than one OwnStation use the
//! stand-in FlexRadio at FlexSessionSeam with two slices or more ('flex-waits').
//!
//! What the runs observe: each OwnStation's emergency_halt_cause, on_air, tune_on, auto_on and
//! off_reason as its StationUI shows them; the key and the release at Hamlib.

use std::sync::mpsc::Receiver;

use wsjt_rust_qso::StartCQ;
use wsjt_rust_radiocontroller::{
    HaltCause, HamlibExchange, RadioMode, RadioNotReady, Sideband, SliceLostAnswer,
};
use wsjt_rust_settings::StationLetter::{self, A, B, C};
use wsjt_rust_shack::{ShackLife, ShackThread, UiAct};
use wsjt_rust_transmit::{FindLevel, SetTune, TransmitterRefusal};
use wsjt_rust_ui::{
    ActAnswer, EmergencyHaltRequest, OffReason, SetAuto, ShackAct, StationAct, StationChosen,
    StationValue, StationValueName,
};

use crate::common::program::{
    is_key, is_release, taken, wait_answer, RadioSetup, Start, TestProgram, DIAL_20M_FT8,
    PERIOD_MS, USB_DATA,
};
use crate::common::TestFolder;

/// The program with its OwnStations active.
fn active(folder: &TestFolder, radio: RadioSetup) -> TestProgram {
    TestProgram::start_active(&Start::in_folder(folder, radio))
}

/// The operator asks for the emergency halt in the ShackUI; the place in the record from which on
/// it counts.
fn operator_halts(program: &TestProgram) -> usize {
    let from = program.record.len();
    let answer = program.emergency_halt();
    assert_eq!(answer, ActAnswer::Given, "the halt is taken");
    from
}

/// Every OwnStation of the shack shows the cause.
#[track_caller]
pub fn every_station_shows(program: &TestProgram, cause: HaltCause) {
    program.run_until("the cause at every OwnStation", |p| {
        p.own_stations()
            .iter()
            .all(|&l| p.halt_cause(l) == Some(cause))
    });
}

/// After the halt nothing is keyed at the radio, and a release followed it.
#[track_caller]
fn released_after(program: &TestProgram, from: usize) {
    program.run_until("the transmitter released", |p| !p.keyed());
    assert!(
        program.record.first_from(from, is_release).is_some(),
        "a release at the radio after the halt: {:?}",
        program.record.all()
    );
}

/// The clock goes on two periods, and nothing is keyed from `from` on.
#[track_caller]
fn nothing_keyed_from(program: &TestProgram, from: usize) {
    program.run(2 * PERIOD_MS);
    assert_eq!(
        program.record.first_from(from, is_key),
        None,
        "nothing keyed"
    );
    assert!(!program.keyed());
}

/// No OwnStation shows a cause over two periods.
#[track_caller]
fn no_cause_anywhere(program: &TestProgram) {
    for _ in 0..2 * PERIOD_MS / 500 {
        program.run(500);
        for letter in program.own_stations() {
            assert_eq!(program.halt_cause(letter), None, "no cause at {letter:?}");
        }
    }
}

#[track_caller]
fn auto_off_by_halt(program: &TestProgram, letter: StationLetter) {
    program.run_until("Auto off", |p| !p.auto_on(letter));
    let reason = program.station_value(letter, StationValueName::OffReason);
    assert_eq!(
        reason,
        Some(StationValue::OffReason(Some(OffReason::OffByEmergencyHalt)))
    );
}

// --- occasion operatorAsked, by the OwnStation's state at the halt.

// An OwnStation waiting for a slice must take the halt before it can start to transmit.
// Proves: TC-009-015
#[test]
fn a_station_in_startup_takes_the_halt_at_once() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let program = TestProgram::start(&start);
    program.wait_in_service();
    program.run_until("OwnStation A there", |p| p.own_stations().contains(&A));
    assert!(!program.slice_live(A), "no radio named: in startup");
    let from = operator_halts(&program);
    every_station_shows(&program, HaltCause::OperatorAsked);
    nothing_keyed_from(&program, from);
    assert!(!program.slice_live(A), "it stays in startup");
}

// The operator must see the cause even at an OwnStation that was only listening.
// Proves: TC-009-015
#[test]
fn a_station_in_receive_stays_there_with_the_cause() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let from = operator_halts(&program);
    every_station_shows(&program, HaltCause::OperatorAsked);
    nothing_keyed_from(&program, from);
    assert!(program.slice_live(A), "still in receive");
}

// An emergency halt must release the transmitter immediately even during Tune.
// Proves: TC-009-015
#[test]
fn a_tune_ends_at_once() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    assert!(taken(&program.tune(A, true)));
    program.run_until("the Tune on", |p| p.tune_on(A) && p.keyed());
    let from = operator_halts(&program);
    every_station_shows(&program, HaltCause::OperatorAsked);
    released_after(&program, from);
    program.run_until("the Tune off", |p| !p.tune_on(A));
    nothing_keyed_from(&program, program.record.len());
}

// --- The causes a twin sees.

const LSB: RadioMode = RadioMode {
    sideband: Some(Sideband::Lsb),
    data: false,
};

/// The radio keeps a difference that cannot be set back: the RadioMode or another value is
/// changed at the radio, and the radio takes the setting back without any effect.
pub fn difference_kept(program: &TestProgram, at: &str) {
    program.cat.set(|c| match at {
        "radioMode" => {
            c.takes_only
                .push(|x| matches!(x, HamlibExchange::SetRadioMode { .. }));
            c.radio_mode = LSB;
        }
        _ => {
            c.takes_only
                .push(|x| matches!(x, HamlibExchange::SetVox(_)));
            c.vox = true;
        }
    });
}

// A mode the radio will not restore must halt every OwnStation before it sends the wrong signal.
// Proves: TC-009-015
#[test]
fn a_radio_mode_the_twin_cannot_set_back_halts_every_station() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.calls_cq(A);
    let from = program.record.len();
    difference_kept(&program, "radioMode");
    every_station_shows(&program, HaltCause::RadioDiffers);
    program.run_until("no message to send", |p| p.message_to_send(A).is_none());
    nothing_keyed_from(&program, from);
}

// A dial the radio refuses must halt the shack before an OwnStation transmits on the wrong band.
// Proves: TC-009-015
#[test]
fn a_new_dial_the_radio_does_not_take_halts_every_station() {
    // A ChooseBand is refused while the QSO is active ('CL-008-11'): the OwnStation is in receive.
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.cat.set(|c| {
        c.takes_only
            .push(|x| matches!(x, HamlibExchange::SetFrequency(_)));
    });
    let from = program.record.len();
    let answer = program.choose_band(A, "40m");
    assert!(taken(&answer), "{answer:?}");
    every_station_shows(&program, HaltCause::RadioDiffers);
    assert_eq!(
        program.cat.get(|c| c.dial_hz),
        DIAL_20M_FT8,
        "nobody turned it"
    );
    nothing_keyed_from(&program, from);
}

// A radio setting that cannot be restored must stop operation even when the dial and mode agree.
// Proves: TC-009-015
#[test]
fn another_value_the_twin_cannot_set_back_halts_every_station() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let from = program.record.len();
    difference_kept(&program, "otherValue");
    every_station_shows(&program, HaltCause::RadioDiffers);
    nothing_keyed_from(&program, from);
}

// Another program holding the wrong mode must not leave this shack free to transmit.
// Proves: TC-009-015
#[test]
fn a_radio_mode_another_program_holds_halts_every_station() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.calls_cq(A);
    let from = program.record.len();
    // Another program on the same radio sets the RadioMode back each time the twin sets it: at
    // Hamlib the twin's setting has no effect, and the other value stays.
    program.cat.set(|c| {
        c.takes_only
            .push(|x| matches!(x, HamlibExchange::SetRadioMode { .. }));
        c.radio_mode = RadioMode {
            sideband: Some(Sideband::Usb),
            data: false,
        };
    });
    every_station_shows(&program, HaltCause::RadioDiffers);
    program.run_until("no message to send", |p| p.message_to_send(A).is_none());
    nothing_keyed_from(&program, from);
}

// An unconfirmed key must halt all OwnStations because they share the transmitter.
// Proves: TC-009-015
#[test]
fn a_key_the_radio_refuses_halts_every_station() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program
        .cat
        .set(|c| c.refuses.push(|x| matches!(x, HamlibExchange::Key { .. })));
    let answer = program.station_act(A, StationAct::StartCq(StartCQ));
    assert!(taken(&answer));
    every_station_shows(&program, HaltCause::RadioError);
    assert!(!program.keyed());
    program.run_until("no message to send", |p| p.message_to_send(A).is_none());
}

// --- What is no cause.

// A setting the radio restores must not interrupt the operator's QSO.
// Proves: TC-009-015
#[test]
fn a_difference_the_twin_sets_back_is_no_cause() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.cat.set(|c| c.radio_mode = LSB);
    program.run_until("the radio mode set back", |p| {
        p.cat.get(|c| c.radio_mode) == USB_DATA
    });
    no_cause_anywhere(&program);
}

// A missing slice alone must not halt the other OwnStations.
// Proves: TC-009-015
#[test]
fn a_slice_gone_is_no_cause() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    program.flex.slice_goes('B');
    program.run_until("B in startup", |p| !p.slice_live(B));
    no_cause_anywhere(&program);
}

// Failure to close a missing link alone must not force the operator to restart Auto.
// Proves: TC-009-015
#[test]
fn a_missing_link_that_does_not_close_is_no_cause() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    program.cat.set(|c| {
        c.silent = true;
        c.close_hangs = true;
    });
    no_cause_anywhere(&program);
    assert_eq!(program.radio_not_ready(), [RadioNotReady::LinkMissing]);
    assert!(!program.keyed());
}

// --- An OwnStation in startup while the shack is in service: its slice was closed outside.

// A fault on another slice must reach a waiting OwnStation while allowing a fresh manual Tune.
// Proves: TC-009-015
#[test]
fn a_cause_at_another_slice_halts_a_station_in_startup_and_then_its_tune_is_taken() {
    let (_folder, program) = halted_in_startup_then_attached();
    // The Tune is taken and asks for the transmitter, not dropped as one before the halt: on the
    // stand-in FlexRadio its check fails at its first step, radioNotReady ('CL-009-12').
    assert!(taken(&program.tune(B, true)), "the Tune taken");
    program.run_until("the Tune checked and refused by the radio", |p| {
        p.station_value(B, StationValueName::TransmitterRefusal)
            == Some(StationValue::TransmitterRefusal(Some(
                TransmitterRefusal::RadioNotReady,
            )))
    });
}

/// OwnStation B in startup (its slice closed outside) is halted by a cause at A's slice
/// (radioDiffers: A's slice stays at its dial when A's band is chosen), and then attached again.
fn halted_in_startup_then_attached() -> (TestFolder, TestProgram) {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    program.flex.slice_goes('B');
    program.run_until("B in startup", |p| !p.slice_live(B));
    let from = program.record.len();
    // The slice keeps the dial it has, unreported: nobody turns it at the radio.
    program.flex.set(|f| {
        f.dial_kept.insert('A', DIAL_20M_FT8);
    });
    let answer = program.choose_band(A, "40m");
    assert!(taken(&answer), "{answer:?}");
    every_station_shows(&program, HaltCause::RadioDiffers);
    nothing_keyed_from(&program, from);
    assert!(!program.slice_live(B), "B stays in startup");
    assert_eq!(program.halt_cause(B), Some(HaltCause::RadioDiffers));
    // A's dial can be set back from now on.
    program.flex.set(|f| f.dial_kept.clear());
    let answer = program.shack_act(ShackAct::SliceLostAnswer(SliceLostAnswer {
        letter: B,
        open_new: true,
    }));
    assert!(taken(&answer), "{answer:?}");
    program.run_until("B active again", |p| p.slice_live(B));
    (folder, program)
}

// --- In the shack's startup: the shack log is held at its read, so the shack stays in startup.

// An emergency halt must switch Auto off before startup can put a signal on air.
// Proves: TC-009-015
#[test]
fn the_operators_halt_in_the_shacks_startup_switches_auto_off() {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    start.hold_at_start = vec![ShackThread::Log];
    let program = TestProgram::start(&start);
    program.name_radio();
    program.run_until("A there", |p| p.own_stations().contains(&A));
    assert!(taken(&program.set_auto(A, true)));
    program.run_until("Auto on", |p| p.auto_on(A));
    let from = operator_halts(&program);
    every_station_shows(&program, HaltCause::OperatorAsked);
    auto_off_by_halt(&program, A);
    program.pace.release(ShackThread::Log);
    program.wait_in_service();
    nothing_keyed_from(&program, from);
    assert!(!program.auto_on(A));
}

// --- An act that waits when the halt comes: the OwnStation's thread is held while both are given.

/// The act is given while OwnStation A's thread is held, then the operator's halt; then the thread
/// goes on. Returns the act's answer.
fn act_waiting_at_halt(program: &TestProgram, act: StationAct) -> (ActAnswer, usize) {
    program.pace.hold(ShackThread::OwnStation(A));
    program.pace.wait_held(ShackThread::OwnStation(A));
    let answered: Receiver<ActAnswer> = program.act_later(UiAct::OwnStation(A, act));
    let from = program.record.len();
    let halt = program.act_later(UiAct::Shack(wsjt_rust_ui::ShackAct::EmergencyHaltRequest(
        EmergencyHaltRequest,
    )));
    assert_eq!(wait_answer(program, &halt), ActAnswer::Given);
    program.run(500);
    program.pace.release(ShackThread::OwnStation(A));
    (wait_answer(program, &answered), from)
}

#[track_caller]
fn dropped_as_taken(program: &TestProgram, act: StationAct) {
    let (answer, from) = act_waiting_at_halt(program, act);
    assert_eq!(answer, ActAnswer::Given, "answered as taken, not refused");
    every_station_shows(program, HaltCause::OperatorAsked);
    nothing_keyed_from(program, from);
    assert!(!program.tune_on(A));
    assert!(!program.auto_on(A));
    assert_eq!(program.message_to_send(A), None);
}

// A Tune queued before the halt must be acknowledged without keying the radio.
// Proves: TC-009-015
#[test]
fn a_tune_waiting_at_the_halt_is_dropped_and_answered_as_taken() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let set_tune = SetTune {
        enabled: true,
        tx_offset_hz: None,
    };
    dropped_as_taken(&program, StationAct::SetTune(set_tune));
}

// A pending level measurement must not send a test tone after the halt.
// Proves: TC-009-015
#[test]
fn a_level_finding_waiting_at_the_halt_is_dropped_and_answered_as_taken() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    dropped_as_taken(&program, StationAct::FindLevel(FindLevel));
}

// A queued CQ must not go on air after the operator halts the shack.
// Proves: TC-009-015
#[test]
fn a_cq_waiting_at_the_halt_is_dropped_and_answered_as_taken() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    dropped_as_taken(&program, StationAct::StartCq(StartCQ));
}

// An earlier DoubleClick must not start a call after the emergency halt.
// Proves: TC-009-015
#[test]
fn a_station_chosen_waiting_at_the_halt_is_dropped_and_answered_as_taken() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    let ranked_message = program.hears_cq(A);
    let chosen = StationChosen { ranked_message };
    dropped_as_taken(&program, StationAct::StationChosen(chosen));
}

// A pending Auto switch must not restart operation behind the operator's back.
// Proves: TC-009-015
#[test]
fn auto_switched_on_waiting_at_the_halt_is_dropped_and_answered_as_taken() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    dropped_as_taken(&program, StationAct::SetAuto(SetAuto { on: true }));
}

// The operator must be able to start again with a fresh request after the halt.
// Proves: TC-009-015
#[test]
fn an_act_given_after_the_halt_stands_and_is_carried_out() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Cat);
    operator_halts(&program);
    every_station_shows(&program, HaltCause::OperatorAsked);
    program.calls_cq_on_air(A);
    program.run_until("the cause cleared on the air", |p| {
        p.halt_cause(A).is_none()
    });
}

// --- More than one OwnStation: the stand-in FlexRadio.

// The operator must be able to stop the shared transmitter from any OwnStation.
// Proves: TC-009-015
#[test]
fn a_halt_asked_in_one_stations_ui_halts_every_station() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    program.calls_cq(A);
    let from = program.record.len();
    let answer = program.station_act(B, StationAct::EmergencyHaltRequest(EmergencyHaltRequest));
    assert_eq!(answer, ActAnswer::Given);
    every_station_shows(&program, HaltCause::OperatorAsked);
    program.run_until("A's QSO ended", |p| p.message_to_send(A).is_none());
    nothing_keyed_from(&program, from);
}

// A newly added OwnStation must accept a fresh Tune without inheriting an earlier halt.
// Proves: TC-009-015
#[test]
fn a_station_added_after_the_halt_shows_no_cause_and_its_tune_reaches_the_transmitter() {
    let folder = TestFolder::new();
    let program = active(&folder, RadioSetup::Flex(2));
    operator_halts(&program);
    every_station_shows(&program, HaltCause::OperatorAsked);
    // A radio that offers more slices adds OwnStations C and D ('CL-005-09').
    program.flex.becomes(4);
    program.name_radio_as(RadioSetup::Flex(4));
    program.wait_stations_active_of(RadioSetup::Flex(4));
    assert_eq!(program.halt_cause(C), None, "C shows no cause");
    // The Tune is taken and asks for the transmitter, not dropped by the halt: on the stand-in
    // FlexRadio its check fails at its first step, radioNotReady ('CL-009-12').
    assert!(taken(&program.tune(C, true)), "the Tune taken");
    program.run_until("the Tune checked and refused by the radio", |p| {
        p.station_value(C, StationValueName::TransmitterRefusal)
            == Some(StationValue::TransmitterRefusal(Some(
                TransmitterRefusal::RadioNotReady,
            )))
    });
}

// A further halt during shutdown must not disturb the release already in progress.
// Proves: TC-009-015
#[test]
fn a_halt_while_the_shack_closes_halts_nothing_more() {
    let folder = TestFolder::new();
    let mut program = active(&folder, RadioSetup::Cat);
    let _closing = program.confirm_closing();
    program.run_until("the shack closing", |p| p.life() != ShackLife::InService);
    let halt = program.act_later(UiAct::Shack(wsjt_rust_ui::ShackAct::EmergencyHaltRequest(
        EmergencyHaltRequest,
    )));
    program.run(500);
    assert_eq!(program.halt_cause(A), None, "no OwnStation given a halt");
    drop(halt);
    program.run_to_end();
}
