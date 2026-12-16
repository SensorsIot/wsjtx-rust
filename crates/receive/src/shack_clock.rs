//! The samples of the slice audio and the periods of the OperatingModes on the shack time
//! ('CL-007-01').

use crate::limits::operating_mode_figures::{
    FT4_NOMINAL_START_MS, FT4_PERIOD_MS, FT8_NOMINAL_START_MS, FT8_PERIOD_MS,
};
use crate::neighbours::{ClockCorrectionMs, OperatingMode, PeriodParity};

/// The samples of a millisecond.
pub const SAMPLES_PER_MS: i64 = 12;

/// The shack time of a sample in whole samples since the Unix epoch, rounded down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleTime(pub i64);

impl SampleTime {
    /// The shack time of a sample the slice audio gives at a time of the PC clock.
    pub fn new(pc_time_ms: f64, correction: ClockCorrectionMs) -> Self {
        // A time of this size is told to 0.003 samples, so that a sum of them may lie as much
        // below the sample it means.
        const INEXACT: f64 = 0.01;
        Self((pc_time_ms * SAMPLES_PER_MS as f64 + INEXACT).floor() as i64)
            .after(correction.0 * SAMPLES_PER_MS)
    }

    /// The moment of a shack time in whole ms.
    pub fn of_ms(time_ms: i64) -> Self {
        Self(time_ms * SAMPLES_PER_MS)
    }

    /// The time so many samples later.
    pub fn after(self, samples: i64) -> Self {
        Self(self.0 + samples)
    }

    /// The samples from a shack time in ms to this one.
    pub fn since_ms(self, time_ms: i64) -> i64 {
        self.0 - time_ms * SAMPLES_PER_MS
    }

    /// The start of the period of an OperatingMode in which it lies.
    pub fn period_start_ms(self, mode: OperatingMode) -> i64 {
        period_start_ms(self.0.div_euclid(SAMPLES_PER_MS), mode)
    }
}

/// The length of a period.
pub fn period_ms(mode: OperatingMode) -> i64 {
    match mode {
        OperatingMode::Ft8 => FT8_PERIOD_MS,
        OperatingMode::Ft4 => FT4_PERIOD_MS,
    }
}

/// The nominal start of a transmission in its period.
pub fn nominal_start_ms(mode: OperatingMode) -> i64 {
    match mode {
        OperatingMode::Ft8 => FT8_NOMINAL_START_MS,
        OperatingMode::Ft4 => FT4_NOMINAL_START_MS,
    }
}

/// The start of the period in which a shack time lies.
pub fn period_start_ms(time_ms: i64, mode: OperatingMode) -> i64 {
    time_ms - time_ms.rem_euclid(period_ms(mode))
}

/// The parity of the period that starts at a shack time.
pub fn parity(start_ms: i64, mode: OperatingMode) -> PeriodParity {
    if start_ms.div_euclid(period_ms(mode)) % 2 == 0 {
        PeriodParity::Even
    } else {
        PeriodParity::Odd
    }
}

/// The other parity.
pub fn opposite(parity: PeriodParity) -> PeriodParity {
    match parity {
        PeriodParity::Even => PeriodParity::Odd,
        PeriodParity::Odd => PeriodParity::Even,
    }
}
