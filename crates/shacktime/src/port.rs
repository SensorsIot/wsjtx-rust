//! What crosses the ports of ShackTime to its readers: the values of each port, and the items.

use std::num::NonZeroU32;

/// currentTimeMs: the shack time, in ms of UTC since 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CurrentTimeMs(pub i64);

/// timeOfDayMs: the PC clock's time of day, in ms of UTC since 1970-01-01, without the clock
/// correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDayMs(pub i64);

/// monotonicMs: the PC's monotonic time, in ms from the origin PCTimePort::monotonicMs names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonotonicMs(pub i64);

/// clockCorrection, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockCorrectionMs(pub i64);

/// WstxShackTime::ShackTimeCondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackTimeCondition {
    /// synchronized.
    Synchronized,
    /// unsynchronized.
    Unsynchronized,
    /// coarse.
    Coarse,
}

/// The out attributes of WstxShackTime::ReceiveShackTimePort, from one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReceiveShackTimeValues {
    /// currentTimeMs.
    pub current_time: CurrentTimeMs,
    /// clockCorrection.
    pub clock_correction: ClockCorrectionMs,
    /// timeCondition.
    pub time_condition: ShackTimeCondition,
    /// monotonicMs.
    pub monotonic: MonotonicMs,
    /// txBoundMs.
    pub tx_bound_ms: i64,
}

/// The out attributes of WstxShackTime::SliceTwinTimePort, from one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SliceTwinTimeValues {
    /// timeOfDayMs.
    pub time_of_day: TimeOfDayMs,
    /// monotonicMs.
    pub monotonic: MonotonicMs,
}

/// The out attributes of WstxShackTime::TimeConditionPort, from one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeConditionValues {
    /// currentTimeMs.
    pub current_time: CurrentTimeMs,
    /// timeCondition.
    pub time_condition: ShackTimeCondition,
    /// clockCorrection.
    pub clock_correction: ClockCorrectionMs,
}

/// The out attributes of WstxShackTime::TxBeginPort, from one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TxBeginValues {
    /// currentTimeMs.
    pub current_time: CurrentTimeMs,
    /// timeCondition.
    pub time_condition: ShackTimeCondition,
    /// clockCorrection.
    pub clock_correction: ClockCorrectionMs,
}

/// WstxShackTime::ClockCorrectionRequest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClockCorrectionRequest {
    /// differenceMs.
    pub difference_ms: i64,
    /// coarseChange.
    pub coarse_change: bool,
    /// periodMs.
    pub period_ms: NonZeroU32,
}

/// WstxShackTime::PCClockStepped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PCClockStepped;
