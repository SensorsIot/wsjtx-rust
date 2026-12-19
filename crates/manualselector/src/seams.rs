//! The CodeSeams of ManualSelector: its ports.
//!
//! The filler of a seam calls no operation of ManualSelector while ManualSelector calls it. Every
//! seam is `Send`, so that the entry point may run ManualSelector on any thread.

use wstx_qso::StartCQ;
use wstx_ranking::band_picture::DecodedMessage;

use crate::port::NotForStation;

/// ManualSelector::startPort (WstxQSO::StartPort), what the manual selector uses of it.
pub trait QsoSeam: Send {
    /// StartPort::callStation, its receivedMessage the decoded message of the RankedMessage
    /// chosen.
    fn call_station(&mut self, received_message: DecodedMessage);
    /// StartPort::startCQ.
    fn start_cq(&mut self, start_cq: StartCQ);
    /// StartPort::qsoActive.
    fn qso_active(&self) -> bool;
    /// StartPort::otherCallsign.
    fn other_callsign(&self) -> Option<String>;
}

/// ManualSelector::manualChoicePort or rxFrequencyChoicePort (~ManualChoicePort), its out item.
pub trait ManualChoiceSeam: Send {
    /// ManualChoicePort::notForStation.
    fn not_for_station(&mut self, not_for_station: NotForStation);
}
