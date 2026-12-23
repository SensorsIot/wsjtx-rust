//! The figures of other parts the shack log uses.

/// WsjtRustSettings::OperatingModeFigures, the periods the decode hold is a share of ('CL-040-04').
pub(crate) mod operating_mode_figures {
    /// ft8PeriodMs.
    pub(crate) const FT8_PERIOD_MS: i64 = 15_000;
    /// ft4PeriodMs.
    pub(crate) const FT4_PERIOD_MS: i64 = 7500;
}
