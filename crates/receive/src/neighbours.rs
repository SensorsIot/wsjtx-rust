//! The definitions of the radio controller, the shack time, the QSO and the settings that cross
//! the ports of Receive.

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlock {
    /// samples: mono at 12 kHz, full scale 1; at least one.
    pub samples: Vec<f32>,
    /// firstSampleTimeMs: the PC clock time of the first sample, as Unix time in ms (UTC).
    pub first_sample_time_ms: f64,
    /// gapSamples: the samples of a gap of known length before the first sample; 0 without one.
    pub gap_samples: u64,
    pub new_start: bool,
}

/// WsjtRustShackTime::ReceiveShackTimePort::currentTimeMs: the shack time, as Unix time in ms
/// (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CurrentTimeMs(pub i64);

/// clockCorrection, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockCorrectionMs(pub i64);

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Activity {
    None,
    NaVhf,
    EuVhf,
    WwDigi,
    ArrlDigi,
    FieldDay,
    Rtty,
    Hound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeriodParity {
    Even,
    Odd,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOExchange {
    pub exchange_kind: QSOExchangeKind,
    pub text_value: Option<String>,
    pub numeric_value: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOExchangeKind {
    Blank,
    Grid,
    Report,
    RogerOr73,
    StateOrProvince,
    Serial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    Ft8,
    Ft4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecodeDepth {
    Fast,
    Normal,
    Deep,
}
