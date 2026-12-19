//! The definitions of WstxSettings that cross between a station and its controls. The station takes
//! them and the settings do not, so they stand here and not in the crate of the settings.

use wstx_settings::{Activity, OperatingMode, WhatRuns};

/// WstxSettings::SetOperatingMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetOperatingMode {
    /// operatingMode.
    pub operating_mode: OperatingMode,
}

/// WstxSettings::OperatingModeRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperatingModeRefused {
    /// whatRuns.
    pub what_runs: WhatRuns,
}

/// WstxSettings::SetStrategyOrContest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetStrategyOrContest {
    /// name.
    pub name: Option<String>,
    /// contestId.
    pub contest_id: Option<String>,
}

/// WstxSettings::SetSpecialActivity.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetSpecialActivity {
    /// specialActivity.
    pub special_activity: Activity,
    /// qsoExchange.
    pub qso_exchange: Option<String>,
}

/// WstxSettings::SetLogFields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetLogFields {
    /// txPower.
    pub tx_power: Option<String>,
    /// propagationMode.
    pub propagation_mode: Option<String>,
}

/// WstxSettings::StrategySelectionRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StrategySelectionRefused {
    /// whatRuns.
    pub what_runs: WhatRuns,
}

/// WstxSettings::SelectionEnd.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionEnd {
    /// contestLeftOut.
    ContestLeftOut,
}
