//! The CodeSeams of Auto: its ports and the attributes the station binds.
//!
//! The filler of a seam calls no operation of Auto while Auto calls it: a QSOEnded that a HaltQSO
//! brings is handed on after the call. Which seam reaches another thread says the crate's doc.

use wsjt_rust_qso::{HaltQSO, QSOExchange, SetTxOffset, StartCQ};
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_receive::{FreeSlotStatus, PeriodParity};
use wsjt_rust_settings::{Activity, Contest, OperatingMode, OperatingStrategy};

/// Auto::startPort (WsjtRustQSO::StartPort). A start and a HaltQSO take effect before their call
/// returns: the next read of the attributes says what the QSO made of them ('CL-039-05').
pub trait QsoSeam {
    /// StartPort::callStation, its receivedMessage the decoded message of the RankedMessage
    /// chosen.
    fn call_station(&mut self, received_message: DecodedMessage);
    /// StartPort::startCQ.
    fn start_cq(&mut self, start_cq: StartCQ);
    /// StartPort::haltQSO.
    fn halt_qso(&mut self, halt_qso: HaltQSO);
    /// StartPort::qsoActive.
    fn qso_active(&self) -> bool;
    /// StartPort::started.
    fn started(&self) -> bool;
    /// StartPort::otherCallsign.
    fn other_callsign(&self) -> Option<String>;
    /// StartPort::messageToSend.
    fn message_to_send(&self) -> Option<String>;
    /// StartPort::busyWith.
    fn busy_with(&self) -> Option<String>;
    /// StartPort::qsoExchangeRcvd.
    fn qso_exchange_rcvd(&self) -> Option<QSOExchange>;
}

/// Auto::settingsPort (~WsjtRustSettings::SettingsPort).
pub trait SettingsSeam {
    /// SettingsPort::operatingStrategies.
    fn operating_strategies(&self) -> Vec<OperatingStrategy>;
    /// SettingsPort::contests.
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
    /// SettingsPort::selectedContest. Only another contest, or none, starts Auto anew; changed keys
    /// of the same one count from the next list ('CL-039-22').
    SelectedContest,
    /// SettingsPort::callsign.
    Callsign,
    /// SettingsPort::gridLocator.
    GridLocator,
}

/// Auto::freeSlotsPort (~WsjtRustReceive::FreeSlotsPort).
pub trait ReceiveSeam {
    /// FreeSlotsPort::receiveReady.
    fn receive_ready(&self) -> bool;
    /// FreeSlotsPort::freeSlotStatus.
    fn free_slot_status(&self) -> Option<FreeSlotStatus>;
}

/// Auto::txOffsetPort (~WsjtRustTransmit::TxOffsetPort).
pub trait TransmitSeam {
    /// TxOffsetPort::txOffset, as transmit last published it: a SetTxOffset shows once transmit has
    /// taken it.
    fn tx_offset_hz(&self) -> f64;
    /// TxOffsetPort::setTxOffset.
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset);
}

/// The attributes of Auto the station binds (WsjtRustShack, the station's binds of auto).
pub trait StationSeam {
    /// Auto::selectedStrategy, with the keys SettingsSeam::operating_strategies gives it at the same
    /// moment.
    fn selected_strategy(&self) -> OperatingStrategy;
    /// Auto::operatingMode.
    fn operating_mode(&self) -> OperatingMode;
    /// Auto::band.
    fn band(&self) -> Option<String>;
    /// Auto::activityInForce.
    fn activity_in_force(&self) -> Activity;
    /// Auto::ownParity.
    fn own_parity(&self) -> PeriodParity;
    /// Auto::lastTransmissionStartMs.
    fn last_transmission_start_ms(&self) -> Option<i64>;
    /// Auto::qsoExchange.
    fn qso_exchange(&self) -> Option<String>;
    /// Auto::pskSpotsInUse.
    fn psk_spots_in_use(&self) -> bool;
    /// Auto::heardBy.
    fn heard_by(&self) -> Vec<String>;
    /// Auto::sendingPSKSpots.
    fn sending_psk_spots(&self) -> Vec<String>;
    /// Auto::keptCallsigns.
    fn kept_callsigns(&self) -> Vec<String>;
}

/// The attributes of StationSeam whose changes Auto is told. It reads the others when it takes a
/// list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    /// Auto::selectedStrategy. Only another strategy starts Auto anew; changed keys of the same one
    /// count from the next list ('CL-039-22').
    SelectedStrategy,
    /// Auto::activityInForce.
    ActivityInForce,
    /// Auto::qsoExchange.
    QsoExchange,
}
