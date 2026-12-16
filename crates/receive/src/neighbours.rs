//! The definitions of the radio controller, the shack time, the QSO and the settings that cross
//! the ports of Receive.

/// WstxRadioController::AudioBlock.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlock {
    /// samples: mono at 12 kHz, full scale 1; at least one.
    pub samples: Vec<f32>,
    /// firstSampleTimeMs: the PC clock time of the first sample, as Unix time in ms (UTC).
    pub first_sample_time_ms: f64,
    /// gapSamples: the samples of a gap of known length before the first sample; 0 without one.
    pub gap_samples: u64,
    /// newStart.
    pub new_start: bool,
}

/// WstxShackTime::ReceiveShackTimePort::currentTimeMs: the shack time, as Unix time in ms (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CurrentTimeMs(pub i64);

/// clockCorrection, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockCorrectionMs(pub i64);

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

/// WstxQSO::QSO::Activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Activity {
    /// none.
    None,
    /// naVHF.
    NaVhf,
    /// euVHF.
    EuVhf,
    /// wwDigi.
    WwDigi,
    /// arrlDigi.
    ArrlDigi,
    /// fieldDay.
    FieldDay,
    /// rtty.
    Rtty,
    /// hound.
    Hound,
}

/// WstxQSO::PeriodParity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeriodParity {
    /// even.
    Even,
    /// odd.
    Odd,
}

/// WstxQSO::QSOExchange.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QSOExchange {
    /// exchangeKind.
    pub exchange_kind: QSOExchangeKind,
    /// textValue.
    pub text_value: Option<String>,
    /// numericValue.
    pub numeric_value: Option<i32>,
}

/// WstxQSO::QSOExchangeKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOExchangeKind {
    /// blank.
    Blank,
    /// grid.
    Grid,
    /// report.
    Report,
    /// rogerOr73.
    RogerOr73,
    /// stateOrProvince.
    StateOrProvince,
    /// serial.
    Serial,
}

/// WstxSettings::OperatingMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    /// ft8.
    Ft8,
    /// ft4.
    Ft4,
}

/// WstxSettings::DecodeDepth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecodeDepth {
    /// fast.
    Fast,
    /// normal.
    Normal,
    /// deep.
    Deep,
}
