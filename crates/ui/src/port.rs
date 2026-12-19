//! What WstxUI itself defines of what crosses the ports of the UIs, and the answer of an act.

use crate::flows::AnswerItem;
use wstx_ranking::DXpeditionAddressee;

/// WstxUI::StartStations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartStations;

/// WstxUI::PauseStations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PauseStations;

/// WstxUI::ShackCloseRequest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShackCloseRequest;

/// WstxUI::ShackCloseQuestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShackCloseQuestion;

/// WstxUI::ShackCloseAnswer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShackCloseAnswer {
    /// confirmed.
    pub confirmed: bool,
}

/// WstxUI::EmergencyHaltRequest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EmergencyHaltRequest;

/// WstxUI::SetAuto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetAuto {
    /// on.
    pub on: bool,
}

/// WstxUI::TransmitCondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitCondition {
    /// on.
    On,
    /// onAuto.
    OnAuto,
    /// off.
    Off,
    /// halted.
    Halted,
    /// sliceNotLive.
    SliceNotLive,
}

/// WstxUI::OffReason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OffReason {
    /// offByEmergencyHalt.
    OffByEmergencyHalt,
    /// offByOperator.
    OffByOperator,
}

/// WstxSettings::MostWantedList as the link carries it, with its date alone ('CL-003-08').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedListDate {
    /// date.
    pub date: String,
}

/// WstxManualSelector::StationChosen as the link carries it: it names its RankedMessage. The
/// station gives the manual selector the RankedMessage itself (StationUI::ranked_message).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StationChosen {
    /// rankedMessage.
    pub ranked_message: RankedMessageRef,
    /// cqDirectiveConfirmed.
    pub cq_directive_confirmed: bool,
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

/// WstxUI::UIPort::actAnswer. Every act gets exactly one.
#[derive(Debug, Clone, PartialEq)]
pub enum ActAnswer {
    /// The owner has the act and gives no item of its own for it; a refusal it shows as a value
    /// (BandChoicePort::bandRefusal, TunePort::refusal) comes as that value.
    Given,
    /// `notFound`: a StationChosen whose RankedMessage is of an earlier source, or of a decoded
    /// message the band picture does not keep. No owner got the act. It is found on the station's
    /// thread, which has both, so that nothing can go between the check and the act.
    NotFound,
    /// The item with which the owner answers.
    Item(Box<AnswerItem>),
}
