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

/// WstxShackTime::ShackTimeCondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackTimeCondition {
    /// synchronized.
    Synchronized,
    /// unsynchronized.
    Unsynchronized,
}

/// WstxSettings::StationLetter: the station whose end of ShackTime::receiveShackTimePort an item
/// comes over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationLetter {
    /// A.
    A,
    /// B.
    B,
    /// C.
    C,
    /// D.
    D,
    /// E.
    E,
    /// F.
    F,
}

/// The out attributes of WstxShackTime::ReceiveShackTimePort, from one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReceiveShackTimeValues {
    /// currentTimeMs.
    pub current_time: CurrentTimeMs,
    /// clockCorrection.
    pub clock_correction: ClockCorrectionMs,
}

/// The out attribute of WstxShackTime::SliceTwinTimePort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SliceTwinTimeValues {
    /// timeOfDayMs.
    pub time_of_day: TimeOfDayMs,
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
    /// clockCorrection: the one asked for itself, no difference from the one in force.
    pub clock_correction: ClockCorrectionMs,
}

/// WstxShackTime::BandTiming.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BandTiming {
    /// evidence.
    pub evidence: TimingEvidence,
}

/// WstxShackTime::TimingEvidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimingEvidence {
    /// stationDecoded.
    StationDecoded,
    /// rhythmOff.
    RhythmOff,
    /// noEvidence.
    NoEvidence,
}
