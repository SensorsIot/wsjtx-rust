//! The CodeSeams of ManualSelector: its ports.
//!
//! The filler of a seam calls no operation of ManualSelector while ManualSelector calls it.

use wsjt_rust_qso::{StartCQ, StartRefused};
use wsjt_rust_ranking::band_picture::DecodedMessage;

/// ManualSelector::startPort (WsjtRustQSO::StartPort), what the manual selector uses of it. A start
/// takes effect before its call returns.
pub trait QsoSeam {
    /// StartPort::callStation, its receivedMessage the decoded message of the RankedMessage
    /// chosen; gives the StartPort::startRefused that answers it, where one does.
    fn call_station(
        &mut self,
        received_message: DecodedMessage,
        chosen_by_operator: bool,
    ) -> Option<StartRefused>;
    /// StartPort::startCQ; gives the StartPort::startRefused that answers it, where one does.
    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused>;
}

/// ManualSelector::manualChoicePort and rxFrequencyChoicePort (~ManualChoicePort), their out item,
/// which answers a StationChosen within its call.
pub trait ManualChoiceSeam {
    fn start_refused(&mut self, start_refused: StartRefused);
}

/// ManualSelector::manualCQPort (~ManualCQPort), its out item, which answers a StartCQ within its
/// call.
pub trait ManualCQSeam {
    fn start_refused(&mut self, start_refused: StartRefused);
}
