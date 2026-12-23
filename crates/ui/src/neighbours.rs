//! The definitions of WsjtRustSettings that cross between a station and its controls. The station
//! takes them and the settings do not, so they stand here and not in the crate of the settings.

use wsjt_rust_settings::{Activity, OperatingMode, WhatRuns};

/// WsjtRustSettings::SetOperatingMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetOperatingMode {
    /// operatingMode.
    pub operating_mode: OperatingMode,
}

/// WsjtRustSettings::OperatingModeRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperatingModeRefused {
    /// whatRuns.
    pub what_runs: WhatRuns,
}

/// WsjtRustSettings::SetOperatingStrategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetOperatingStrategy {
    /// name.
    pub name: String,
}

/// WsjtRustSettings::SetSpecialActivity.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetSpecialActivity {
    /// specialActivity.
    pub special_activity: Activity,
    /// qsoExchange.
    pub qso_exchange: Option<String>,
}

/// WsjtRustSettings::SetLogFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetLogFields {
    /// txPower.
    pub tx_power: Option<String>,
    /// propagationMode.
    pub propagation_mode: Option<String>,
}

/// WsjtRustSettings::StrategySelectionRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StrategySelectionRefused {
    /// whatRuns.
    pub what_runs: WhatRuns,
}
