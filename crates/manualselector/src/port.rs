//! The definitions that cross the ports of ManualSelector.

use wstx_ranking::RankedMessage;

/// WstxManualSelector::StationChosen.
#[derive(Debug, Clone, PartialEq)]
pub struct StationChosen {
    /// rankedMessage.
    pub ranked_message: RankedMessage,
    /// cqDirectiveConfirmed.
    pub cq_directive_confirmed: bool,
}

/// WstxManualSelector::NotForStation.
#[derive(Debug, Clone, PartialEq)]
pub struct NotForStation {
    /// stationChosen.
    pub station_chosen: StationChosen,
    /// why.
    pub why: String,
}

/// WstxManualSelector::WaitingStart.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WaitingStart {
    /// otherCallsign; none: the start held is a CQ.
    pub other_callsign: Option<String>,
}
