//! WsjtRustManualSelector::ManualSelector: the part, its CodeSeams filled, its values and the items
//! it takes.

use wsjt_rust_qso::{QSOEnded, StartCQ, StartRefusal, StartRefused};
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_ranking::band_picture::DecodedMessage;

use crate::message::called_callsign;
use crate::port::{HeldStartRefused, NotForStation, StationChosen, WaitingStart};
use crate::seams::{ManualCQSeam, ManualChoiceSeam, QsoSeam};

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
    /// ManualSelector::manualCQPort, of the controls.
    pub manual_cq: Box<dyn ManualCQSeam>,
}

/// WsjtRustManualSelector::ManualSelector of one station, while Auto is off: the station makes a
/// new one each time Auto goes off ('CL-010-29'). It reads no clock and needs no `run`.
pub struct ManualSelector {
    seams: ManualSelectorSeams,
    held: Option<HeldStart>,
    held_refused: Option<HeldStartRefused>,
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

/// What answers a StationChosen that is not simply taken.
enum ChoiceAnswer {
    NotForStation(Box<NotForStation>),
    StartRefused(StartRefused),
}

impl ChoiceAnswer {
    fn give(self, list: &mut dyn ManualChoiceSeam) {
        match self {
            Self::NotForStation(not_for_station) => list.not_for_station(*not_for_station),
            Self::StartRefused(start_refused) => list.start_refused(start_refused),
        }
    }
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
        Self {
            seams,
            held: None,
            held_refused: None,
        }
    }

    /// manualChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen(&mut self, station_chosen: StationChosen) {
        if let Some(answer) = self.choose(station_chosen) {
            answer.give(&mut *self.seams.manual_choice);
        }
    }

    /// rxFrequencyChoicePort, ManualChoicePort::stationChosen.
    pub fn station_chosen_in_rx_frequency(&mut self, station_chosen: StationChosen) {
        if let Some(answer) = self.choose(station_chosen) {
            answer.give(&mut *self.seams.rx_frequency_choice);
        }
    }

    /// ManualCQPort::startCQ.
    pub fn start_cq(&mut self, start_cq: StartCQ) {
        self.held_refused = None;
        if let Some(refused) = self.take(Start::Cq(start_cq)) {
            self.seams.manual_cq.start_refused(refused);
        }
    }

    /// StartPort::qsoEnded.
    pub fn qso_ended(&mut self, _qso_ended: QSOEnded) {
        if let Some(HeldStart { start, shown }) = self.held.take() {
            self.held_refused = self.give(start).map(|refused| HeldStartRefused {
                other_callsign: shown.other_callsign,
                reason: refused.reason,
            });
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

    /// ManualSelector::heldStartRefused.
    pub fn held_start_refused(&self) -> Option<&HeldStartRefused> {
        self.held_refused.as_ref()
    }

    /// Takes the choice of a station; gives what answers it to the list it came from.
    fn choose(&mut self, station_chosen: StationChosen) -> Option<ChoiceAnswer> {
        self.held_refused = None;
        if station_chosen.ranked_message.grey && !station_chosen.cq_directive_confirmed {
            return Some(ChoiceAnswer::NotForStation(Box::new(NotForStation {
                station_chosen,
            })));
        }
        let message = station_chosen.ranked_message.decoded_message;
        self.take(Start::Call(Box::new(message)))
            .map(ChoiceAnswer::StartRefused)
    }

    /// Gives a start on or holds it; gives the refusal of one that begins nothing.
    fn take(&mut self, start: Start) -> Option<StartRefused> {
        match (self.qso_now(), &start) {
            (QsoNow::WithStation, _) => self.hold(start),
            (QsoNow::CallingCq, Start::Cq(_)) => None,
            (QsoNow::CallingCq, Start::Call(_)) | (QsoNow::NotActive, _) => {
                // The operator's latest choice replaces a start still held for a QSOEnded on its
                // way.
                self.held = None;
                self.give(start)
            }
        }
    }

    fn hold(&mut self, start: Start) -> Option<StartRefused> {
        let other_callsign = match &start {
            Start::Cq(_) => None,
            Start::Call(message) => match called_callsign(message) {
                // The QSO would start nothing with it, and held it would show as a CQ.
                None => {
                    return Some(StartRefused {
                        reason: StartRefusal::StationNotCallable,
                    })
                }
                callsign => callsign,
            },
        };
        self.held = Some(HeldStart {
            start,
            shown: WaitingStart { other_callsign },
        });
        None
    }

    fn give(&mut self, start: Start) -> Option<StartRefused> {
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
