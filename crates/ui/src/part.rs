//! WstxUI::ShackUI and WstxUI::StationUI: each keeps what its owners last gave it, for a BrowserPage
//! that opens and for the agent, passes every change on, and turns each act into one request to
//! its owner ('CL-010-16').
//!
//! A UI judges nothing: an act reaches its owner as it came, and the owner's answer goes back as it
//! came. A call returns at once and waits for no owner.

use crate::flows::{ShackAct, ShackItem, ShackValue, StationAct, StationItem, StationValue};
use crate::port::{ActAnswer, ActId, RankedMessageRef};
use wstx_ranking::RankedMessage;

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
    pub links: Box<dyn LinksSeam<StationValue, SourcedItem>>,
}

/// An item of a StationUI as it crosses the links.
#[derive(Debug, Clone, PartialEq)]
pub struct SourcedItem {
    /// Which of the sources of the station's receive the item's message numbers count in, 1 the
    /// first since the shack's start; given with each DecodedMessage, RankedMessage and
    /// RankedList, absent for every other item.
    pub source: Option<u64>,
    /// The item.
    pub item: StationItem,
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

    /// What a BrowserPage is given at its socket's opening ('CL-003-08'): the values given so far,
    /// each as last given, in the order of the list; and each ShackCloseQuestion and
    /// SliceLostQuestion not answered yet, in the order they came.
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

    /// An owner gives an item that answers no act. It goes to the links with the source that counts
    /// then.
    pub fn item(&mut self, item: StationItem) {
        todo!()
    }

    /// RxFrequencyPort::newSource: the message numbers begin anew, and the source counts one more.
    /// The rows shown stay, each with its own source.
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

    /// What a BrowserPage is given at its socket's opening ('CL-003-08'): the values given so far,
    /// each as last given, in the order of the list; and these items, in this order:
    /// 1. the periods Band Activity shows ('CL-057-03') and the one whose RankedList has not come
    ///    yet, of each its RankedMessages as ranking last gave them and after them its RankedList;
    /// 2. the latest rows of Rx Frequency, decoded messages and own transmissions, at most
    ///    rx_frequency_rows::AT_OPENING, oldest first, each decoded message with its
    ///    RankedMessages.
    ///
    /// Each item stands there once: a RankedMessage that has come with its period does not come
    /// again with its row. Two RankedMessages are the same where `source`, `message_number` and
    /// `dxpedition_addressee` are, since a DXpedition message has two.
    pub fn shown(&self) -> (Vec<&StationValue>, Vec<&SourcedItem>) {
        todo!()
    }

    /// The RankedMessage ranking last gave under the reference, for the StationChosen of the manual
    /// selector; none of an earlier source. It is there for every decoded message the band picture
    /// keeps (wstx_bandpicture::kept_messages); whether it keeps this one, the caller checks.
    pub fn ranked_message(&self, named: RankedMessageRef) -> Option<&RankedMessage> {
        todo!()
    }
}
