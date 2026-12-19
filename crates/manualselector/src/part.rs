//! WstxManualSelector::ManualSelector: the part, its CodeSeams filled, its value and the items it
//! takes.

use wstx_qso::{QSOEnded, StartCQ};
use wstx_radiocontroller::HaltCause;

use crate::port::{StationChosen, WaitingStart};
use crate::seams::{ManualChoiceSeam, QsoSeam};

/// The ports of WstxManualSelector::ManualSelector, filled by the entry point.
pub struct ManualSelectorSeams {
    /// ManualSelector::startPort.
    pub qso: Box<dyn QsoSeam>,
    /// ManualSelector::manualChoicePort, of Band Activity.
    pub manual_choice: Box<dyn ManualChoiceSeam>,
    /// ManualSelector::rxFrequencyChoicePort, of Rx Frequency.
    pub rx_frequency_choice: Box<dyn ManualChoiceSeam>,
}

/// WstxManualSelector::ManualSelector of one station, while Auto is off: the station makes a new
/// one each time Auto goes off ('CL-010-29'). It reads no clock and needs no `run`.
pub struct ManualSelector {}

impl ManualSelector {
    /// WstxManualSelector::ManualSelector, holding no start.
    pub fn new(seams: ManualSelectorSeams) -> Self {
        let _ = seams;
        todo!()
    }

    /// manualChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen(&mut self, station_chosen: StationChosen) {
        let _ = station_chosen;
        todo!()
    }

    /// rxFrequencyChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen_in_rx_frequency(&mut self, station_chosen: StationChosen) {
        let _ = station_chosen;
        todo!()
    }

    /// ManualCQPort::startCQ.
    pub fn start_cq(&mut self, start_cq: StartCQ) {
        let _ = start_cq;
        todo!()
    }

    /// StartPort::qsoEnded.
    pub fn qso_ended(&mut self, qso_ended: QSOEnded) {
        let _ = qso_ended;
        todo!()
    }

    /// A change of ManualSelector::emergencyHaltCause.
    pub fn emergency_halt_cause_changed(&mut self, emergency_halt_cause: Option<HaltCause>) {
        let _ = emergency_halt_cause;
        todo!()
    }

    /// ManualSelector::waitingStart.
    pub fn waiting_start(&self) -> Option<&WaitingStart> {
        todo!()
    }
}
