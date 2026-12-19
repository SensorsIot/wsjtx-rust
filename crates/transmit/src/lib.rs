//! WstxTransmit::Transmit.

#![forbid(unsafe_code)]

mod limits;
mod part;
mod port;
mod seams;

pub use limits::{
    encode_reference, free_text_limits, message_text_limits, release_limits, start_window,
    transmit, tune_tone, tx_offset_range, waveform_match,
};
pub use part::{Transmit, TransmitSeams};
pub use port::{
    AudioEnded, AudioStarted, FindLevel, HaltAudio, ReleaseTransmitter, RequestTransmitter,
    SetTune, Tone, TransmissionRefusal, TransmitterNeed, TransmitterRefusal, TransmitterRefused,
    TransmitterUse, Waveform,
};
pub use seams::{
    PassedTimeSeam, QsoSeam, ReceiveSeam, RxFrequencySeam, ShackTimeSeam, TransmitterTwinSeam,
};

// The definition of WstxTransmit that the QSO's port carries.
pub use wstx_qso::SetTxOffset;
// The passed time and its filler are receive's.
pub use wstx_receive::{OperatingSystemPassedTime, PassedTimeMs};
