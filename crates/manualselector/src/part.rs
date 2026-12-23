//! WsjtRustManualSelector::ManualSelector: the part, its CodeSeams filled, its value and the items
//! it takes.

use wsjt_rust_qso::{QSOEnded, StartCQ};
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_ranking::band_picture::DecodedMessage;

use crate::message::called_callsign;
use crate::port::{NotForStation, StationChosen, WaitingStart};
use crate::seams::{ManualChoiceSeam, QsoSeam};

#[cfg(test)]
mod tests;

/// The ports of WsjtRustManualSelector::ManualSelector, filled by the entry point.
pub struct ManualSelectorSeams {
    /// ManualSelector::startPort.
    pub qso: Box<dyn QsoSeam>,
    /// ManualSelector::manualChoicePort, of Band Activity.
    pub manual_choice: Box<dyn ManualChoiceSeam>,
    /// ManualSelector::rxFrequencyChoicePort, of Rx Frequency.
    pub rx_frequency_choice: Box<dyn ManualChoiceSeam>,
}

/// WsjtRustManualSelector::ManualSelector of one station, while Auto is off: the station makes a
/// new one each time Auto goes off ('CL-010-29'). It reads no clock and needs no `run`.
pub struct ManualSelector {
    seams: ManualSelectorSeams,
    held: Option<HeldStart>,
}

/// A start the operator chose.
enum Start {
    Call(Box<DecodedMessage>),
    Cq(StartCQ),
}

struct HeldStart {
    start: Start,
    shown: WaitingStart,
}

/// What the QSO is doing when a start comes.
enum QsoNow {
    NotActive,
    CallingCq,
    WithStation,
}

impl ManualSelector {
    /// WsjtRustManualSelector::ManualSelector, holding no start.
    pub fn new(seams: ManualSelectorSeams) -> Self {
        Self { seams, held: None }
    }

    /// manualChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen(&mut self, station_chosen: StationChosen) {
        if let Some(asked_back) = self.choose(station_chosen) {
            self.seams.manual_choice.not_for_station(asked_back);
        }
    }

    /// rxFrequencyChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen_in_rx_frequency(&mut self, station_chosen: StationChosen) {
        if let Some(asked_back) = self.choose(station_chosen) {
            self.seams.rx_frequency_choice.not_for_station(asked_back);
        }
    }

    /// ManualCQPort::startCQ.
    pub fn start_cq(&mut self, start_cq: StartCQ) {
        self.take(Start::Cq(start_cq));
    }

    /// StartPort::qsoEnded.
    pub fn qso_ended(&mut self, _qso_ended: QSOEnded) {
        if let Some(held) = self.held.take() {
            self.give(held.start);
        }
    }

    /// A change of ManualSelector::emergencyHaltCause.
    pub fn emergency_halt_cause_changed(&mut self, emergency_halt_cause: Option<HaltCause>) {
        if emergency_halt_cause.is_some() {
            self.held = None;
        }
    }

    /// ManualSelector::waitingStart.
    pub fn waiting_start(&self) -> Option<&WaitingStart> {
        self.held.as_ref().map(|held| &held.shown)
    }

    /// Takes the choice of a station, or gives it back for the list it came from to ask.
    fn choose(&mut self, station_chosen: StationChosen) -> Option<NotForStation> {
        if station_chosen.ranked_message.grey && !station_chosen.cq_directive_confirmed {
            return Some(NotForStation { station_chosen });
        }
        let message = station_chosen.ranked_message.decoded_message;
        self.take(Start::Call(Box::new(message)));
        None
    }

    fn take(&mut self, start: Start) {
        match (self.qso_now(), &start) {
            (QsoNow::WithStation, _) => self.hold(start),
            (QsoNow::CallingCq, Start::Cq(_)) => {}
            (QsoNow::CallingCq, Start::Call(_)) | (QsoNow::NotActive, _) => {
                // The operator's latest choice replaces a start still held for a QSOEnded on its
                // way.
                self.held = None;
                self.give(start);
            }
        }
    }

    fn hold(&mut self, start: Start) {
        let other_callsign = match &start {
            Start::Cq(_) => None,
            Start::Call(message) => match called_callsign(message) {
                // The QSO would start nothing with it, and held it would show as a CQ.
                None => return,
                callsign => callsign,
            },
        };
        self.held = Some(HeldStart {
            start,
            shown: WaitingStart { other_callsign },
        });
    }

    fn give(&mut self, start: Start) {
        match start {
            Start::Call(message) => self.seams.qso.call_station(*message),
            Start::Cq(start_cq) => self.seams.qso.start_cq(start_cq),
        }
    }

    fn qso_now(&self) -> QsoNow {
        if !self.seams.qso.qso_active() {
            QsoNow::NotActive
        } else if self.seams.qso.other_callsign().is_none() {
            QsoNow::CallingCq
        } else {
            QsoNow::WithStation
        }
    }
}
