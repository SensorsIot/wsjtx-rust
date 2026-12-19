//! The definitions that cross the ports of Transmit.

/// WstxTransmit::TransmitterNeed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterNeed {
    /// forCQ.
    ForCq,
    /// forQSO.
    ForQso,
}

/// WstxTransmit::RequestTransmitter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RequestTransmitter {
    /// txOffset.
    pub tx_offset_hz: f64,
    /// transmitterUse.
    pub transmitter_use: TransmitterUse,
}

/// WstxTransmit::TransmitterUse.
#[allow(clippy::enum_variant_names)] // The variants carry the SysmlModel's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterUse {
    /// forMessage.
    ForMessage,
    /// forTune.
    ForTune,
    /// forLevelFinding.
    ForLevelFinding,
}

/// WstxTransmit::ReleaseTransmitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReleaseTransmitter {
    /// atHalt.
    pub at_halt: bool,
}

/// WstxTransmit::TransmitterRefused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransmitterRefused {
    /// reason.
    pub reason: TransmitterRefusal,
}

/// WstxTransmit::TransmitterRefusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterRefusal {
    /// otherStationTransmits.
    OtherStationTransmits,
    /// radioNotReady.
    RadioNotReady,
    /// swrFaultLasts.
    SwrFaultLasts,
    /// notAutomatic.
    NotAutomatic,
    /// bandUnknown.
    BandUnknown,
    /// findingEnded.
    FindingEnded,
}

/// WstxTransmit::Waveform.
#[derive(Debug, Clone, PartialEq)]
pub struct Waveform {
    /// samples: mono at 48 kHz, amplitude 1; at least one.
    pub samples: Vec<f32>,
    /// skipSamples: less than the count of the samples.
    pub skip_samples: usize,
}

/// WstxTransmit::Tone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    /// playedFrequency.
    pub played_frequency_hz: f64,
}

/// WstxTransmit::HaltAudio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltAudio;

/// WstxTransmit::AudioStarted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioStarted;

/// WstxTransmit::AudioEnded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioEnded;

/// WstxTransmit::SetTune.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetTune {
    /// enabled.
    pub enabled: bool,
    /// txOffset.
    pub tx_offset_hz: Option<f64>,
}

/// WstxTransmit::FindLevel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FindLevel;

/// WstxTransmit::TransmissionRefusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmissionRefusal {
    /// autoOn.
    AutoOn,
    /// qsoActive.
    QsoActive,
    /// busy.
    Busy,
    /// shackTimeNotSynchronized.
    ShackTimeNotSynchronized,
    /// packRefused.
    PackRefused,
    /// frequencyOutOfRange.
    FrequencyOutOfRange,
    /// notApproved.
    NotApproved,
}
