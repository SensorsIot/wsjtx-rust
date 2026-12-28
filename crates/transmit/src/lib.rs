//! WsjtRustTransmit::Transmit.
//!
//! The Transmit of every station runs on the radio thread, beside the RadioController, so that
//! neither the start nor the release of a transmission waits for a station's decoding or ranking.
//! It is made on that thread and never leaves it, so none of its CodeSeams need be `Send`.
//!
//! - TransmitterTwinSeam stays on the radio thread.
//! - QsoSeam, ReceiveSeam and RxFrequencySeam hand their items to the station's thread. These
//!   items are `Send`, and so is every change and item the station gives Transmit; they come in the
//!   order in which the station gave them. Their fillers put an item in the other thread's queue
//!   and do not wait.
//! - JournalSeam hands its items to the thread that writes the journal, and does not wait.
//! - ShackTimeSeam reads the ShackTime, which several threads share.
//! - The station reads the values of Transmit as the radio thread last published them.
//!
//! At an emergency halt the radio thread itself gives every Transmit
//! `transmit_allowed_changed(false)`, without the way over the station ('CL-008-20'). A true the
//! station gave before it took that halt is not handed on.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod limits;
mod part;
mod period;
mod port;
mod seams;

pub use limits::{
    encode_reference, release_limits, start_window, transmit, tune_tone, tx_offset_range,
    waveform_match,
};
pub use part::{Transmit, TransmitSeams};
pub use port::{
    AudioEnded, AudioStarted, FindLevel, HaltAudio, ReleaseTransmitter, RequestTransmitter,
    SetTune, Tone, TransmissionRefusal, TransmitEndCause, TransmitEnded, TransmitStarted,
    TransmitterNeed, TransmitterRefusal, TransmitterRefused, TransmitterUse, Waveform,
};
pub use seams::{
    JournalSeam, PassedTimeSeam, QsoSeam, ReceiveSeam, RxFrequencySeam, ShackTimeSeam,
    TransmitterTwinSeam,
};

// The definition of WsjtRustTransmit that the QSO's port carries.
pub use wsjt_rust_qso::SetTxOffset;
// The passed time and its filler are receive's.
pub use wsjt_rust_receive::{OperatingSystemPassedTime, PassedTimeMs};
