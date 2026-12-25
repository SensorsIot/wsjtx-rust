//! The definitions that cross the ports of ManualSelector.

use wsjt_rust_qso::StartRefusal;
use wsjt_rust_ranking::RankedMessage;

/// WsjtRustManualSelector::StationChosen.
#[derive(Debug, Clone, PartialEq)]
pub struct StationChosen {
    /// rankedMessage.
    pub ranked_message: RankedMessage,
    /// cqDirectiveConfirmed.
    pub cq_directive_confirmed: bool,
}

/// WsjtRustManualSelector::NotForStation.
#[derive(Debug, Clone, PartialEq)]
pub struct NotForStation {
    /// stationChosen.
    pub station_chosen: StationChosen,
}

/// WsjtRustManualSelector::WaitingStart.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WaitingStart {
    /// otherCallsign; none: the start held is a CQ.
    pub other_callsign: Option<String>,
}

/// WsjtRustManualSelector::HeldStartRefused.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HeldStartRefused {
    /// otherCallsign; none: the start refused is a CQ.
    pub other_callsign: Option<String>,
    /// reason.
    pub reason: StartRefusal,
}
