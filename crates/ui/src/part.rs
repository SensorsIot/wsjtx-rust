//! WstxUI::ShackUI and WstxUI::StationUI: each keeps what its owners last gave it, for a BrowserPage
//! that opens and for the agent, passes every change on, and turns each act into one request to
//! its owner ('CL-010-16').
//!
//! A UI judges nothing: an act reaches its owner as it came, and the owner's answer goes back as it
//! came. A call returns at once and waits for no owner.

use crate::flows::{ShackAct, ShackItem, ShackValue, StationAct, StationItem, StationValue};
use crate::port::{ActAnswer, ActId};

/// The ports of WstxUI::ShackUI, filled by the entry point.
pub struct ShackUISeams {
    /// The owners of what the acts change.
    pub owners: Box<dyn ShackOwnersSeam>,
    /// ShackUI::uiPort.
    pub links: Box<dyn LinksSeam<ShackValue, ShackItem>>,
}

/// The owners behind the ports of WstxUI::ShackUI: the shack, the transmitter twin, the radio
/// controller, the shack log and the settings.
pub trait ShackOwnersSeam {
    /// Hands the act to its owner, which answers later by ShackUI::act_answered.
    fn request(&mut self, id: ActId, act: ShackAct);
}

/// The ports of WstxUI::StationUI and of its parts, filled by the entry point.
pub struct StationUISeams {
    /// The owners of what the acts change.
    pub owners: Box<dyn StationOwnersSeam>,
    /// StationUI::uiPort.
    pub links: Box<dyn LinksSeam<StationValue, StationItem>>,
}

/// The owners behind the ports of the parts of one WstxUI::StationUI.
pub trait StationOwnersSeam {
    /// Hands the act to its owner, which answers later by StationUI::act_answered.
    fn request(&mut self, id: ActId, act: StationAct);
}

/// WstxUI::UIPort, its out features, towards the operator link and the agent link.
pub trait LinksSeam<V, I> {
    /// shownValue: an owner gave the value.
    fn shown_value(&mut self, value: &V);
    /// shownValue: an owner gave the item.
    fn shown_item(&mut self, item: &I);
    /// actAnswer.
    fn act_answer(&mut self, id: ActId, answer: ActAnswer);
}

/// WstxUI::ShackUI.
pub struct ShackUI {
    _seams: ShackUISeams,
}

impl ShackUI {
    /// WstxUI::ShackUI at the shack's start: no value is given yet.
    pub fn new(seams: ShackUISeams) -> Self {
        todo!()
    }

    /// An owner gives a value, at the start and at each change.
    pub fn value(&mut self, value: ShackValue) {
        todo!()
    }

    /// An owner gives an item that answers no act.
    pub fn item(&mut self, item: ShackItem) {
        todo!()
    }

    /// UIPort::act.
    pub fn act(&mut self, id: ActId, act: ShackAct) {
        todo!()
    }

    /// The owner of an act answers it.
    pub fn act_answered(&mut self, id: ActId, answer: ActAnswer) {
        todo!()
    }

    /// The values given so far, each as last given, in the order of the list; with them a question
    /// that is still open.
    pub fn shown(&self) -> (Vec<&ShackValue>, Vec<&ShackItem>) {
        todo!()
    }
}

/// WstxUI::StationUI with its parts BandActivity, RxFrequency, Waterfall and Controls: which part
/// shows a value is the page's.
pub struct StationUI {
    _seams: StationUISeams,
}

impl StationUI {
    /// WstxUI::StationUI at the station's start: no value is given yet.
    pub fn new(seams: StationUISeams) -> Self {
        todo!()
    }

    /// An owner gives a value, at the start and at each change.
    pub fn value(&mut self, value: StationValue) {
        todo!()
    }

    /// An owner gives an item that answers no act.
    pub fn item(&mut self, item: StationItem) {
        todo!()
    }

    /// The band picture has a new source: the numbers of its messages begin anew, and those it kept
    /// are gone.
    pub fn new_source(&mut self) {
        todo!()
    }

    /// UIPort::act.
    pub fn act(&mut self, id: ActId, act: StationAct) {
        todo!()
    }

    /// The owner of an act answers it.
    pub fn act_answered(&mut self, id: ActId, answer: ActAnswer) {
        todo!()
    }

    /// The values given so far, each as last given, in the order of the list; with them the
    /// messages the band picture keeps, in the order of their numbers, each with what ranking last
    /// gave for it, and the last RankedList.
    pub fn shown(&self) -> (Vec<&StationValue>, Vec<&StationItem>) {
        todo!()
    }
}
