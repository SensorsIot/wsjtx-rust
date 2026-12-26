//! DetailTests of what the links see of the UIs.

use std::sync::mpsc::channel;
use std::sync::Arc;

use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_ui::{ActAnswer, ActId, EmergencyHaltRequest, ShackValue, StationAct, StationValue};

use super::{Hub, UiEnds, Uis};
use crate::operator_link::{Answered, UiAct, UiChange, UisSeam};
use crate::program::tests::{place, shared};
use crate::threads::{ShackEvent, StationEvent};

fn auto_on(auto_on: bool) -> UiChange {
    UiChange::StationValue(A, StationValue::AutoOn(auto_on))
}

/// An answer that goes into the channel given back.
fn answered() -> (Answered, std::sync::mpsc::Receiver<ActAnswer>) {
    let (to_test, answers) = channel();
    let answered = Box::new(move |answer| {
        let _ = to_test.send(answer);
    });
    (answered, answers)
}

/// The changes of one call are all in the channel when another thread takes them between changes.
#[test]
fn changes_that_belong_together_are_taken_together() {
    let hub = Hub::default();
    let (to_test, changes) = channel();
    hub.follow(to_test);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for revision in 0..500 {
                hub.shack_changed(vec![
                    ShackValue::HoldTx(revision % 2 == 0),
                    ShackValue::Revision(revision),
                ]);
            }
        });
        let mut taken = 0;
        while taken < 1000 {
            let mut count = 0;
            hub.between_changes(&mut || count += changes.try_iter().count());
            assert_eq!(count % 2, 0);
            taken += count;
        }
    });
}

#[test]
fn a_follower_gets_each_value_once_as_last_given_and_then_each_change() {
    let (hub, (place, _events)) = (Hub::default(), place());
    hub.shack_changed(vec![
        ShackValue::HoldTx(true),
        ShackValue::ShackClosing(false),
        ShackValue::HoldTx(false),
    ]);
    hub.station(A, true);
    hub.station_changed(A, &place, vec![auto_on(false), auto_on(true)], None);

    let (to_test, changes) = channel();
    let shown = hub.follow(to_test);
    let shown: Vec<_> = shown.iter().map(|change| change.as_ref().clone()).collect();
    assert_eq!(
        shown,
        [
            UiChange::ShackValue(ShackValue::ShackClosing(false)),
            UiChange::ShackValue(ShackValue::HoldTx(false)),
            UiChange::Station(A, true),
            auto_on(true),
        ]
    );
    assert!(changes.try_recv().is_err());

    hub.station_changed(A, &place, vec![auto_on(false)], None);
    hub.station(A, false);
    let given: Vec<_> = changes
        .try_iter()
        .map(|change| change.as_ref().clone())
        .collect();
    assert_eq!(given, [auto_on(false), UiChange::Station(A, false)]);
}

#[test]
fn a_station_that_has_ended_changes_nothing_of_the_next_one_of_its_letter() {
    let (hub, (ended, _events)) = (Hub::default(), place());
    hub.station(A, true);
    ended.end();
    hub.station(A, false);
    hub.station(A, true);
    hub.station_changed(A, &ended, vec![auto_on(true)], None);
    let (to_test, _changes) = channel();
    let shown = hub.follow(to_test);
    assert_eq!(*shown[0], UiChange::Station(A, true));
    assert_eq!(shown.len(), 1);
}

#[test]
fn the_followers_are_dropped_at_the_end() {
    let hub = Hub::default();
    let (to_test, changes) = channel();
    hub.follow(to_test);
    hub.end();
    assert!(changes.recv().is_err());
}

#[test]
fn an_act_reaches_its_station_and_one_for_no_station_is_not_found() {
    let (shared, _queues) = shared();
    let (station, events) = place();
    shared.stations.set(A, Some(Arc::new(station)));
    let uis = Uis(Arc::clone(&shared));
    let act = |letter| {
        let (answered, answers) = answered();
        let halt = StationAct::HaltQso(wsjt_rust_qso::HaltQSO);
        uis.act(UiAct::Station(letter, halt), answered);
        answers
    };
    let _answers = act(A);
    assert!(matches!(
        events.try_recv(),
        Ok(StationEvent::Act(StationAct::HaltQso(_), _))
    ));
    assert_eq!(act(B).try_recv(), Ok(ActAnswer::NotFound));
}

#[test]
fn an_emergency_halt_in_a_station_ui_goes_to_the_shack_at_once() {
    let (shared, shack_events) = shared();
    let (station, events) = place();
    shared.stations.set(A, Some(Arc::new(station)));
    let halt = StationAct::EmergencyHaltRequest(EmergencyHaltRequest);
    let (answered, _answers) = answered();
    Uis(shared).act(UiAct::Station(A, halt), answered);
    assert!(matches!(
        shack_events.try_recv(),
        Ok(ShackEvent::EmergencyHaltRequest)
    ));
    assert!(matches!(events.try_recv(), Ok(StationEvent::Act(..))));
}

#[test]
fn an_act_after_the_end_gets_no_answer() {
    let (shared, _queues) = shared();
    shared.end();
    let (answered, answers) = answered();
    let halt = StationAct::HaltQso(wsjt_rust_qso::HaltQSO);
    Uis(shared).act(UiAct::Station(A, halt), answered);
    assert!(answers.recv().is_err());
}

#[test]
fn an_answer_waits_until_it_is_given_and_goes_to_its_own_act() {
    let ends = UiEnds::<StationAct, UiChange>::default();
    let (first, first_answers) = answered();
    let (second, second_answers) = answered();
    ends.begun(ActId(1), first);
    ends.begun(ActId(2), second);
    ends.answer(ActId(2), ActAnswer::NotFound);
    assert!(second_answers.try_recv().is_err());
    ends.give_answers();
    assert_eq!(second_answers.try_recv(), Ok(ActAnswer::NotFound));
    assert!(first_answers.try_recv().is_err());
    ends.give_up();
    assert_eq!(first_answers.try_recv(), Ok(ActAnswer::Given));
}
