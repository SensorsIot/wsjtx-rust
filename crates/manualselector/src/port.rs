//! The definitions that cross the ports of ManualSelector.

use wsjt_rust_qso::StartRefusal;
use wsjt_rust_ranking::RankedMessage;

#[derive(Debug, Clone, PartialEq)]
pub struct StationChosen {
    pub ranked_message: RankedMessage,
    pub cq_directive_confirmed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotForStation {
    pub station_chosen: StationChosen,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WaitingStart {
    /// otherCallsign; none: the start held is a CQ.
    pub other_callsign: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HeldStartRefused {
    /// otherCallsign; none: the start refused is a CQ.
    pub other_callsign: Option<String>,
    pub reason: StartRefusal,
}
