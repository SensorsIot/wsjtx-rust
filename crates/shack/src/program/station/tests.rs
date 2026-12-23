//! DetailTests of what an emergency halt does to the events that wait with it.

use std::sync::mpsc::{channel, Receiver};

use wsjt_rust_qso::{HaltQSO, StartCQ};
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_transmit::{FindLevel, SetTune};
use wsjt_rust_ui::{ActAnswer, SetAuto, StationAct};

use super::{drop_halted, halts_first};
use crate::threads::StationEvent;

fn act(act: StationAct) -> (StationEvent, Receiver<ActAnswer>) {
    let (to_test, answers) = channel();
    let answered = Box::new(move |answer| {
        let _ = to_test.send(answer);
    });
    (StationEvent::Act(act, answered), answers)
}

fn tune(enabled: bool) -> SetTune {
    SetTune {
        enabled,
        tx_offset_hz: None,
    }
}

fn halt() -> StationEvent {
    StationEvent::EmergencyHalt(HaltCause::OperatorAsked)
}

#[test]
fn an_act_that_starts_something_before_a_halt_is_answered_and_dropped() {
    for starting in [
        StationAct::StartCq(StartCQ),
        StationAct::SetAuto(SetAuto { on: true }),
        StationAct::SetTune(tune(true)),
        StationAct::FindLevel(FindLevel),
    ] {
        let (event, answers) = act(starting);
        let left = drop_halted(vec![event, StationEvent::SliceChanged, halt()]);
        assert_eq!(answers.try_recv(), Ok(ActAnswer::Given));
        assert!(matches!(
            left[..],
            [StationEvent::SliceChanged, StationEvent::EmergencyHalt(_)]
        ));
    }
}

#[test]
fn an_act_that_ends_something_is_carried_out_after_the_halt() {
    for ending in [
        StationAct::HaltQso(HaltQSO),
        StationAct::SetAuto(SetAuto { on: false }),
        StationAct::SetTune(tune(false)),
    ] {
        let (event, answers) = act(ending);
        let left = halts_first(drop_halted(vec![event, halt()]));
        assert!(answers.try_recv().is_err());
        assert!(matches!(
            left[..],
            [StationEvent::EmergencyHalt(_), StationEvent::Act(..)]
        ));
    }
}

#[test]
fn an_act_behind_the_last_halt_stays() {
    let (between, between_answers) = act(StationAct::StartCq(StartCQ));
    let (behind, behind_answers) = act(StationAct::StartCq(StartCQ));
    let left = drop_halted(vec![halt(), between, halt(), behind]);
    assert_eq!(between_answers.try_recv(), Ok(ActAnswer::Given));
    assert!(behind_answers.try_recv().is_err());
    assert!(matches!(
        left[..],
        [
            StationEvent::EmergencyHalt(_),
            StationEvent::EmergencyHalt(_),
            StationEvent::Act(..),
        ]
    ));
}
