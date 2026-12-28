//! WsjtRustManualSelector::ManualSelector: the part, its CodeSeams filled, and the items it takes.

use wsjt_rust_qso::StartCQ;

use crate::port::StationChosen;
use crate::seams::{ManualCQSeam, ManualChoiceSeam, QsoSeam};

/// The ports of WsjtRustManualSelector::ManualSelector, filled by the entry point.
pub struct ManualSelectorSeams {
    /// ManualSelector::startPort.
    pub qso: Box<dyn QsoSeam>,
    /// ManualSelector::manualChoicePort, of Band Activity.
    pub manual_choice: Box<dyn ManualChoiceSeam>,
    /// ManualSelector::rxFrequencyChoicePort, of Rx Frequency.
    pub rx_frequency_choice: Box<dyn ManualChoiceSeam>,
    /// ManualSelector::manualCQPort, of the controls.
    pub manual_cq: Box<dyn ManualCQSeam>,
}

/// WsjtRustManualSelector::ManualSelector of one station. It keeps nothing: each start goes on at
/// once, and the QSO's refusal goes back over the port the start came by ('CL-010-29').
pub struct ManualSelector {
    seams: ManualSelectorSeams,
}

impl ManualSelector {
    pub fn new(seams: ManualSelectorSeams) -> Self {
        Self { seams }
    }

    /// manualChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen(&mut self, station_chosen: StationChosen) {
        let received_message = station_chosen.ranked_message.decoded_message;
        if let Some(refused) = self.seams.qso.call_station(received_message) {
            self.seams.manual_choice.start_refused(refused);
        }
    }

    /// rxFrequencyChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen_in_rx_frequency(&mut self, station_chosen: StationChosen) {
        let received_message = station_chosen.ranked_message.decoded_message;
        if let Some(refused) = self.seams.qso.call_station(received_message) {
            self.seams.rx_frequency_choice.start_refused(refused);
        }
    }

    /// manualCQPort, ManualCQPort::startCQ.
    pub fn start_cq(&mut self, start_cq: StartCQ) {
        if let Some(refused) = self.seams.qso.start_cq(start_cq) {
            self.seams.manual_cq.start_refused(refused);
        }
    }
}
