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

/// The last sample of the waveform was played, and it has left the radio.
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

/// The transmitter twin has approved the transmitter for a transmission or a tune.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransmitStarted {
    pub transmitter_use: TransmitterUse,
}

/// A transmission due or a tune asked for has ended, whether it started or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransmitEnded {
    pub transmitter_use: TransmitterUse,
    pub end_cause: TransmitEndCause,
    /// Transmit's own reason, present with `Refused` alone, where transmit refused.
    pub refusal: Option<TransmissionRefusal>,
    /// The transmitter twin's reason, present with `Refused` alone, where that twin refused.
    pub transmitter_refusal: Option<TransmitterRefusal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransmitEndCause {
    /// Of a transmission alone.
    RanToEnd,
    /// Of a tune alone: the operator switched it off.
    SwitchedOff,
    Halted,
    /// By transmit or by the transmitter twin, before the start or while it runs.
    Refused,
    /// The release deadline of a transmission, or the limit of the tone.
    TimeLimit,
    /// The approval came too late for a start in the period.
    TooLate,
    /// Before the audio was given, the message was taken away, or its period was no own one after a
    /// change.
    MessageGone,
    /// Of a tune alone, which is not taken then.
    SliceNotLive,
}
