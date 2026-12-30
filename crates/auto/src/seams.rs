//! The CodeSeams of Auto: its ports and the attributes the station binds.
//!
//! The filler of a seam calls no operation of Auto while Auto calls it. Which seam reaches another
//! thread says the crate's doc.

use wsjt_rust_qso::{QSOCounts, QSOExchange, SetTxOffset, StartCQ, StartRefused};
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_receive::{FreeSlotStatus, PeriodParity};
use wsjt_rust_settings::{Activity, Contest, OperatingMode, OperatingStrategy};

use crate::port::{AutoStart, NextStationDropped, NextStationWaits, WaitReason};

/// Auto::startPort (WsjtRustQSO::StartPort). Read the result as soon as the start returns.
/// An accepted call that answers a repeat leaves qsoActive false and makes answerWaiting true
/// ('CL-010-42').
pub trait QsoSeam {
    /// StartPort::callStation, its receivedMessage the decoded message of the RankedMessage
    /// chosen; gives the StartPort::startRefused that answers it, where one does.
    fn call_station(&mut self, received_message: DecodedMessage) -> Option<StartRefused>;
    /// StartPort::startCQ; gives the StartPort::startRefused that answers it, where one does.
    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused>;
    fn qso_active(&self) -> bool;
    fn answer_waiting(&self) -> bool;
    /// StartPort::txOffsetKept: the operator's Tx=Rx holds the Tx offset ('CL-010-53').
    fn tx_offset_kept(&self) -> bool;
    fn other_callsign(&self) -> Option<String>;
    fn qso_exchange_rcvd(&self) -> Option<QSOExchange>;
    /// The QSO judges the list first so an answer on this list protects the QSO ('CL-039-22').
    fn qso_counts(&self) -> Option<QSOCounts>;
}

/// Auto::settingsPort (~WsjtRustSettings::SettingsPort).
pub trait SettingsSeam {
    fn operating_strategies(&self) -> Vec<OperatingStrategy>;
    fn contests(&self) -> Vec<Contest>;
    /// SettingsPort::selectedContest, with the keys `contests` gives it at the same moment.
    fn selected_contest(&self) -> Option<Contest>;
    /// SettingsPort::callsign; empty: the shack has none.
    fn callsign(&self) -> String;
    /// SettingsPort::gridLocator; empty: the shack has none.
    fn grid_locator(&self) -> String;
}

/// The attributes of SettingsSeam whose changes Auto is told. It reads the others when it takes a
/// list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsAttribute {
    /// SettingsPort::selectedContest. The context reasons depend on whether there is one; its keys
    /// Auto reads at each list.
    SelectedContest,
    GridLocator,
}

/// Auto::freeSlotsPort (~WsjtRustReceive::FreeSlotsPort).
pub trait ReceiveSeam {
    fn receive_ready(&self) -> bool;
    fn free_slot_status(&self) -> Option<FreeSlotStatus>;
}

/// Auto::txOffsetPort (~WsjtRustTransmit::TxOffsetPort).
pub trait TransmitSeam {
    /// TxOffsetPort::txOffset, as transmit last published it: a SetTxOffset shows once transmit has
    /// taken it.
    fn tx_offset_hz(&self) -> f64;
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset);
}

/// The attributes of Auto the station binds (WsjtRustShack, the station's binds of auto).
pub trait StationSeam {
    /// Auto::selectedStrategy, with the keys SettingsSeam::operating_strategies gives it at the same
    /// moment.
    fn selected_strategy(&self) -> OperatingStrategy;
    fn operating_mode(&self) -> OperatingMode;
    fn activity_in_force(&self) -> Activity;
    fn own_parity(&self) -> PeriodParity;
    fn qso_exchange(&self) -> Option<String>;
    fn psk_spots_in_use(&self) -> bool;
    fn heard_by(&self) -> Vec<String>;
    fn sending_psk_spots(&self) -> Vec<String>;
}

/// Auto::journalPort (AutoJournalPort), each as it happens ('CL-039-38').
pub trait JournalSeam {
    /// A change of AutoJournalPort::waitReason, with the new value; the first one of an Auto that
    /// waits for nothing does not come.
    fn wait_reason_changed(&mut self, wait_reason: Option<WaitReason>);
    fn auto_start(&mut self, auto_start: AutoStart);
    fn next_station_waits(&mut self, next_station_waits: NextStationWaits);
    fn next_station_dropped(&mut self, next_station_dropped: NextStationDropped);
}

/// The attributes of StationSeam whose changes Auto is told. It reads the others when it takes a
/// list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    ActivityInForce,
    QsoExchange,
}
