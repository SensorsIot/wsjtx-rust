//! WsjtRustAuto::Auto.
//!
//! Auto runs on its OwnStation's thread, beside the QSO. It is made on that thread and never leaves
//! it, so none of its CodeSeams need be `Send`.
//!
//! - QsoSeam, ReceiveSeam and StationSeam stay on the OwnStation's thread.
//! - TransmitSeam hands its SetTxOffset, which is `Send`, to the OwnStation's Transmit on the radio
//!   thread, before what the QSO gives Transmit for the start that follows. Its filler puts it in
//!   that thread's queue and does not wait.
//! - JournalSeam hands its items to the thread that writes the journal, and does not wait.
//! - What SettingsSeam and TransmitSeam read is the value as its owner's thread last published it.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod part;
mod periods;
mod port;
mod ranked;
mod seams;

pub use part::{Auto, AutoSeams};
pub use port::{AutoStart, AutoStartReason, WaitReason};
pub use seams::{
    JournalSeam, QsoSeam, ReceiveSeam, SettingsAttribute, SettingsSeam, StationAttribute,
    StationSeam, TransmitSeam,
};
