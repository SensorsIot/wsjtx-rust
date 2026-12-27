//! WsjtRustAuto::Auto.
//!
//! Auto runs on its station's thread, beside the QSO. It is made on that thread and never leaves
//! it, so none of its CodeSeams need be `Send`.
//!
//! - QsoSeam, ReceiveSeam and StationSeam stay on the station's thread.
//! - TransmitSeam hands its SetTxOffset, which is `Send`, to the station's Transmit on the radio
//!   thread, before what the QSO gives Transmit for the start that follows. Its filler puts it in
//!   that thread's queue and does not wait.
//! - What SettingsSeam and TransmitSeam read is the value as its owner's thread last published it.
//!
//! The counts by which a station is left stand here once, for Auto and for the manual selector
//! ('CL-010-41'): QsoWork with what it reads.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod limits;
mod message;
mod part;
mod periods;
mod port;
mod qso_work;
mod ranked;
mod seams;

pub use limits::move_off_limits;
pub use message::{goes_to, plain, sender};
pub use part::{Auto, AutoSeams};
pub use periods::Transmissions;
pub use port::{LeaveCount, LeaveReason, Leaving, WaitReason};
pub use qso_work::{AtList, PskCase, QsoWork, Verdict};
pub use seams::{
    QsoSeam, ReceiveSeam, SettingsAttribute, SettingsSeam, StationAttribute, StationSeam,
    TransmitSeam,
};
