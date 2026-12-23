//! The values of WsjtRustQSO.

/// QSO::SignalReportRange.
pub mod signal_report_range {
    /// minimumDb.
    pub const MINIMUM_DB: i32 = -50;
    /// maximumDb.
    pub const MAXIMUM_DB: i32 = 49;
}

/// QSO::DialogueLimits.
pub mod dialogue_limits {
    /// maxEntries.
    pub const MAX_ENTRIES: usize = 16;
}

/// QSO::BusyOtherStationLimits.
pub mod busy_other_station_limits {
    /// freeTextHz.
    pub const FREE_TEXT_HZ: i64 = 10;
}

/// QSO::TUWindow.
pub mod tu_window {
    /// lastTransmissionS.
    pub const LAST_TRANSMISSION_S: i64 = 15;
    /// lastRr73S.
    pub const LAST_RR73_S: i64 = 3;
}

/// QSO::UnloggedQSOLimits.
pub mod unlogged_qso_limits {
    /// keptMinutes.
    pub const KEPT_MINUTES: i64 = 30;
}

/// QSO::HoundLimits.
pub mod hound_limits {
    /// callingMs.
    pub const CALLING_MS: i64 = 300_000;
    /// replyPeriods.
    pub const REPLY_PERIODS: i64 = 11;
}

/// QSO::FoxVerificationLimits.
pub mod fox_verification_limits {
    /// answerMaxMs.
    pub const ANSWER_MAX_MS: u64 = 5000;
}

/// WsjtRustQSO::FreeSlotChoiceLimits.
pub mod free_slot_choice_limits {
    /// clearanceHz.
    pub const CLEARANCE_HZ: i64 = 50;
    /// candidateLowHz.
    pub const CANDIDATE_LOW_HZ: i64 = 500;
    /// upperEdgeHz.
    pub const UPPER_EDGE_HZ: i64 = 2400;
}
