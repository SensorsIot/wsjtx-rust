//! What crosses the ports of ShackTime: the values of each port to its readers, and the items it
//! takes.

/// currentTimeMs: the shack time, as Unix time in ms (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CurrentTimeMs(pub i64);

/// timeOfDayMs: the PC clock's time of day, as Unix time in ms (UTC), without the clock
/// correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDayMs(pub i64);

/// clockCorrection, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockCorrectionMs(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackTimeCondition {
    Synchronized,
    Unsynchronized,
}

/// WsjtRustShack::OwnStation::letter: the OwnStation whose end of ShackTime::receiveShackTimePort
/// an item comes over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationLetter {
    A,
    B,
    C,
    D,
    E,
    F,
}

/// The out attributes of WsjtRustShackTime::ReceiveShackTimePort, from one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReceiveShackTimeValues {
    /// currentTimeMs.
    pub current_time: CurrentTimeMs,
    pub clock_correction: ClockCorrectionMs,
}

/// The out attribute of WsjtRustShackTime::SliceTwinTimePort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SliceTwinTimeValues {
    /// timeOfDayMs.
    pub time_of_day: TimeOfDayMs,
}

/// The out attributes of WsjtRustShackTime::TimeConditionPort, from one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeConditionValues {
    /// currentTimeMs.
    pub current_time: CurrentTimeMs,
    pub time_condition: ShackTimeCondition,
}

/// The out attributes of WsjtRustShackTime::TxBeginPort, from one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TxBeginValues {
    /// currentTimeMs.
    pub current_time: CurrentTimeMs,
    pub time_condition: ShackTimeCondition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClockCorrectionRequest {
    /// clockCorrection: the one asked for itself, no difference from the one in force.
    pub clock_correction: ClockCorrectionMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BandTiming {
    pub evidence: TimingEvidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimingEvidence {
    StationDecoded,
    RhythmOff,
    NoEvidence,
}
