//! The definitions that cross the ports of Transmit.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterNeed {
    ForCq,
    ForQso,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RequestTransmitter {
    /// txOffset.
    pub tx_offset_hz: f64,
    pub transmitter_use: TransmitterUse,
}

#[allow(clippy::enum_variant_names)] // The variants carry the SysmlModel's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterUse {
    ForMessage,
    ForTune,
    ForLevelFinding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReleaseTransmitter {
    pub at_halt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransmitterRefused {
    pub reason: TransmitterRefusal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitterRefusal {
    OtherStationTransmits,
    RadioNotReady,
    SwrFaultLasts,
    NotAutomatic,
    BandUnknown,
    FindingEnded,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Waveform {
    /// samples: mono at 48 kHz, amplitude 1; at least one.
    pub samples: Vec<f32>,
    /// skipSamples: less than the count of the samples.
    pub skip_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    /// playedFrequency.
    pub played_frequency_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltAudio;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioStarted;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioEnded;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetTune {
    pub enabled: bool,
    /// txOffset.
    pub tx_offset_hz: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FindLevel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmissionRefusal {
    AutoOn,
    QsoActive,
    Busy,
    ShackTimeNotSynchronized,
    PackRefused,
    FrequencyOutOfRange,
    NotApproved,
}
