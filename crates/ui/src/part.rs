//! WsjtRustUI::ShackUI and WsjtRustUI::StationUI: each keeps what its owners last gave it, for a BrowserPage
//! that opens and for the agent, passes every change on, and turns each act into one request to
//! its owner ('CL-010-16').
//!
//! A UI judges nothing: an act reaches its owner as it came, and the owner's answer goes back as it
//! came. While Auto is on, a StationUI holds back a CQ and Free ('CL-039-35') and gives two requests
//! at a Halt QSO ('CL-037-04'). A call returns at once and waits for no owner.

mod shown;

use crate::flows::{ShackAct, ShackValue, StationAct, StationItem, StationValue};
use crate::port::{ActAnswer, ActId, RankedMessageRef};
use shown::ShownItems;
use std::collections::BTreeMap;
use wsjt_rust_auto::DropNextStation;
use wsjt_rust_ranking::RankedMessage;
use wsjt_rust_shacktime::CurrentTimeMs;

/// The ports of WsjtRustUI::ShackUI, filled by the entry point.
pub struct ShackUISeams {
    /// The owners of what the acts change.
    pub owners: Box<dyn ShackOwnersSeam>,
    /// ShackUI::uiPort.
    pub links: Box<dyn LinksSeam<ShackValue>>,
}

/// The owners behind the ports of WsjtRustUI::ShackUI: the shack, the transmitter twin, the radio
/// controller, the shack log and the settings.
pub trait ShackOwnersSeam {
    /// Hands the act to its owner, which answers later by ShackUI::act_answered.
    fn request(&mut self, id: ActId, act: ShackAct);
}

/// The ports of WsjtRustUI::StationUI and of its parts, filled by the entry point.
pub struct StationUISeams {
    /// The owners of what the acts change.
    pub owners: Box<dyn StationOwnersSeam>,
    /// StationUI::uiPort.
    pub links: Box<dyn StationLinksSeam>,
}

/// An item of a StationUI as it crosses the links.
#[derive(Debug, Clone, PartialEq)]
pub struct SourcedItem {
    /// Which of the sources of the station's receive the item's message numbers count in, 1 the
    /// first since the shack's start; given with each DecodedMessage, RankedMessage and
    /// RankedList, absent for every other item.
    pub source: Option<u64>,
    /// The item is a RankedList of a period that a change of the band ('CL-057-04') or of the
    /// OperatingMode ('CL-057-03') has hidden: Band Activity does not show it, its tally counts.
    pub hidden: bool,
    /// The item.
    pub item: StationItem,
}

/// The owners behind the ports of the parts of one WsjtRustUI::StationUI.
pub trait StationOwnersSeam {
    /// Hands the act to its owner, which answers later by StationUI::act_answered.
    fn request(&mut self, id: ActId, act: StationAct);
}

/// WsjtRustUI::UIPort, its out features, towards the operator link and the agent link.
pub trait LinksSeam<V> {
    /// shownValue: an owner gave the value.
    fn shown_value(&mut self, value: &V);
    fn act_answer(&mut self, id: ActId, answer: ActAnswer);
}

/// WsjtRustUI::UIPort of a StationUI, which alone shows items too.
pub trait StationLinksSeam: LinksSeam<StationValue> {
    /// shownValue: an owner gave the item.
    fn shown_item(&mut self, item: &SourcedItem);
}

pub struct ShackUI {
    seams: ShackUISeams,
    /// The values given so far, by their place in the list.
    values: BTreeMap<usize, ShackValue>,
}

impl ShackUI {
    /// WsjtRustUI::ShackUI at the shack's start: no value is given yet.
    pub fn new(seams: ShackUISeams) -> Self {
        Self {
            seams,
            values: BTreeMap::new(),
        }
    }

    /// An owner gives a value, at the start and at each change.
    pub fn value(&mut self, value: ShackValue) {
        self.seams.links.shown_value(&value);
        self.values.insert(value.name() as usize, value);
    }

    pub fn act(&mut self, id: ActId, act: ShackAct) {
        self.seams.owners.request(id, act);
    }

    /// The owner of an act answers it.
    pub fn act_answered(&mut self, id: ActId, answer: ActAnswer) {
        self.seams.links.act_answer(id, answer);
    }

    /// What a BrowserPage is given at its socket's opening ('CL-003-08'): the values given so far,
    /// each as last given, in the order of the list.
    pub fn shown(&self) -> Vec<&ShackValue> {
        self.values.values().collect()
    }
}

/// WsjtRustUI::StationUI with its parts BandActivity, RxFrequency, Waterfall and Controls: which
/// part shows a value is the page's.
pub struct StationUI {
    seams: StationUISeams,
    /// The values given so far, by their place in the list.
    values: BTreeMap<usize, StationValue>,
    items: ShownItems,
    /// The Halt QSO whose DropNextStation is not answered yet: the act has the answer of its
    /// HaltQSO alone.
    halting: Option<ActId>,
}

impl StationUI {
    /// WsjtRustUI::StationUI at the station's start: no value is given yet.
    pub fn new(seams: StationUISeams) -> Self {
        Self {
            seams,
            values: BTreeMap::new(),
            items: ShownItems::default(),
            halting: None,
        }
    }

    /// An owner gives a value, at the start and at each change.
    pub fn value(&mut self, value: StationValue) {
        self.seams.links.shown_value(&value);
        let begins_empty = matches!(
            value,
            StationValue::OperatingMode(_) | StationValue::Band(_)
        );
        let before = self.values.insert(value.name() as usize, value.clone());
        if begins_empty && before.is_some_and(|before| before != value) {
            // As an item, so that an open page hides the periods before it gets one that comes after
            // the change: the values reach it later than the items.
            if let Some(hidden) = self.items.begin_empty() {
                self.seams.links.shown_item(&hidden);
            }
        }
    }

    /// RxFrequency::band has changed, at RxFrequency::currentTimeMs. Where the station comes to
    /// another band than the last one it had, Rx Frequency is emptied and takes no message of a
    /// period that began before ('CL-057-04'); a band that is absent for a time is no change.
    ///
    /// To be called at the change itself, before the items that come after it. `value` is given the
    /// band too, for Band Activity and the pages, and can come later.
    pub fn rx_frequency_band(&mut self, band: Option<&str>, current_time: CurrentTimeMs) {
        if let Some(emptied) = band.and_then(|band| self.items.rx_band(band, current_time)) {
            self.seams.links.shown_item(&emptied);
        }
    }

    /// An owner gives an item that answers no act. It goes to the links with the source that counts
    /// then; a decoded message of the former band goes nowhere.
    pub fn item(&mut self, item: StationItem) {
        if let Some(item) = self.items.item(item) {
            self.seams.links.shown_item(&item);
        }
    }

    /// RxFrequencyPort::newSource: the message numbers begin anew, and the source counts one more.
    /// The rows shown stay, each with its own source.
    pub fn new_source(&mut self) {
        self.items.new_source();
    }

    pub fn act(&mut self, id: ActId, act: StationAct) {
        if self.is_auto_on() && is_held_back(&act) {
            self.seams.links.act_answer(id, ActAnswer::Given);
            return;
        }
        if self.is_auto_on() && matches!(act, StationAct::HaltQso(_)) {
            // Before the HaltQSO, at whose end Auto would call the next station ('CL-037-04').
            self.halting = Some(id);
            let drop_next = StationAct::DropNextStation(DropNextStation);
            self.seams.owners.request(id, drop_next);
        }
        self.seams.owners.request(id, act);
    }

    fn is_auto_on(&self) -> bool {
        let auto_on = StationValue::AutoOn(true);
        self.values.get(&(auto_on.name() as usize)) == Some(&auto_on)
    }

    /// The owner of an act answers it.
    pub fn act_answered(&mut self, id: ActId, answer: ActAnswer) {
        if self.halting.take_if(|halting| *halting == id).is_some() {
            return;
        }
        self.seams.links.act_answer(id, answer);
    }

    /// What a BrowserPage is given at its socket's opening ('CL-003-08'): the values given so far,
    /// each as last given, in the order of the list; and these items, in this order:
    /// 1. the latest RankedList alone, marked hidden, where a change of the band or OperatingMode has
    ///    hidden its period and no later one has come;
    /// 2. the latest rows of Rx Frequency since the last change of band, decoded messages and own
    ///    transmissions, at most rx_frequency_rows::AT_OPENING, oldest first, each decoded message
    ///    with its RankedMessages, also those of a hidden period;
    /// 3. the period Band Activity shows ('CL-057-03'), one the station has transmitted in since and
    ///    the one whose RankedList has not come yet, of each its RankedMessages as ranking last gave
    ///    them by themselves and after them its RankedList, which has the RankedMessages and the
    ///    source of the last one with any where the latest came without.
    ///
    /// Each item stands there once: a RankedMessage that has come with its row does not come again
    /// with its period. Two RankedMessages are the same where `source`, `message_number` and
    /// `dxpedition_addressee` are, since a DXpedition message has two.
    pub fn shown(&self) -> (Vec<&StationValue>, Vec<&SourcedItem>) {
        (self.values.values().collect(), self.items.shown())
    }

    /// The RankedMessage ranking last gave under the reference, for a StationChosen; none of an
    /// earlier source. It is there for every decoded message the band picture keeps
    /// (wsjt_rust_bandpicture::kept_messages); whether it keeps this one, the caller checks.
    pub fn ranked_message(&self, named: RankedMessageRef) -> Option<&RankedMessage> {
        self.items.ranked_message(named)
    }

    /// The same also of an earlier source, whose rows the lists still show: for the station Auto lets
    /// wait while receive is not ready ('CL-003-08').
    pub fn ranked_message_of_any_source(&self, named: RankedMessageRef) -> Option<&RankedMessage> {
        self.items.ranked_message_of_any_source(named)
    }
}

/// Whether the act leaves no StationUI while Auto is on ('CL-039-35').
fn is_held_back(act: &StationAct) -> bool {
    matches!(act, StationAct::StartCq(_) | StationAct::MoveToFreeSlot(_))
}
