//! What WsjtRustUI itself defines of what crosses the ports of the UIs, and the answer of an act.

use crate::flows::AnswerItem;
use wsjt_rust_ranking::DXpeditionAddressee;

/// WsjtRustUI::ShackCloseAnswer: the closing is confirmed. The page asks, and gives nothing at a
/// No.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShackCloseAnswer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EmergencyHaltRequest;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetAuto {
    pub on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitCondition {
    On,
    OnAuto,
    Off,
    Halted,
    SliceNotLive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OffReason {
    OffByEmergencyHalt,
    OffByOperator,
}

/// WsjtRustSettings::MostWantedList as the link carries it, with its date alone ('CL-003-08').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedListDate {
    pub date: String,
}

/// WsjtRustManualSelector::StationChosen as the link carries it: it names its RankedMessage. The
/// OwnStation gives the manual selector, or Auto while it is on, the RankedMessage itself
/// (StationUI::ranked_message).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StationChosen {
    pub ranked_message: RankedMessageRef,
}

/// A RankedMessage as an act names it: the page names the row it shows and sends none of the facts
/// back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RankedMessageRef {
    /// Which of receive's sources the number counts in (SourcedItem::source).
    pub source: u64,
    /// DecodedMessage::messageNumber of the RankedMessage's decoded message.
    pub message_number: u32,
    /// RankedMessage::dxpeditionAddressee, which tells the two RankedMessages of a DXpedition
    /// message apart.
    pub dxpedition_addressee: Option<DXpeditionAddressee>,
}

/// One act on its way to its owner and back. Whoever gives the act draws it, each once in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActId(pub u64);

/// WsjtRustUI::UIPort::actAnswer. Every act gets exactly one.
#[derive(Debug, Clone, PartialEq)]
pub enum ActAnswer {
    /// The owner has the act and gives no item of its own for it; a refusal it shows as a value
    /// (BandChoicePort::bandRefusal, TunePort::refusal) comes as that value.
    Given,
    /// `notFound`: a StationChosen whose RankedMessage is of an earlier source, or of a decoded
    /// message the band picture does not keep, and of no caller listed. No owner got the act. It is
    /// found on the OwnStation's thread, which has both, so that nothing can go between the check
    /// and the act.
    NotFound,
    /// The item with which the owner answers.
    Item(Box<AnswerItem>),
}
