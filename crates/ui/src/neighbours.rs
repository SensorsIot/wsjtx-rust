//! The definitions of WsjtRustSettings that cross between an OwnStation and its controls. The
//! OwnStation takes them and the settings do not, so they stand here and not in the crate of the
//! settings.

use wsjt_rust_settings::{Activity, OperatingMode, WhatRuns};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetOperatingMode {
    pub operating_mode: OperatingMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperatingModeRefused {
    pub what_runs: WhatRuns,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetOperatingStrategy {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetSpecialActivity {
    pub special_activity: Activity,
    pub qso_exchange: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetLogFields {
    pub tx_power: Option<String>,
    pub propagation_mode: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StrategySelectionRefused {
    pub what_runs: WhatRuns,
}
