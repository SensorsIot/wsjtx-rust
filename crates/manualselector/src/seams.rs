//! The CodeSeams of ManualSelector: its ports.
//!
//! The filler of a seam calls no operation of ManualSelector while ManualSelector calls it.

use wsjt_rust_qso::{StartCQ, StartRefused};
use wsjt_rust_ranking::band_picture::DecodedMessage;

use crate::port::NotForStation;

/// ManualSelector::startPort (WsjtRustQSO::StartPort), what the manual selector uses of it.
pub trait QsoSeam {
    /// StartPort::callStation, its receivedMessage the decoded message of the RankedMessage
    /// chosen; gives the StartPort::startRefused that answers it, where one does.
    fn call_station(&mut self, received_message: DecodedMessage) -> Option<StartRefused>;
    /// StartPort::startCQ; gives the StartPort::startRefused that answers it, where one does.
    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused>;
    /// StartPort::qsoActive.
    fn qso_active(&self) -> bool;
    /// StartPort::otherCallsign.
    fn other_callsign(&self) -> Option<String>;
}

/// ManualSelector::manualChoicePort or rxFrequencyChoicePort (~ManualChoicePort), its out items:
/// one answers a StationChosen, within its call.
pub trait ManualChoiceSeam {
    /// ManualChoicePort::notForStation.
    fn not_for_station(&mut self, not_for_station: NotForStation);
    /// ManualChoicePort::startRefused.
    fn start_refused(&mut self, start_refused: StartRefused);
}

/// ManualSelector::manualCQPort (~ManualCQPort), its out item, which answers a StartCQ within its
/// call. The port's out attributes are values of ManualSelector.
pub trait ManualCQSeam {
    /// ManualCQPort::startRefused.
    fn start_refused(&mut self, start_refused: StartRefused);
}
