//! WstxAuto::Auto: the part, its CodeSeams filled, its values and the items it takes.

use wstx_qso::{QSOEnded, TxChoice};
use wstx_ranking::RankedList;

use crate::port::{LeaveCount, Leaving, RetryPause, WaitReason};
use crate::seams::{
    QsoSeam, ReceiveSeam, SettingsAttribute, SettingsSeam, StationAttribute, StationSeam,
    TransmitSeam,
};

/// The ports of WstxAuto::Auto, filled by the entry point.
pub struct AutoSeams {
    /// Auto::startPort.
    pub qso: Box<dyn QsoSeam>,
    /// Auto::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// Auto::freeSlotsPort.
    pub receive: Box<dyn ReceiveSeam>,
    /// Auto::txOffsetPort.
    pub transmit: Box<dyn TransmitSeam>,
    /// The attributes the station binds.
    pub station: Box<dyn StationSeam>,
}

/// WstxAuto::Auto of one station, from its switching on to its switching off: the station makes a
/// new one each time ('CL-039-22'). It reads no clock and needs no `run`.
pub struct Auto {}

impl Auto {
    /// WstxAuto::Auto switched on. It takes the context reasons that hold then.
    pub fn new(seams: AutoSeams) -> Self {
        let _ = seams;
        todo!()
    }

    /// RankedListPort::rankedList.
    pub fn ranked_list(&mut self, ranked_list: RankedList) {
        let _ = ranked_list;
        todo!()
    }

    /// StartPort::qsoEnded.
    pub fn qso_ended(&mut self, qso_ended: QSOEnded) {
        let _ = qso_ended;
        todo!()
    }

    /// FreeSlotsPort::receiveReady has changed.
    pub fn receive_ready_changed(&mut self) {
        todo!()
    }

    /// StartPort::messageToSend has changed, which puts the paused calls back to 0 ('CL-097-06').
    pub fn message_to_send_changed(&mut self) {
        todo!()
    }

    /// An attribute of SettingsSeam has changed.
    pub fn settings_changed(&mut self, attribute: SettingsAttribute) {
        let _ = attribute;
        todo!()
    }

    /// An attribute of StationSeam has changed. Where a change of the selection changes several,
    /// each is told once all of them have their new values.
    pub fn station_changed(&mut self, attribute: StationAttribute) {
        let _ = attribute;
        todo!()
    }

    /// Auto::waitReason.
    pub fn wait_reason(&self) -> Option<WaitReason> {
        todo!()
    }

    /// Auto::left.
    pub fn left(&self) -> Option<&Leaving> {
        todo!()
    }

    /// Auto::retryPauses.
    pub fn retry_pauses(&self) -> &[RetryPause] {
        todo!()
    }

    /// Auto::leaveCount.
    pub fn leave_count(&self) -> Option<LeaveCount> {
        todo!()
    }

    /// Auto::pausedCalls.
    pub fn paused_calls(&self) -> Option<i64> {
        todo!()
    }

    /// Auto::cqPauseLeft.
    pub fn cq_pause_left(&self) -> Option<i64> {
        todo!()
    }

    /// Auto::txChoice.
    pub fn tx_choice(&self) -> Option<TxChoice> {
        todo!()
    }
}
