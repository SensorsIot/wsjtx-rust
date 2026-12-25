//! WsjtRustQSO::QSO.
//!
//! The QSO runs on its station's thread, beside Receive, BandPicture, Ranking and Auto or the
//! ManualSelector. It is made on that thread and never leaves it, so none of its CodeSeams need be
//! `Send`.
//!
//! - StationSeam, SelectorSeam and ReceiveSeam stay on the station's thread.
//! - TransmitSeam hands its items to the station's Transmit on the radio thread, in the order in
//!   which the QSO gives them, and ShackLogSeam its ContestSerialSent and its CompletedQSO to the
//!   log thread, in that order too. These items are `Send`, and so is what comes back. Their
//!   fillers put an item in the other thread's queue and do not wait.
//! - What SettingsSeam, TransmitSeam and ShackLogSeam read is the value as its owner's thread last
//!   published it.
//! - ShackTimeSeam reads the ShackTime, which several threads share.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod active;
mod dialogue;
mod fox_code;
mod fox_verification_link;
mod limits;
mod messages;
mod operating_system;
mod part;
mod port;
mod reading;
mod record;
mod seams;
mod tx_offset_choice;
mod unlogged;
mod utc;

pub use fox_verification_link::FoxVerificationLink;
pub use limits::{
    busy_other_station_limits, dialogue_limits, fox_verification_limits, free_slot_choice_limits,
    hound_limits, signal_report_range, tu_window, unlogged_qso_limits,
};
pub use messages::qso_exchange_sendable;
pub use operating_system::OperatingSystemRandom;
pub use part::{QSOSeams, QSO};
pub use port::{
    CallStation, DialogueEntry, FoxCheckResult, FoxVerificationAnswer, FoxVerificationQuery,
    FoxVerificationResult, HaltQSO, Message, MoveToFreeSlot, NoFreeSlot, QSOEnded, RepetitionCount,
    SetTxOffset, StartCQ, StartRefusal, StartRefused, TransmissionStarted,
};
pub use seams::{
    FoxVerificationSeam, RandomSeam, ReceiveSeam, SelectorSeam, SettingsAttribute, SettingsSeam,
    ShackLogSeam, ShackTimeSeam, StationAttribute, StationSeam, TransmitSeam,
};
pub use tx_offset_choice::{tx_offset_choice, ChoicePurpose, TxChoice};

// The types of the built crates that stand for definitions of WsjtRustQSO.
pub use wsjt_rust_bandpicture::{QSOExchange, QSOExchangeKind};
pub use wsjt_rust_receive::PeriodParity;
pub use wsjt_rust_settings::Activity;
pub use wsjt_rust_shacklog::{CompletedQSO, ContestSerialSent};
