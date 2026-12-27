//! The CodeSeams of ManualSelector: its ports and the attributes the station binds.
//!
//! The filler of a seam calls no operation of ManualSelector while ManualSelector calls it: a
//! QSOEnded that a HaltQSO brings is handed on after the call.

use wsjt_rust_qso::{Activity, HaltQSO, PeriodParity, StartCQ, StartRefused};
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_settings::{Contest, OperatingMode, OperatingStrategy};

/// ManualSelector::startPort (WsjtRustQSO::StartPort), what the manual selector uses of it. A start
/// and a HaltQSO take effect before their call returns.
pub trait QsoSeam {
    /// StartPort::callStation, its receivedMessage the decoded message of the RankedMessage
    /// chosen; gives the StartPort::startRefused that answers it, where one does.
    fn call_station(&mut self, received_message: DecodedMessage) -> Option<StartRefused>;
    /// StartPort::startCQ; gives the StartPort::startRefused that answers it, where one does.
    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused>;
    fn halt_qso(&mut self, halt_qso: HaltQSO);
    fn qso_active(&self) -> bool;
    fn other_callsign(&self) -> Option<String>;
    fn message_to_send(&self) -> Option<String>;
    fn busy_with(&self) -> Option<String>;
}

/// ManualSelector::manualChoicePort or rxFrequencyChoicePort (~ManualChoicePort), its out item,
/// which answers a StationChosen within its call.
pub trait ManualChoiceSeam {
    fn start_refused(&mut self, start_refused: StartRefused);
}

/// ManualSelector::manualCQPort (~ManualCQPort), its out item, which answers a StartCQ within its
/// call. The port's out attributes are values of ManualSelector.
pub trait ManualCQSeam {
    fn start_refused(&mut self, start_refused: StartRefused);
}

/// ManualSelector::settingsPort (~WsjtRustSettings::SettingsPort).
pub trait SettingsSeam {
    /// SettingsPort::selectedContest, with the keys the settings hold for it at the same moment.
    fn selected_contest(&self) -> Option<Contest>;
    /// SettingsPort::callsign; empty: the shack has none.
    fn callsign(&self) -> String;
}

/// The attributes of SettingsSeam whose changes the manual selector is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsAttribute {
    SelectedContest,
}

/// The attributes of ManualSelector the station binds (WsjtRustShack, the station's binds of
/// manualSelector).
pub trait StationSeam {
    /// ManualSelector::selectedStrategy, with the keys the settings hold for it at the same moment.
    fn selected_strategy(&self) -> OperatingStrategy;
    /// The OperatingMode of the station, for the length and the parity of the periods.
    fn operating_mode(&self) -> OperatingMode;
    fn activity_in_force(&self) -> Activity;
    fn own_parity(&self) -> PeriodParity;
    fn last_transmission_start_ms(&self) -> Option<i64>;
    fn receive_ready(&self) -> bool;
    fn psk_spots_in_use(&self) -> bool;
    fn heard_by(&self) -> Vec<String>;
    fn sending_psk_spots(&self) -> Vec<String>;
}

/// The attributes of StationSeam whose changes the manual selector is told. A started transmission
/// is told by itself; the others it reads when it takes a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    SelectedStrategy,
    ActivityInForce,
    ReceiveReady,
}
