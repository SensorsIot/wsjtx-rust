//! The UIs as both links use them: what they show, for whoever follows them, and the way of an act to
//! its UI.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use wsjt_rust_settings::{RadioChoice, StationLetter};
use wsjt_rust_ui::{ActAnswer, ActId, LinksSeam, ShackAct, ShackValue, SourcedItem, StationAct};

use super::shared::{index_of, Shared, StationPlace};
use crate::journal::EMERGENCY_HALT_ASKED;
use crate::operator_link::{Answered, UiAct, UiChange, UisSeam};
use crate::shack::STATION_LETTERS;
use crate::threads::{ShackEvent, StationEvent};

/// What the UIs show, with those who follow it. Each thread gives its UI's changes under the one
/// lock under which a follower takes what is shown: so none is missing and none comes twice.
#[derive(Default)]
pub(super) struct Hub {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    ended: bool,
    followers: Vec<Sender<Arc<UiChange>>>,
    shack: Vec<Arc<UiChange>>,
    own_stations: [Option<ShownStation>; STATION_LETTERS.len()],
}

#[derive(Default)]
struct ShownStation {
    values: Vec<Arc<UiChange>>,
    items: Vec<Arc<UiChange>>,
}

impl State {
    fn give(&mut self, change: &Arc<UiChange>) {
        self.followers
            .retain(|follower| follower.send(Arc::clone(change)).is_ok());
    }
}

impl Hub {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The changes of the ShackUI.
    pub fn shack_changed(&self, changes: Vec<ShackValue>) {
        let mut state = self.lock();
        for value in changes {
            let change = Arc::new(UiChange::ShackValue(value));
            keep(&mut state.shack, &change);
            state.give(&change);
        }
    }

    /// The OwnStation joins the shack, or leaves it.
    pub fn own_station(&self, letter: StationLetter, there: bool) {
        let mut state = self.lock();
        state.own_stations[index_of(letter)] = there.then(ShownStation::default);
        state.give(&Arc::new(UiChange::OwnStation(letter, there)));
    }

    /// The changes of the StationUI in their order, and where its items changed, all those it shows.
    /// Those of an OwnStation that has ended come too late: its letter may be another's already.
    pub fn station_changed(
        &self,
        letter: StationLetter,
        place: &StationPlace,
        changes: Vec<UiChange>,
        items: Option<Vec<SourcedItem>>,
    ) {
        let mut state = self.lock();
        if place.ends() || state.own_stations[index_of(letter)].is_none() {
            return;
        }
        for change in changes {
            let change = Arc::new(change);
            if let (UiChange::StationValue(..), Some(shown)) =
                (change.as_ref(), &mut state.own_stations[index_of(letter)])
            {
                keep(&mut shown.values, &change);
            }
            state.give(&change);
        }
        if let (Some(items), Some(shown)) = (items, &mut state.own_stations[index_of(letter)]) {
            shown.items = items
                .into_iter()
                .map(|item| Arc::new(UiChange::StationItem(letter, item)))
                .collect();
        }
    }

    /// The run has ended: no change follows, also for whoever follows from now on.
    pub fn end(&self) {
        let mut state = self.lock();
        state.ended = true;
        state.followers.clear();
    }

    pub fn has_station(&self, letter: StationLetter) -> bool {
        self.lock().own_stations[index_of(letter)].is_some()
    }

    pub fn follow(&self, changes: Sender<Arc<UiChange>>) -> Vec<Arc<UiChange>> {
        let mut state = self.lock();
        let mut shown = state.shack.clone();
        for (letter, own_station) in STATION_LETTERS.into_iter().zip(&state.own_stations) {
            if let Some(own_station) = own_station {
                shown.push(Arc::new(UiChange::OwnStation(letter, true)));
                shown.extend(own_station.values.iter().chain(&own_station.items).cloned());
            }
        }
        if !state.ended {
            state.followers.push(changes);
        }
        shown
    }

    /// The changes of one call are given under the lock.
    fn between_changes(&self, take: &mut dyn FnMut()) {
        let _state = self.lock();
        take();
    }
}

/// Keeps the value in the place of the one of its name, in the order of the list of names.
fn keep(shown: &mut Vec<Arc<UiChange>>, change: &Arc<UiChange>) {
    let place = place_of(change);
    match shown.binary_search_by_key(&place, |kept| place_of(kept)) {
        Ok(at) => shown[at] = Arc::clone(change),
        Err(at) => shown.insert(at, Arc::clone(change)),
    }
}

/// The place of the value's name in its list.
fn place_of(change: &UiChange) -> usize {
    match change {
        UiChange::ShackValue(value) => value.name() as usize,
        UiChange::StationValue(_, value) => value.name() as usize,
        UiChange::StationItem(..) | UiChange::OwnStation(..) => 0,
    }
}

/// UisSeam over the threads of the program.
pub(super) struct Uis(pub Arc<Shared>);

impl UisSeam for Uis {
    fn has_station(&self, own_station: StationLetter) -> bool {
        self.0.hub.has_station(own_station)
    }

    fn act(&self, act: UiAct, answered: Answered) {
        if self.0.ended() {
            return;
        }
        match act {
            UiAct::Shack(act) => {
                if matches!(act, ShackAct::EmergencyHaltRequest(_)) {
                    self.0.to_journal(None, EMERGENCY_HALT_ASKED.to_owned());
                }
                let _ = self.0.to_shack.send(ShackEvent::Act(act, answered));
            }
            UiAct::OwnStation(letter, act) => {
                let Some(place) = self.0.own_stations.get(letter) else {
                    answered(ActAnswer::NotFound);
                    return;
                };
                if matches!(act, StationAct::EmergencyHaltRequest(_)) {
                    // Before the shack has it, so that its line stands before what it does.
                    self.0
                        .to_journal(Some(letter), EMERGENCY_HALT_ASKED.to_owned());
                    // It goes to the shack from here, so that it waits for nothing the OwnStation's
                    // thread does; the OwnStation only answers it.
                    let _ = self.0.to_shack.send(ShackEvent::EmergencyHaltRequest);
                }
                let _ = place.events.send(StationEvent::Act(act, answered));
            }
        }
    }

    fn radio_list(&self) -> Vec<RadioChoice> {
        match self.0.settings.read().as_ref() {
            Some(settings) => settings.values.radio_list.clone(),
            None => Vec::new(),
        }
    }

    fn follow(&self, changes: Sender<Arc<UiChange>>) -> Vec<Arc<UiChange>> {
        self.0.hub.follow(changes)
    }

    fn between_changes(&self, take: &mut dyn FnMut()) {
        self.0.hub.between_changes(take);
    }
}

/// The seams of one UI: what it asked of its owners, showed and answered since the last look.
pub(super) struct UiEnds<A, C> {
    pub asked: RefCell<VecDeque<(ActId, A)>>,
    pub shown: RefCell<Vec<C>>,
    answers: RefCell<Vec<(ActId, ActAnswer)>>,
    waiting: RefCell<HashMap<ActId, Answered>>,
}

impl<A, C> Default for UiEnds<A, C> {
    fn default() -> Self {
        Self {
            asked: RefCell::default(),
            shown: RefCell::default(),
            answers: RefCell::default(),
            waiting: RefCell::default(),
        }
    }
}

impl<A, C> UiEnds<A, C> {
    /// The act has begun; its answer goes back by `answered`.
    pub fn begun(&self, id: ActId, answered: Answered) {
        self.waiting.borrow_mut().insert(id, answered);
    }

    pub fn answer(&self, id: ActId, answer: ActAnswer) {
        self.answers.borrow_mut().push((id, answer));
    }

    /// Gives back the answers the UI has given. The caller publishes before what they tell of.
    pub fn give_answers(&self) {
        for (id, answer) in self.answers.take() {
            let answered = self.waiting.borrow_mut().remove(&id);
            if let Some(answered) = answered {
                answered(answer);
            }
        }
    }

    /// No answer of an owner follows: each act that waits for one has reached its owner.
    pub fn give_up(&self) {
        self.give_answers();
        for (_, answered) in self.waiting.take() {
            answered(ActAnswer::Given);
        }
    }
}

/// The ends of the ShackUI.
pub(super) struct ShackUiEnds(pub Rc<UiEnds<ShackAct, ShackValue>>);

impl wsjt_rust_ui::ShackOwnersSeam for ShackUiEnds {
    fn request(&mut self, id: ActId, act: ShackAct) {
        self.0.asked.borrow_mut().push_back((id, act));
    }
}

impl LinksSeam<ShackValue> for ShackUiEnds {
    fn shown_value(&mut self, value: &ShackValue) {
        self.0.shown.borrow_mut().push(value.clone());
    }

    fn act_answer(&mut self, id: ActId, answer: ActAnswer) {
        self.0.answer(id, answer);
    }
}

/// The ends of the StationUI of the OwnStation.
pub(super) struct StationUiEnds(pub StationLetter, pub Rc<UiEnds<StationAct, UiChange>>);

impl wsjt_rust_ui::StationOwnersSeam for StationUiEnds {
    fn request(&mut self, id: ActId, act: StationAct) {
        self.1.asked.borrow_mut().push_back((id, act));
    }
}

impl LinksSeam<wsjt_rust_ui::StationValue> for StationUiEnds {
    fn shown_value(&mut self, value: &wsjt_rust_ui::StationValue) {
        let change = UiChange::StationValue(self.0, value.clone());
        self.1.shown.borrow_mut().push(change);
    }

    fn act_answer(&mut self, id: ActId, answer: ActAnswer) {
        self.1.answer(id, answer);
    }
}

impl wsjt_rust_ui::StationLinksSeam for StationUiEnds {
    fn shown_item(&mut self, item: &SourcedItem) {
        let change = UiChange::StationItem(self.0, item.clone());
        self.1.shown.borrow_mut().push(change);
    }
}
