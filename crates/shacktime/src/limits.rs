//! The limits of ShackTime.

/// WstxShackTime::ClockCorrectionLimits.
pub mod clock_correction_limits {
    /// startCorrectionMs.
    pub const START_CORRECTION_MS: i64 = 0;
    /// maxSlewPerSpanMs.
    pub const MAX_SLEW_PER_SPAN_MS: i64 = 1000;
    /// txBoundMs.
    pub const TX_BOUND_MS: i64 = 1000;
    /// maxStepMs.
    pub const MAX_STEP_MS: i64 = 100;
    /// maxStepRestartMs.
    pub const MAX_STEP_RESTART_MS: i64 = 3000;
    /// requestMaxAgeS.
    pub const REQUEST_MAX_AGE_S: i64 = 60;
}

/// WstxShackTime::PCReadingLimits.
pub mod pc_reading_limits {
    /// bracketMaxMs.
    pub const BRACKET_MAX_MS: i64 = 2;
}
