//! The CodeSeams of Auto: its ports and the attributes the OwnStation binds.
//!
//! The filler of a seam calls no operation of Auto while Auto calls it. Which seam reaches another
//! thread says the crate's doc.

use wsjt_rust_qso::{QSOCounts, SetTxOffset, StartAccepted, StartCQ, StartRefused};
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_receive::{FreeSlotStatus, PeriodParity};
use wsjt_rust_settings::{Activity, Contest, OperatingMode, OperatingStrategy};

use crate::port::{AutoStart, WaitReason};

/// Auto::startPort (WsjtRustQSO::StartPort). Read the result as soon as the start returns.
///
/// Both starts call `accepted` once where the QSO accepts one, before it gives transmit anything of
/// it: what Auto gives TransmitSeam there is in transmit's queue before the first message
/// (QSO::call_station_with, QSO::start_cq_with). At a refusal it is not called.
pub trait QsoSeam {
    /// StartPort::callStation, its receivedMessage the decoded message of the RankedMessage
    /// chosen; gives the StartPort::startRefused that answers it, where one does.
    fn call_station(
        &mut self,
        received_message: DecodedMessage,
        chosen_by_operator: bool,
        accepted: &mut dyn FnMut(StartAccepted),
    ) -> Option<StartRefused>;
    /// StartPort::startCQ; gives the StartPort::startRefused that answers it, where one does.
    fn start_cq(
        &mut self,
        start_cq: StartCQ,
        accepted: &mut dyn FnMut(StartAccepted),
    ) -> Option<StartRefused>;
    fn qso_active(&self) -> bool;
    /// StartPort::txOffsetKept: the operator's Tx=Rx holds the Tx offset ('CL-010-53').
    fn tx_offset_kept(&self) -> bool;
    fn other_callsign(&self) -> Option<String>;
    /// As the QSO has judged the list Auto takes ('CL-039-22').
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
    /// FreeSlotsPort::freeSlotStatusEven or freeSlotStatusOdd: that of the periods received of this
    /// parity, as it is now.
    fn free_slot_status(&self, received_in: PeriodParity) -> Option<FreeSlotStatus>;
}

/// Auto::txOffsetPort (~WsjtRustTransmit::TxOffsetPort).
pub trait TransmitSeam {
    /// TxOffsetPort::txOffset, as transmit last published it: a SetTxOffset shows once transmit has
    /// taken it.
    fn tx_offset_hz(&self) -> f64;
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset);
}

/// The attributes of Auto the OwnStation binds (WsjtRustShack, the OwnStation's binds of auto).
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
}

/// The attributes of StationSeam whose changes Auto is told. It reads the others when it takes a
/// list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    ActivityInForce,
    QsoExchange,
}
